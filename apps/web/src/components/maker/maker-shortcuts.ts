/**
 * Map Maker keyboard shortcuts, given to the map keyboard controller (`battle-keyboard.ts`) as the
 * screen's own: "?" opens or closes the shortcut sheet and Escape closes it, or else clears the
 * selection; Delete removes the selection, G forms the selected soldiers into a squad, and
 * Ctrl/Cmd+Z / Ctrl/Cmd+Y (or Ctrl+Shift+Z) undo and redo.
 * Keys do nothing to the map while a dialog is open; Escape cancels it. Keys are matched in
 * `lib/battle-shortcuts.ts`, which ignores them while a text field or select has focus; Undo
 * goes by the letter Z, so on AZERTY Ctrl+Z still undoes rather than panning. `makerShortcutSections`
 * is the sheet's list; keep it in step with the handlers.
 */
import type { ShortcutAction } from '../../lib/battle-shortcuts';
import type { Shortcut } from '../skirmish/skirmish-shortcuts';
import { formSquad, removeSelection } from './maker-squads';
import type { MakerSession } from './maker-session.svelte';

/** The shortcut sheet's open state, owned by the screen. */
export interface ShortcutSheetState {
  open: () => boolean;
  setOpen: (open: boolean) => void;
}

/** Map Maker's modal dialogs (rename, delete, unsaved changes). */
export interface DialogState {
  dialogOpen: boolean;
  cancelDialog: () => void;
}

/** The Map Maker session `m`'s own shortcuts; `true` when one handled `action`. */
export function makerShortcuts(
  m: MakerSession,
  sheet: ShortcutSheetState,
  dialogs: DialogState,
): (action: ShortcutAction, event: KeyboardEvent) => boolean {
  return (action, event) => {
    if (dialogs.dialogOpen) {
      if (action.kind === 'escape') dialogs.cancelDialog();
      // The browser's own undo would change, and focus, a field behind the dialog.
      if (action.kind === 'undo' || action.kind === 'redo') event.preventDefault();
      return true;
    }
    if (action.kind === 'help') {
      sheet.setOpen(!sheet.open());
      return true;
    }
    if (action.kind === 'escape') {
      if (sheet.open()) sheet.setOpen(false);
      else m.select(null, 'select');
      return true;
    }
    if (sheet.open()) return false;
    switch (action.kind) {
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

/**
 * Map Maker's shortcut sheet. `key` names the key at a position (`event.code`) as printed on the
 * player's keyboard, e.g. `Z` for `KeyW` on AZERTY.
 */
export function makerShortcutSections(key: (code: string) => string): {
  title: string;
  items: Shortcut[];
}[] {
  return [
    {
      title: 'Editing',
      items: [
        { keys: 'Click · drag', action: 'Use the armed tool: paint, place or select' },
        { keys: 'Shift / Ctrl + click · drag a box', action: 'Select several soldiers' },
        { keys: 'Drag the selection', action: 'Move the selected soldiers together' },
        { keys: 'G', action: 'Form the selected soldiers into a squad' },
        { keys: 'Delete', action: 'Remove the selection' },
        { keys: 'Esc', action: 'Stop placing and return to Select' },
        { keys: 'Ctrl + Z', action: 'Undo' },
        { keys: 'Ctrl + Y · Ctrl + Shift + Z', action: 'Redo' },
      ],
    },
    {
      title: 'Map',
      items: [
        {
          keys: `${['KeyW', 'KeyA', 'KeyS', 'KeyD'].map(key).join(' ')} · arrows`,
          action: 'Pan the map while held',
        },
        { keys: 'Wheel', action: 'Zoom' },
        { keys: 'Right or middle drag', action: 'Pan the map' },
        { keys: `${key('Digit0')} · Home`, action: 'Fit the whole map' },
        { keys: 'Hover (Select tool)', action: 'Show the soldier or gun under the pointer' },
        { keys: '?', action: 'Show or hide this sheet' },
      ],
    },
  ];
}
