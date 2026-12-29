/**
 * Local history of reversible edits in one briefing, battle or regroup. Snapshots refer to
 * immutable UI values only. A draft belongs to its recipient and leaves history when sent.
 */
interface Edit {
  label: string;
  scope?: string;
  swap: () => void;
}

export type Direction = 'undo' | 'redo';
const LIMIT = 100;

export class BattleEdits {
  private past = $state.raw<Edit[]>([]);
  private future = $state.raw<Edit[]>([]);
  recipient = $state('');

  constructor(private blocked: () => boolean) {}

  /** Call just before committing an accepted edit. Redo captures the value it replaces. */
  save<T>(label: string, read: () => T, apply: (value: T) => void, scope?: string) {
    let saved = read();
    const swap = () => {
      const current = read();
      apply(saved);
      saved = current;
    };
    this.past = [...this.past, { label, scope, swap }].slice(-LIMIT);
    this.future = [];
  }

  private next(direction: Direction) {
    const list = direction === 'undo' ? this.past : this.future;
    for (let i = list.length - 1; i >= 0; i--) {
      const edit = list[i];
      if (!edit.scope || edit.scope === this.recipient || edit.scope === 'queue') return edit;
    }
    return undefined;
  }

  label(direction: Direction) {
    return this.blocked() ? undefined : this.next(direction)?.label;
  }

  travel(direction: Direction) {
    const edit = this.next(direction);
    if (!edit || this.blocked()) return;
    if (direction === 'undo') {
      this.past = this.past.filter((e) => e !== edit);
      this.future = [...this.future, edit];
    } else {
      this.future = this.future.filter((e) => e !== edit);
      this.past = [...this.past, edit];
    }
    edit.swap();
  }

  discard(scope: string) {
    if (this.past.some((e) => e.scope === scope))
      this.past = this.past.filter((e) => e.scope !== scope);
    if (this.future.some((e) => e.scope === scope))
      this.future = this.future.filter((e) => e.scope !== scope);
  }

  clear() {
    this.past = [];
    this.future = [];
  }
}
