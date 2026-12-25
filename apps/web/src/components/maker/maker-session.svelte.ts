/**
 * Map Maker editing session controller (Svelte 5 runes): the active `EditorSession`, undoable
 * edits and undo/redo, revision-guarded Worker terrain analysis, derived selection lookups (one
 * entity, or several soldiers picked with Shift/Ctrl-click or a box), and the resize fields that
 * follow the document. Components read its fields and call its methods;
 * the scenario mutations themselves live in the pure `lib/editor-*.ts` helpers.
 * Invariants: every document change goes through `edit` (or a gesture ending in `commit`) so the
 * history, dirty flag and analysis stay in step; analysis replies for stale revisions are dropped.
 */
import type { SelectionBox } from '../../lib/battlefield';
import type { BattleClient } from '../../lib/client';
import { idSet } from '../../lib/unit-selection';
import {
  blankDocument,
  copy,
  createSession,
  fingerprint,
  HISTORY_LIMIT,
  isUnsaved,
  stepHistory,
  type EditorSelection,
  type EditorSession,
  type EditorSettings,
  type EditorTool,
} from '../../lib/editor';
import type {
  Catalog,
  Scenario,
  ScenarioAnalysis,
  ScenarioDocument,
  WorkerReply,
} from '../../lib/types';

export interface MakerSessionHooks {
  /** Tool settings stored on the session so a return from a test battle restores them. */
  settings: () => EditorSettings;
  /** Hands the session to the app shell, which keeps it across screens. */
  onSession: (session: EditorSession) => void;
  /** The Worker catalog arrived; runs before the first publish. */
  onReady: (catalog: Catalog) => void;
  /** A different document was loaded (fit the camera to it). */
  onLoaded: () => void;
}

export class MakerSession {
  session = $state.raw<EditorSession | null>(null);
  catalog = $state.raw<Catalog | null>(null);
  analysis = $state.raw<ScenarioAnalysis | null>(null);
  error = $state('');
  analysisError = $state('');
  pending = $state(false);
  revision = $state(0);
  analyzedRevision = $state(-1);
  /** Resize fields bound by the sidebar; reset to the document's size on load and undo. */
  width = $state(128);
  height = $state(80);
  resizePreview = $state(false);
  /** Soldiers selected together; holds two or more IDs, or none (see `selectUnits`). */
  multiUnits = $state.raw<number[]>([]);
  /** The box being dragged with the select tool, for the overlay. */
  selectionBox = $state.raw<SelectionBox | null>(null);

  client: BattleClient | null = null;
  disposed = false;
  /** Increments whenever a different document is loaded; async saves compare it. */
  documentGeneration = 0;
  /** Increments to cancel in-flight opens and imports. */
  loadRequestId = 0;
  lastTimeLimit = 600;
  /** A slider is being dragged: `started` once its first change is on the undo history. */
  private drag: 'none' | 'begun' | 'started' = 'none';

  readonly doc = $derived(this.session?.document ?? null);
  readonly scenario = $derived(this.doc?.scenario ?? null);
  readonly dirty = $derived(!!this.session && isUnsaved(this.session));
  /** Whether the latest analysis matches the current document. */
  readonly analysisCurrent = $derived(this.analyzedRevision === this.revision);

  readonly selectedUnit = $derived(this.pick('unit', (s, id) => s.units.find((u) => u.id === id)));
  readonly selectedGroup = $derived(
    this.pick('group', (s, id) => s.groups.find((g) => g.id === id)),
  );
  readonly selectedFaction = $derived(
    this.pick('faction', (s, id) => s.factions.find((f) => f.id === id)),
  );
  readonly selectedObstacle = $derived(this.pick('obstacle', (s, i) => s.map.obstacles[i]));
  readonly selectedPatrolIndex = $derived(
    this.session?.selection?.kind === 'patrol' ? this.session.selection.index : null,
  );
  readonly selectedPatrol = $derived(this.pick('patrol', (s, i) => s.map.patrol[i]));
  readonly selectedObjective = $derived(
    this.pick('objective', (s, id) => (s.objectiveZones ?? []).find((z) => z.id === id)),
  );
  /** Every selected soldier: the multi-selection, else the one selected soldier. */
  readonly unitSelection: number[] = $derived(
    this.multiUnits.length > 0 ? this.multiUnits : this.selectedUnit ? [this.selectedUnit.id] : [],
  );
  readonly selectedUnitIds = $derived(idSet(this.unitSelection));
  readonly selectedEmplaced = $derived(
    this.pick('emplaced', (s, id) => (s.emplacedWeapons ?? []).find((m) => m.id === id)),
  );

  constructor(private readonly hooks: MakerSessionHooks) {}

  private pick<T>(
    kind: EditorSelection['kind'],
    find: (scenario: Scenario, index: number) => T | undefined,
  ): T | null {
    const sel = this.session?.selection;
    if (!sel || sel.kind !== kind || !this.scenario) return null;
    return find(this.scenario, sel.index) ?? null;
  }

  publish() {
    if (!this.session) return;
    this.session.settings = this.hooks.settings();
    this.hooks.onSession(this.session);
  }

  /** Replaces the session with `patch` applied and publishes it. */
  update(patch: Partial<EditorSession>) {
    if (!this.session) return;
    this.session = { ...this.session, ...patch };
    this.publish();
  }

  select(selection: EditorSelection | null, tool?: EditorTool) {
    this.multiUnits = [];
    this.update(tool ? { tool, selection } : { selection });
  }

  /** Selects soldiers `ids`: one becomes the usual unit selection, several a multi-selection. */
  selectUnits(ids: number[]) {
    if (ids.length === 1) {
      this.select({ kind: 'unit', index: ids[0] });
      return;
    }
    this.select(null);
    this.multiUnits = ids;
  }

  /** A slider moves: until `endDrag`, every change it makes is one undo step. */
  beginDrag() {
    if (this.drag === 'none') this.drag = 'begun';
  }

  endDrag() {
    this.drag = 'none';
  }

  /** Records `before` as an undo step if the document changed, then re-analyzes. */
  commit(before: ScenarioDocument) {
    const s = this.session;
    if (!s || fingerprint(before) === fingerprint(s.document)) return;
    const undo = this.drag === 'started' ? s.undo : [...s.undo, before].slice(-HISTORY_LIMIT);
    if (this.drag === 'begun') this.drag = 'started';
    this.session = { ...s, undo, redo: [] };
    this.publish();
    this.requestAnalysis();
  }

  /** Applies `fn` to a copy of the document as one undoable edit. */
  edit(fn: (d: ScenarioDocument) => void) {
    if (!this.session) return;
    const before = copy(this.session.document);
    this.session.document = copy(this.session.document);
    fn(this.session.document);
    this.commit(before);
  }

  editScenario(change: (s: Scenario) => void) {
    this.edit((d) => change(d.scenario));
  }

  travel(direction: 'undo' | 'redo') {
    const next = this.session && stepHistory(this.session, direction);
    if (!next) return;
    this.session = next;
    this.syncSize(next.document);
    this.publish();
    this.requestAnalysis();
  }

  syncSize(document: ScenarioDocument) {
    this.width = document.scenario.map.width;
    this.height = document.scenario.map.height;
    this.resizePreview = false;
  }

  requestAnalysis() {
    this.revision++;
    this.analysis = null;
    if (!this.pending) void this.analyze();
  }

  private async analyze() {
    if (!this.session || !this.client || !this.catalog || this.disposed) return;
    const current = this.revision;
    const candidate = copy(this.session.document.scenario);
    this.pending = true;
    try {
      const result = await this.client.analyze(candidate, current);
      if (!this.disposed && current === this.revision) {
        this.analysis = result;
        this.analyzedRevision = current;
        this.analysisError = '';
      }
    } catch (e) {
      if (!this.disposed && current === this.revision) {
        this.analysisError = e instanceof Error ? e.message : String(e);
      }
    } finally {
      this.pending = false;
      if (!this.disposed && current !== this.revision) void this.analyze();
    }
  }

  receive(message: WorkerReply) {
    if (message.type === 'ready') {
      const catalog = message.catalog;
      this.catalog = catalog;
      this.hooks.onReady(catalog);
      if (!this.session) this.session = createSession(blankDocument(catalog));
      this.lastTimeLimit = this.session.document.scenario.timeLimit ?? catalog.defaultTimeLimit;
      this.width = this.session.document.scenario.map.width;
      this.height = this.session.document.scenario.map.height;
      this.publish();
      this.requestAnalysis();
    } else if (message.type === 'error') {
      this.error = message.message;
    }
  }

  /** Opens `document` as a fresh session (library record `id`), dropping in-flight loads. */
  load(document: ScenarioDocument, id: string | null = null) {
    this.loadRequestId++;
    this.documentGeneration++;
    this.error = '';
    this.analysisError = '';
    this.session = createSession(document, id);
    this.multiUnits = [];
    this.syncSize(document);
    this.publish();
    this.requestAnalysis();
    this.hooks.onLoaded();
  }

  dispose() {
    this.disposed = true;
    this.loadRequestId++;
    this.client?.dispose();
  }
}
