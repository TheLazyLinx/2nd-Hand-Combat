/**
 * Officer Mode keyboard shortcuts, given to the map keyboard controller
 * (`battle-keyboard.ts`) as the screen's own: "?" opens or closes the shortcut sheet; Escape
 * closes it, else stops recording a plan or returns to the Inspect tool; during the battle by default the
 * unmodified digit row's `1`–`7` (or `Numpad1`–`Numpad7`, by position, so AZERTY players press the
 * same keys without Shift) arm Move HQ, Inspect, Move / Advance, Hold at Point, Assault / Charge,
 * Fall Back / Rally and Beaten Zone; `G` groups the selected squads and Alt with a digit selects
 * a group again, in the briefing too. Options can swap the two digit bindings. Keys are matched in `lib/battle-shortcuts.ts`.
 * `officerShortcutSections` is the sheet's list; keep it in step with the handler.
 */
import { preferences } from '../preferences.svelte';
import type { ShortcutAction } from '../../lib/battle-shortcuts';
import type { Shortcut } from '../skirmish/skirmish-shortcuts';
import type { OfficerOrders } from './officer-orders.svelte';

/** The tools keys `1`–`7` arm, named as on their buttons. */
const TOOL_NAMES = [
  'Move HQ',
  'Inspect',
  'Move / Advance',
  'Hold at Point',
  'Assault / Charge',
  'Fall Back / Rally',
  'Fire Beaten Zone',
];

/** The shortcut sheet's sections; `key` names a key position as printed on the player's keyboard. */
export function officerShortcutSections(key: (code: string) => string): {
  title: string;
  items: Shortcut[];
}[] {
  const swap = preferences.value.digitsRecallGroups;
  const toolKey = (n: number) => (swap ? 'Alt + ' : '') + key(`Digit${n}`);
  return [
    {
      title: 'Orders',
      items: [
        ...TOOL_NAMES.map((name, i) => ({ keys: toolKey(i + 1), action: `Arm ${name}` })),
        { keys: 'Click your soldier or squad', action: 'Select the squad to order' },
        { keys: 'Drag a box', action: 'Select every squad with a man in it' },
        { keys: 'Shift + click or box', action: 'Add squads, or remove one by a click' },
        { keys: 'Right click', action: 'Send the selected squads there, or put an order away' },
        { keys: 'Right click while recording', action: 'Add a move to the unsent plan' },
        { keys: 'Shift + right click', action: 'Line up another place to go; let go to send' },
        { keys: 'Order, then Shift + click', action: 'Line up that order; let go to send' },
        { keys: 'Ctrl + Z', action: 'Undo placement, group or unsent plan edits' },
        { keys: 'Ctrl + Y · Ctrl + Shift + Z', action: 'Redo an edit' },
        { keys: 'G', action: 'Group the selected squads' },
        {
          keys: `${swap ? '' : 'Alt + '}${key('Digit1')}–${key('Digit9')}`,
          action: 'Select that group again',
        },
        { keys: 'Drag a squad before battle', action: 'Move the selected squads into place' },
        { keys: `${toolKey(1)}, then click`, action: 'Move the officer there' },
        { keys: 'Double-click a squad row', action: 'Centre the map on the squad' },
        { keys: 'Esc', action: 'Cancel targeting or recording, then clear the selection' },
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
        { keys: 'Space', action: 'Pause or resume the battle' },
        {
          keys: `Shift + ${[1, 2, 3, 4].map((d) => key(`Digit${d}`)).join(' ')}`,
          action: 'Battle speed 0.5× · 1× · 2× · 4×',
        },
        { keys: 'Hover', action: 'Show the soldier or gun under the pointer' },
        { keys: '?', action: 'Show or hide this sheet' },
      ],
    },
  ];
}

export interface OfficerShortcutTarget {
  orders: OfficerOrders;
  /** The battle is on and orders can be given. */
  canOrder: () => boolean;
  /** Squads are being placed before a battle, and can be grouped. */
  canPlace: () => boolean;
  sheetOpen: () => boolean;
  setSheetOpen: (open: boolean) => void;
}

/** The Officer Mode screen's own shortcuts; `true` when one handled `action`. */
export function officerShortcuts(
  t: OfficerShortcutTarget,
): (action: ShortcutAction, event: KeyboardEvent) => boolean {
  return (action, event) => {
    if (action.kind === 'help') {
      t.setSheetOpen(!t.sheetOpen());
      return true;
    }
    if (action.kind === 'escape') {
      if (t.sheetOpen()) t.setSheetOpen(false);
      else t.orders.escape();
      return true;
    }
    if (t.sheetOpen() || !(t.canOrder() || t.canPlace())) return false;
    if (action.kind === 'group') t.orders.groupSelected();
    else if (action.kind === 'recallGroup' || action.kind === 'digit') {
      const recall = (action.kind === 'digit') === preferences.value.digitsRecallGroups;
      if (recall) t.orders.recallGroup(action.digit);
      else if (t.canOrder()) t.orders.armByKey(action.digit);
    } else return false;
    event.preventDefault();
    return true;
  };
}
