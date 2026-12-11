/**
 * Skirmish keyboard shortcuts. "?" opens or closes the shortcut sheet in any phase, and Escape
 * closes it (or cancels the armed placement, a drag or the selection). In setup: Delete removes
 * the selection, R / Shift+R turns what is being placed or the selected gun, F cycles the squad
 * formation, G forms the selected soldiers into a squad, and Ctrl/Cmd+Z / Ctrl/Cmd+Y (or
 * Ctrl+Shift+Z) undo and redo. Shortcuts stay quiet while a text field or select has focus.
 * `SHORTCUTS` is the sheet's list; keep it in step with the handler.
 */
import { isTypingTarget } from '../../lib/keyboard';
import type { SkirmishDeploy } from './skirmish-deploy.svelte';
import type { SkirmishSetup } from './skirmish-setup.svelte';

export interface Shortcut {
  keys: string;
  action: string;
}

/** The shortcut sheet: setup controls, then those of a live battle. */
export const SHORTCUTS: { title: string; items: Shortcut[] }[] = [
  {
    title: 'Deployment',
    items: [
      { keys: 'Click · drag a box', action: 'Select soldiers, a squad or a gun' },
      { keys: 'Shift / Ctrl + click', action: 'Add to or remove from the selection' },
      { keys: 'Drag the selection', action: 'Move soldiers or a gun' },
      { keys: 'Shift + click', action: 'Keep placing the armed squad or soldier' },
      { keys: 'R · Shift + R', action: 'Turn what you place, or the selected gun' },
      { keys: 'F', action: 'Next formation for the squad you place' },
      { keys: 'G', action: 'Form the selected soldiers into a squad' },
      { keys: 'Delete', action: 'Remove the selection' },
      { keys: 'Ctrl + Z', action: 'Undo' },
      { keys: 'Ctrl + Y · Ctrl + Shift + Z', action: 'Redo' },
      { keys: 'Esc · right click', action: 'Stop placing, or clear the selection' },
    ],
  },
  {
    title: 'Map and battle',
    items: [
      { keys: 'Wheel', action: 'Zoom' },
      { keys: 'Right or middle drag', action: 'Pan the map' },
      { keys: 'Hover', action: 'Show the soldier or gun under the pointer' },
      { keys: 'Click a soldier', action: 'Inspect him during the battle' },
      { keys: '?', action: 'Show or hide this sheet' },
    ],
  },
];

export interface ShortcutTarget {
  setup: SkirmishSetup;
  deploy: SkirmishDeploy;
  inSetup: () => boolean;
  sheetOpen: () => boolean;
  setSheetOpen: (open: boolean) => void;
}

/** Returns the window `keydown` handler for the Skirmish screen. */
export function skirmishShortcuts(t: ShortcutTarget): (event: KeyboardEvent) => void {
  return (event) => {
    if (event.key === 'Escape') {
      if (t.sheetOpen()) t.setSheetOpen(false);
      else t.deploy.cancel();
      return;
    }
    if (isTypingTarget(event.target)) return;
    if (event.key === '?') {
      t.setSheetOpen(!t.sheetOpen());
      return;
    }
    if (!t.inSetup() || t.sheetOpen()) return;
    const key = event.key.toLowerCase();
    if (event.ctrlKey || event.metaKey) {
      if (key !== 'z' && key !== 'y') return;
      event.preventDefault();
      t.setup.travel(key === 'y' || event.shiftKey ? 'redo' : 'undo');
      return;
    }
    if (key === 'delete' || key === 'backspace') {
      event.preventDefault();
      void t.deploy.removeSelected();
    } else if (key === 'r') t.deploy.rotate(event.shiftKey);
    else if (key === 'f') t.deploy.cycleFormation();
    else if (key === 'g' && t.setup.selection.length > 0) void t.deploy.formSquad();
  };
}
