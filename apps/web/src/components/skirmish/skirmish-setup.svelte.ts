/**
 * Skirmish setup controller (Svelte 5 runes): the setup scenario and its source (built-in map,
 * built-in scenario, saved record or Map Maker document), the soldier selection (one or many),
 * the selected heavy MG, or the faction whose doctrine is open, validated scenario
 * changes (`apply`), per-soldier, squad and faction doctrine edits,
 * undo/redo of every kept change (`setup-history.svelte.ts`), clearing the deployment, time
 * limit, fog-of-war viewer, and terrain inspection coordinates. Starts and resets battles through
 * the shared `LiveBattle`; deployment gestures live in `skirmish-deploy.svelte.ts`, scenario
 * edits in the pure `lib/skirmish-setup.ts` / `lib/squads.ts` helpers, and Rust validates
 * placements, saved records and starts.
 * Invariant: async results apply only within the battle session (`LiveBattle.generation`) that
 * requested them, and setup edits are refused while a request is in flight (`busy`).
 */
import { livePick } from '../../lib/live-frame';
import { SEED_ERROR } from '../../lib/seed';
import {
  emptySkirmishScenario,
  skirmishRun,
  timeLimitSeconds,
  withForcesCleared,
  withUnitPatch,
} from '../../lib/skirmish-setup';
import type { Catalog, Scenario, ScenarioDocument, UnitPlacement, Viewer } from '../../lib/types';
import { idSet, PICK_RADIUS_M } from '../../lib/unit-selection';
import type { LiveBattle } from '../live-battle.svelte';
import { SetupHistory, type SetupEntry } from './setup-history.svelte';

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

export class SkirmishSetup {
  #scenario = $state.raw<Scenario | null>(null);

  get scenario() {
    return this.#scenario;
  }

  private set scenario(next: Scenario | null) {
    this.#scenario = next;
    const viewer = this.viewer;
    if (
      (viewer.kind === 'group' && !next?.groups.some((g) => g.id === viewer.groupId)) ||
      (viewer.kind === 'faction' && !next?.factions.some((f) => f.id === viewer.factionId))
    ) {
      this.viewer = { kind: 'allSeeing' };
    }
  }
  description = $state('');
  /** The selected heavy MG, when no soldier is selected. */
  selectedGun = $state<number | null>(null);
  /** The faction whose doctrine is open, when no soldier or gun is selected. */
  selectedFaction = $state<number | null>(null);
  #selection = $state.raw<number[]>([]);
  /** `editor`, a map id, `scenario:<id>` or `saved:<id>`. */
  mapId = $state('');
  viewer = $state.raw<Viewer>({ kind: 'allSeeing' });
  inspectX = $state(0);
  inspectY = $state(0);

  readonly selectedUnit = $derived(
    this.selection.length === 1
      ? (this.scenario?.units.find((unit) => unit.id === this.selection[0]) ?? null)
      : null,
  );
  /** The selection as a set, for the renderer. */
  readonly selectedSet = $derived(idSet(this.selection));

  readonly history = new SetupHistory();
  private startingMapId = '';
  /** The setup as it stood when the battle started, Officer Mode defaults included. */
  private startingSetup: Scenario | null = null;
  private lastNumericTimeLimit = 600;

  constructor(private readonly battle: LiveBattle) {}

  /** Selected soldiers, in the order they were chosen; selecting any clears the gun and faction
   * selections. */
  get selection(): number[] {
    return this.#selection;
  }

  set selection(ids: number[]) {
    this.#selection = ids;
    if (ids.length > 0) {
      this.selectedGun = null;
      this.selectedFaction = null;
    }
  }

  /** Selects gun `id` (or nothing) in place of any soldiers or faction. */
  selectGun(id: number | null) {
    this.#selection = [];
    this.selectedFaction = null;
    this.selectedGun = id;
  }

  /** Opens faction `id`'s doctrine (or closes it) in place of any soldiers or gun. */
  selectFaction(id: number | null) {
    this.#selection = [];
    this.selectedGun = null;
    this.selectedFaction = id;
  }

  /** The one selected soldier, or `null` when none or several are selected. */
  get selected(): number | null {
    return this.selection.length === 1 ? this.selection[0] : null;
  }

  set selected(id: number | null) {
    this.selection = id === null ? [] : [id];
  }

  get editable() {
    return !!this.scenario && this.battle.phase === 'setup' && !this.battle.busy;
  }

  /** The first setup once the catalog arrives: `initial` (from Map Maker) or the first map. */
  /** The first setup: `initial` (a Map Maker test), else the built-in scenario `presetKey`
   * (`scenario:<id>`) when the catalog has it, else the first built-in map. */
  fromCatalog(catalog: Catalog, initial: ScenarioDocument | null, presetKey: string | null = null) {
    const builtIn = initial
      ? undefined
      : catalog.scenarios.find((p) => `scenario:${p.id}` === presetKey);
    this.mapId = initial
      ? 'editor'
      : builtIn
        ? `scenario:${builtIn.id}`
        : (catalog.maps[0]?.id ?? '');
    this.description =
      initial?.description ?? builtIn?.description ?? catalog.maps[0]?.description ?? '';
    const next = initial
      ? structuredClone(initial.scenario)
      : builtIn
        ? structuredClone(builtIn.scenario)
        : emptySkirmishScenario(catalog, catalog.maps[0].map);
    this.scenario = next;
    this.lastNumericTimeLimit = next.timeLimit ?? catalog.defaultTimeLimit;
    this.selection = [];
    this.history.clear();
  }

  canLeave() {
    return (
      !(this.history.canUndo || this.history.canRedo) ||
      window.confirm('Leave this setup? Your current deployment and undo history will be lost.')
    );
  }

  clear() {
    this.scenario = null;
    this.history.clear();
    this.selection = [];
    this.viewer = { kind: 'allSeeing' };
  }

  select(id: number | null) {
    this.selected = id;
  }

  /** A click on the live battle map inspects the soldier or heavy MG under it (`livePick`). */
  liveClick(x: number, y: number) {
    if (!this.scenario || this.battle.phase === 'setup' || this.battle.busy) return;
    const pick = livePick(this.battle.snapshot, x, y, PICK_RADIUS_M);
    if (pick?.kind === 'gun') this.selectGun(pick.id);
    else this.selected = pick?.id ?? null;
  }

  /**
   * Keeps `candidate` (and selects `selection`) if Rust accepts it as a setup; otherwise shows
   * Rust's reasons and keeps the current setup. Resolves to whether it was kept.
   */
  async apply(candidate: Scenario, selection: number[]): Promise<boolean> {
    const battle = this.battle;
    const client = battle.client;
    if (!client || !this.editable) return false;
    const token = battle.generation;
    battle.busy = true;
    battle.error = '';
    try {
      const validation = await client.validate(candidate, false);
      if (token !== battle.generation) return false;
      if (validation.valid) {
        this.remember();
        this.scenario = candidate;
        this.selection = selection;
        return true;
      }
      battle.error = validation.issues.map((issue) => issue.message).join(' ');
    } catch (e) {
      if (token === battle.generation) battle.error = message(e);
    } finally {
      if (token === battle.generation) battle.busy = false;
    }
    return false;
  }

  /**
   * Replaces the setup with `next` for edits Rust checks at analysis (doctrine, names); quick
   * successive edits of the same selection undo as one step.
   */
  edit(next: Scenario) {
    if (!this.editable) return;
    this.remember(`edit:${this.selection.join(',')}`);
    this.scenario = next;
  }

  editUnit(id: number, patch: Partial<UnitPlacement>) {
    if (!this.scenario || !this.editable) return;
    this.remember(`unit:${id}`);
    this.scenario = withUnitPatch(this.scenario, id, patch);
  }

  /** Applies `change` to a copy of the setup as an edit of faction `id`'s doctrine; quick
   * successive edits of the same faction undo as one step. */
  editFaction(id: number, change: (draft: Scenario) => void) {
    if (!this.scenario || !this.editable) return;
    const draft = structuredClone(this.scenario);
    change(draft);
    this.remember(`faction:${id}`);
    this.scenario = draft;
  }

  /** The setup as it stands, for the history. */
  private entry(): SetupEntry | null {
    const scenario = this.scenario;
    return (
      scenario && {
        scenario,
        mapId: this.mapId,
        description: this.description,
        viewer: this.viewer,
        lastNumericTimeLimit: this.lastNumericTimeLimit,
        selection: this.selection,
        gun: this.selectedGun,
      }
    );
  }

  /** Records the current setup before a change replaces it. */
  private remember(coalesce: string | null = null) {
    const before = this.entry();
    if (before) this.history.record(before, coalesce);
  }

  private restore(entry: SetupEntry | null) {
    if (!entry) return;
    this.battle.error = '';
    if (this.mapId !== entry.mapId) {
      this.viewer = entry.viewer;
      this.inspectX = this.inspectY = 0;
      this.selectedFaction = null;
    }
    this.mapId = entry.mapId;
    this.description = entry.description;
    this.scenario = entry.scenario;
    this.lastNumericTimeLimit = entry.lastNumericTimeLimit;
    this.#selection = entry.selection;
    this.selectedGun = entry.gun;
  }

  /** Steps the setup back (Ctrl+Z) or forward (Ctrl+Y / Ctrl+Shift+Z). */
  travel(direction: 'undo' | 'redo') {
    const current = this.entry();
    if (!current || !this.editable) return;
    this.restore(direction === 'undo' ? this.history.undo(current) : this.history.redo(current));
  }

  changeTimeLimitMinutes(input: HTMLInputElement) {
    const scenario = this.scenario;
    if (!scenario || !this.editable) return;
    const seconds = timeLimitSeconds(input.value);
    if (seconds === null) {
      this.battle.error = 'Time limit must be between 1 second and 60 minutes.';
      const limit = scenario.timeLimit;
      input.value = limit === null ? '' : String(Number((limit / 60).toFixed(2)));
      return;
    }
    this.battle.error = '';
    if (seconds === scenario.timeLimit) return;
    this.remember();
    this.lastNumericTimeLimit = seconds;
    this.scenario = { ...scenario, timeLimit: seconds };
  }

  /** Sets the battle's seed; `null` (not a seed) keeps the current one and says why. */
  changeSeed(seed: number | null) {
    const scenario = this.scenario;
    if (!scenario || !this.editable) return;
    this.battle.error = seed === null ? SEED_ERROR : '';
    if (seed === null || seed === scenario.seed) return;
    this.remember();
    this.scenario = { ...scenario, seed };
  }

  toggleNoTimeLimit(unlimited: boolean) {
    const scenario = this.scenario;
    const catalog = this.battle.catalog;
    if (!scenario || !catalog || !this.editable) return;
    this.battle.error = '';
    if (unlimited === (scenario.timeLimit === null)) return;
    this.remember();
    if (unlimited && scenario.timeLimit !== null) this.lastNumericTimeLimit = scenario.timeLimit;
    const limit = unlimited ? null : this.lastNumericTimeLimit || catalog.defaultTimeLimit;
    this.scenario = { ...scenario, timeLimit: limit };
  }

  /** Loads a built-in map (`<id>`), built-in scenario (`scenario:<id>`) or saved record. */
  async changeMap(id: string) {
    const catalog = this.battle.catalog;
    if (!catalog || !this.battle.client || !this.editable) return;
    const preset = catalog.maps.find((map) => map.id === id);
    const builtIn = catalog.scenarios.find((p) => `scenario:${p.id}` === id);
    const entry = this.battle.saved.find((item) => `saved:${item.id}` === id);
    let next: Scenario;
    let description: string;
    if (builtIn) {
      next = structuredClone(builtIn.scenario);
      description = builtIn.description;
    } else if (preset) {
      next = emptySkirmishScenario(catalog, preset.map);
      description = preset.description;
    } else if (entry) {
      const loaded = await this.loadSaved(entry.document);
      if (!loaded) return;
      next = loaded;
      description = entry.document.description;
    } else return;
    if (this.history.canUndo || this.history.canRedo) this.remember();
    this.description = description;
    this.scenario = next;
    this.selectedFaction = null;
    this.lastNumericTimeLimit = next.timeLimit ?? catalog.defaultTimeLimit;
    this.mapId = id;
    this.viewer = { kind: 'allSeeing' };
    this.selectGun(null);
    this.inspectX = 0;
    this.inspectY = 0;
    this.battle.error = '';
  }

  /** A saved record's scenario if Rust finds it structurally valid, else `null` (error shown). */
  private async loadSaved(document: ScenarioDocument): Promise<Scenario | null> {
    const battle = this.battle;
    battle.busy = true;
    const token = battle.generation;
    try {
      const candidate = structuredClone(document.scenario);
      const validation = await battle.checkStructure(candidate);
      if (token !== battle.generation) return null;
      if (validation.structuralValid) return candidate;
      battle.error = validation.issues.map((issue) => issue.message).join(' ');
    } catch (e) {
      if (token === battle.generation) battle.error = message(e);
    } finally {
      if (token === battle.generation) battle.busy = false;
    }
    return null;
  }

  /** Removes every soldier, squad and gun; the map, objectives and time limit stay. */
  clearForces() {
    const scenario = this.scenario;
    if (!scenario || !this.editable) return;
    this.battle.error = '';
    this.remember();
    this.selectGun(null);
    this.scenario = withForcesCleared(scenario);
  }

  async start() {
    if (!this.scenario) return;
    const mapAtStart = this.mapId;
    const setup = this.scenario;
    if (!(await this.battle.start(structuredClone(skirmishRun(setup)), this.viewer))) return;
    this.startingMapId = mapAtStart;
    this.startingSetup = setup;
    // A soldier selected in setup stays selected, so the inspector follows him into the battle;
    // a group selection does not.
    if (this.selection.length > 1) this.selection = [];
  }

  reset() {
    if (!this.battle.reset() || !this.startingSetup) return;
    // The battle ran `skirmishRun(setup)`; setup gets back the scenario as it was, Officer Mode
    // defaults included.
    this.scenario = structuredClone(this.startingSetup);
    this.mapId = this.startingMapId;
    this.selectGun(null);
  }

  changeViewer(next: Viewer) {
    this.viewer = next;
    this.battle.setViewer(next);
  }
}
