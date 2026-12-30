/**
 * Undo/redo history of a Skirmish setup (Svelte 5 runes): each entry is the setup scenario with
 * the selection it had. `SkirmishSetup` records the state before every kept change; a run of
 * edits to the same thing (a doctrine slider dragged, a name typed) within `COALESCE_MS` counts
 * as one step.
 *
 * Invariant: entries are setups Rust already accepted, so restoring one needs no revalidation.
 */
import type { Scenario, Viewer } from '../../lib/types';

export interface SetupEntry {
  scenario: Scenario;
  mapId: string;
  description: string;
  viewer: Viewer;
  lastNumericTimeLimit: number;
  selection: number[];
  gun: number | null;
}

/** Steps kept; older ones are dropped. */
const LIMIT = 100;
/** Edits with the same key closer together than this merge into one step. */
const COALESCE_MS = 1000;

export class SetupHistory {
  #past = $state.raw<SetupEntry[]>([]);
  #future = $state.raw<SetupEntry[]>([]);
  #lastKey: string | null = null;
  #lastAt = 0;

  get canUndo() {
    return this.#past.length > 0;
  }

  get canRedo() {
    return this.#future.length > 0;
  }

  /**
   * Records `before`, the state a change is about to replace. Changes sharing a `coalesce` key
   * in quick succession keep only the state before the first of them.
   */
  record(before: SetupEntry, coalesce: string | null = null) {
    const now = Date.now();
    const merges =
      coalesce !== null && coalesce === this.#lastKey && now - this.#lastAt < COALESCE_MS;
    this.#lastKey = coalesce;
    this.#lastAt = now;
    this.#future = [];
    if (!merges) this.#past = [...this.#past, before].slice(-LIMIT);
  }

  /** The state to go back to from `current`, which becomes redoable; `null` with no history. */
  undo(current: SetupEntry): SetupEntry | null {
    const previous = this.#past.at(-1);
    if (!previous) return null;
    this.#past = this.#past.slice(0, -1);
    this.#future = [...this.#future, current];
    this.#lastKey = null;
    return previous;
  }

  /** The state to go forward to from `current`; `null` with nothing undone. */
  redo(current: SetupEntry): SetupEntry | null {
    const next = this.#future.at(-1);
    if (!next) return null;
    this.#future = this.#future.slice(0, -1);
    this.#past = [...this.#past, current];
    this.#lastKey = null;
    return next;
  }

  clear() {
    this.#past = [];
    this.#future = [];
    this.#lastKey = null;
  }
}
