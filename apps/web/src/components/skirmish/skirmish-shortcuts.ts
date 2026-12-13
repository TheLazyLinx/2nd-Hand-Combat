/**
 * Skirmish keyboard shortcuts, given to the map keyboard controller (`battle-keyboard.ts`) as the
 * screen's own: "?" opens or closes the shortcut sheet in any phase, and Escape closes it (or
 * cancels the armed placement, a drag or the selection). In setup: Delete removes the selection,
 * R / Shift+R turns what is being placed or the selected gun, F cycles the squad formation, G
 * forms the selected soldiers into a squad, and Ctrl/Cmd+Z / Ctrl/Cmd+Y (or Ctrl+Shift+Z) undo
 * and redo. Keys are matched in `lib/battle-shortcuts.ts`. `shortcutSections` is the sheet's
 * list; keep it in step with the handlers.
 */
import type { ShortcutAction } from '../../lib/battle-shortcuts';
import type { SkirmishDeploy } from './skirmish-deploy.svelte';
import type { SkirmishSetup } from './skirmish-setup.svelte';

export interface Shortcut {
  keys: string;
  action: string;
}

/**
 * The shortcut sheet: setup controls, then those of the map and a live battle. `key` names the
 * key at a position (`event.code`) as printed on the player's keyboard, e.g. `Z` for `KeyW` on
 * AZERTY.
 */
export function shortcutSections(key: (code: string) => string): {
  title: string;
  items: Shortcut[];
}[] {
  const digits = (from: number, to: number) =>
    Array.from({ length: to - from + 1 }, (_, i) => key(`Digit${from + i}`)).join(' ');
  return [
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
        {
          keys: `${['KeyW', 'KeyA', 'KeyS', 'KeyD'].map(key).join(' ')} · arrows`,
          action: 'Pan the map while held',
        },
        { keys: 'Wheel', action: 'Zoom' },
        { keys: 'Right or middle drag', action: 'Pan the map' },
        { keys: `${key('Digit0')} · Home`, action: 'Fit the whole map' },
        { keys: 'Double-click a roster row', action: 'Centre the map on it' },
        { keys: 'Space', action: 'Pause or resume the battle' },
        { keys: `Shift + ${digits(1, 4)}`, action: 'Battle speed 0.5× · 1× · 2× · 4×' },
        { keys: 'Hover', action: 'Show the soldier or gun under the pointer' },
        { keys: 'Click a soldier', action: 'Inspect him during the battle' },
        { keys: '?', action: 'Show or hide this sheet' },
      ],
    },
  ];
}

export interface ShortcutTarget {
  setup: SkirmishSetup;
  deploy: SkirmishDeploy;
  inSetup: () => boolean;
  sheetOpen: () => boolean;
  setSheetOpen: (open: boolean) => void;
}

/** The Skirmish screen's own shortcuts; `true` when one handled `action`. */
export function skirmishShortcuts(
  t: ShortcutTarget,
): (action: ShortcutAction, event: KeyboardEvent) => boolean {
  return (action, event) => {
    if (action.kind === 'escape') {
      if (t.sheetOpen()) t.setSheetOpen(false);
      else t.deploy.cancel();
      return true;
    }
    if (action.kind === 'help') {
      t.setSheetOpen(!t.sheetOpen());
      return true;
    }
    if (!t.inSetup() || t.sheetOpen()) return false;
    switch (action.kind) {
      case 'undo':
      case 'redo':
        event.preventDefault();
        t.setup.travel(action.kind);
        return true;
      case 'delete':
        event.preventDefault();
        void t.deploy.removeSelected();
        return true;
      case 'rotate':
        t.deploy.rotate(action.reverse);
        return true;
      case 'formation':
        t.deploy.cycleFormation();
        return true;
      case 'group':
        if (t.setup.selection.length > 0) void t.deploy.formSquad();
        return true;
      default:
        return false;
    }
  };
}
