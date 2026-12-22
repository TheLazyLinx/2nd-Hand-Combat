/**
 * Officer Mode keyboard shortcuts, given to the map keyboard controller
 * (`battle-keyboard.ts`) as the screen's own: "?" opens or closes the shortcut sheet; Escape
 * closes it, else stops recording a plan or returns to the Inspect tool; during the battle the
 * unmodified digit row's `1`–`7` (or `Numpad1`–`Numpad7`, by position, so AZERTY players press the
 * same keys without Shift) arm Move HQ, Inspect, Move / Advance, Hold at Point, Assault / Charge,
 * Fall Back / Rally and Beaten Zone. Keys are matched in `lib/battle-shortcuts.ts`.
 * `officerShortcutSections` is the sheet's list; keep it in step with the handler.
 */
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
  return [
    {
      title: 'Orders',
      items: [
        ...TOOL_NAMES.map((name, i) => ({ keys: key(`Digit${i + 1}`), action: `Arm ${name}` })),
        { keys: 'Click a soldier of yours', action: 'Order his squad and inspect him' },
        { keys: `${key('Digit1')}, then click`, action: 'Move the officer there' },
        { keys: 'Shift + click', action: 'Add or remove a squad to order' },
        { keys: 'Double-click a squad row', action: 'Centre the map on the squad' },
        { keys: 'Esc', action: 'Stop recording a plan, or back to Inspect' },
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
    if (t.sheetOpen() || !t.canOrder() || action.kind !== 'digit') return false;
    if (!t.orders.armByKey(action.digit)) return false;
    event.preventDefault();
    return true;
  };
}
