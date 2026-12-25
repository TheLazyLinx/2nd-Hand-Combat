/**
 * Map Maker library controller (Svelte 5 runes): the IndexedDB scenario list, save / save as copy,
 * open, import, duplicate, rename and delete, JSON export, built-in copies, and the
 * unsaved-changes guard. Works on the `MakerSession`; storage and parsing live in
 * `lib/scenario-library.ts`.
 * Invariants: an async result is applied only if no other document was loaded meanwhile
 * (`documentGeneration` / `loadRequestId`); opening or importing never discards unsaved edits
 * without the guard; stored records are never rewritten on load.
 */
import { blankDocument, copy, fingerprint, presetDocument } from '../../lib/editor';
import {
  deleteScenario,
  downloadScenario,
  listScenarios,
  renameScenario,
  saveScenario,
  type SavedScenario,
  type UnsupportedSavedScenario,
} from '../../lib/scenario-library';
import { MAX_DOCUMENT_BYTES, parseScenarioDocument } from '../../lib/scenario-document';
import type { ScenarioDocument } from '../../lib/types';
import type { MakerSession } from './maker-session.svelte';

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

export class MakerLibrary {
  saved = $state.raw<SavedScenario[]>([]);
  /** Stored records that cannot be opened: shown with the reason so they can be deleted. */
  unsupported = $state.raw<UnsupportedSavedScenario[]>([]);
  /** The action waiting on the unsaved-changes dialog, if it is open. */
  guardAction = $state.raw<(() => void) | null>(null);
  deleteId = $state<string | null>(null);
  renameId = $state<string | null>(null);
  renameValue = $state('');

  constructor(private readonly m: MakerSession) {}

  /** A rename, delete or unsaved-changes dialog is open. */
  get dialogOpen(): boolean {
    return this.renameId !== null || this.deleteId !== null || this.guardAction !== null;
  }

  /** Closes the open dialog without acting. */
  cancelDialog() {
    this.renameId = null;
    this.deleteId = null;
    this.guardAction = null;
  }

  async refresh() {
    if (!this.m.catalog || this.m.disposed) return;
    try {
      const library = await listScenarios();
      if (this.m.disposed) return;
      this.saved = library.saved;
      this.unsupported = library.unsupported;
    } catch (e) {
      if (!this.m.disposed) this.m.error = message(e);
    }
  }

  exportDocument() {
    if (!this.m.doc) return;
    try {
      downloadScenario(this.m.doc);
    } catch (e) {
      this.m.error = message(e);
    }
  }

  /** Runs `action` now, or after the unsaved-changes dialog when the draft is dirty. */
  guard(action: () => void) {
    if (this.m.dirty) this.guardAction = action;
    else action();
  }

  continueGuarded() {
    const action = this.guardAction;
    this.guardAction = null;
    action?.();
  }

  async save(asNew = false): Promise<boolean> {
    const m = this.m;
    if (!m.session || !m.analysis || !m.analysisCurrent || !m.analysis.structuralValid) {
      m.error = 'Wait for validation and fix structural errors before saving.';
      return false;
    }
    const generation = m.documentGeneration;
    try {
      m.error = '';
      const candidate = copy(m.session.document);
      const result = await saveScenario(
        candidate,
        asNew || !m.session.savedId
          ? undefined
          : { id: m.session.savedId, snapshot: m.session.savedSnapshot },
      );
      if (m.disposed || generation !== m.documentGeneration || !m.session) {
        await this.refresh();
        return false;
      }
      m.update({ savedId: result.id, savedSnapshot: fingerprint(candidate) });
      await this.refresh();
      return true;
    } catch (e) {
      if (!m.disposed && generation === m.documentGeneration) {
        m.error = message(e);
        await this.refresh();
      }
      return false;
    }
  }

  async saveAndContinue() {
    if (!(await this.save())) return;
    if (this.m.dirty) {
      this.m.error = 'The scenario changed while saving. Save again before leaving.';
      return;
    }
    this.continueGuarded();
  }

  async duplicate(item: SavedScenario) {
    try {
      const document = copy(item.document);
      document.name = `${document.name} copy`.slice(0, 100);
      await saveScenario(document);
      await this.refresh();
    } catch (e) {
      this.m.error = message(e);
    }
  }

  requestRename(item: SavedScenario) {
    this.renameId = item.id;
    this.renameValue = item.document.name;
  }

  async confirmRename() {
    const m = this.m;
    const targetId = this.renameId;
    if (!targetId || !m.catalog) return;
    try {
      const updated = await renameScenario(targetId, this.renameValue);
      const open = !m.disposed && m.session?.savedId === targetId ? m.session : null;
      if (open && m.dirty) {
        // The draft keeps its edits and takes the new name; saving then compares against the
        // renamed record. A record changed in another tab still refuses the save.
        const { name } = updated.document;
        const renamed = (d: ScenarioDocument) => ({ ...d, name });
        m.update({
          document: renamed(open.document),
          savedSnapshot: open.savedSnapshot && fingerprint(renamed(JSON.parse(open.savedSnapshot))),
        });
        m.requestAnalysis();
      } else if (open) {
        const nextDoc = copy(updated.document);
        m.update({ document: nextDoc, savedSnapshot: fingerprint(nextDoc) });
        m.width = nextDoc.scenario.map.width;
        m.height = nextDoc.scenario.map.height;
        m.requestAnalysis();
      }
    } catch (e) {
      m.error = message(e);
    }
    this.renameId = null;
    await this.refresh();
  }

  async confirmDelete() {
    if (!this.deleteId) return;
    try {
      await deleteScenario(this.deleteId);
      if (this.m.session?.savedId === this.deleteId) {
        this.m.update({ savedId: null, savedSnapshot: null });
      }
      this.deleteId = null;
      await this.refresh();
    } catch (e) {
      this.m.error = message(e);
    }
  }

  /** Opens a stored record after Rust confirms it is structurally valid. */
  async openSaved(item: SavedScenario) {
    const m = this.m;
    const token = ++m.loadRequestId;
    const startGeneration = m.documentGeneration;
    const startRevision = m.revision;
    const startFingerprint = m.session ? fingerprint(m.session.document) : null;
    try {
      if (!m.client) throw new Error('Simulation is not ready.');
      const result = await m.client.analyze(item.document.scenario, startRevision);
      if (m.disposed || token !== m.loadRequestId || m.documentGeneration !== startGeneration)
        return;
      if (!result.structuralValid)
        throw new Error(result.issues.map((issue) => issue.message).join(' '));
      const currentFingerprint = m.session ? fingerprint(m.session.document) : null;
      if (m.revision !== startRevision || currentFingerprint !== startFingerprint) {
        this.guard(() => m.load(item.document, item.id));
        return;
      }
      m.load(item.document, item.id);
    } catch (e) {
      if (!m.disposed && token === m.loadRequestId) m.error = message(e);
    }
  }

  private async importSaved(document: ScenarioDocument) {
    const m = this.m;
    m.load(document);
    const generation = m.documentGeneration;
    try {
      const result = await saveScenario(document);
      if (!m.disposed && generation === m.documentGeneration && m.session) {
        m.update({ savedId: result.id, savedSnapshot: fingerprint(document) });
      }
      await this.refresh();
    } catch (e) {
      m.error = message(e);
    }
  }

  /** Handles the file input: size limit, envelope parse, Rust structural check, then guard. */
  async imported(event: Event) {
    const m = this.m;
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    const token = ++m.loadRequestId;
    try {
      if (file.size > MAX_DOCUMENT_BYTES)
        throw new Error('Scenario files must be no larger than 8 MiB.');
      if (!m.client || !m.catalog) throw new Error('Simulation is not ready.');
      const document = parseScenarioDocument(await file.text());
      if (m.disposed || token !== m.loadRequestId) return;
      const result = await m.client.analyze(document.scenario, m.revision);
      if (m.disposed || token !== m.loadRequestId) return;
      if (!result.structuralValid)
        throw new Error(result.issues.map((issue) => issue.message).join(' '));
      this.guard(() => {
        void this.importSaved(document);
      });
    } catch (e) {
      if (!m.disposed && token === m.loadRequestId) m.error = message(e);
    }
  }

  /** Copies a built-in scenario (`scenario:<id>`) or map (`<id>`) into a new draft. */
  copyBuiltIn(mapId: string) {
    const catalog = this.m.catalog;
    if (!catalog) return;
    if (mapId.startsWith('scenario:')) {
      const preset = catalog.scenarios.find((s) => s.id === mapId.slice('scenario:'.length));
      if (preset) this.guard(() => this.m.load(presetDocument(preset)));
      return;
    }
    const preset = catalog.maps.find((m) => m.id === mapId);
    if (!preset) return;
    this.guard(() => {
      const d = blankDocument(catalog);
      d.name = preset.name;
      d.description = preset.description;
      d.scenario.map = copy(preset.map);
      this.m.load(d);
    });
  }

  newBlank(width: number, height: number) {
    const catalog = this.m.catalog;
    if (catalog) this.guard(() => this.m.load(blankDocument(catalog, width, height)));
  }
}
