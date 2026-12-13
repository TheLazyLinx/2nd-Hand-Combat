/**
 * Map Maker keyboard shortcuts, given to the map keyboard controller (`battle-keyboard.ts`) as the
 * screen's own: Escape clears the selection, Delete removes it, G forms the selected soldiers
 * into a squad, and Ctrl/Cmd+Z / Ctrl/Cmd+Y (or Ctrl+Shift+Z) undo and redo. Keys are matched in
 * `lib/battle-shortcuts.ts`, which ignores them while a text field or select has focus; Undo
 * goes by the letter Z, so on AZERTY Ctrl+Z still undoes rather than panning.
 */
import type { ShortcutAction } from '../../lib/battle-shortcuts';
import { formSquad, removeSelection } from './maker-squads';
import type { MakerSession } from './maker-session.svelte';

/** The Map Maker session `m`'s own shortcuts; `true` when one handled `action`. */
export function makerShortcuts(
  m: MakerSession,
): (action: ShortcutAction, event: KeyboardEvent) => boolean {
  return (action, event) => {
    switch (action.kind) {
      case 'escape':
        m.select(null);
        return true;
      case 'delete':
        if (action.backspace) return false;
        removeSelection(m);
        return true;
      case 'group':
        if (m.multiUnits.length > 0) formSquad(m);
        return true;
      case 'undo':
      case 'redo':
        event.preventDefault();
        m.travel(action.kind);
        return true;
      default:
        return false;
    }
  };
}
