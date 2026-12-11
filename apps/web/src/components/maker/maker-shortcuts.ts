/**
 * Map Maker keyboard shortcuts: Escape clears the selection, Delete removes it, G forms the
 * selected soldiers into a squad, and Ctrl/Cmd+Z / Ctrl/Cmd+Y (or Ctrl+Shift+Z) undo and redo.
 * Shortcuts are ignored while a text field or select has focus.
 */
import { isTypingTarget } from '../../lib/keyboard';
import { formSquad, removeSelection } from './maker-squads';
import type { MakerSession } from './maker-session.svelte';

/** Returns the window `keydown` handler for the Map Maker session `m`. */
export function makerShortcuts(m: MakerSession): (event: KeyboardEvent) => void {
  return (event) => {
    if (isTypingTarget(event.target)) return;
    if (event.key === 'Escape') {
      m.select(null);
      return;
    }
    if (!event.ctrlKey && !event.metaKey) {
      if (event.key === 'Delete') removeSelection(m);
      else if (event.key.toLowerCase() === 'g' && m.multiUnits.length > 0) formSquad(m);
      return;
    }
    const key = event.key.toLowerCase();
    if (key !== 'z' && key !== 'y') return;
    event.preventDefault();
    m.travel(key === 'y' || event.shiftKey ? 'redo' : 'undo');
  };
}
