/**
 * Live battle-frame helpers shared by the Skirmish and Officer Mode workspaces: builds the
 * `CompactSnapshotView` for a Worker `compactSnapshot` reply and resolves the inspected soldier's
 * live state from it and the inspection replies. Presentation only; decodes what the Worker sent.
 */
import { CompactSnapshotView } from './compact-snapshot';
import type { InventorySnapshot, UnitContactsUpdate, UnitSnapshot, WorkerReply } from './types';

/** Placeholder inventory while the inspected soldier's inventory is still in flight. */
export const EMPTY_INVENTORY: InventorySnapshot = {
  entries: [],
  leftHand: null,
  rightHand: null,
  weightGrams: 0,
  stowedVolumeMl: 0,
  maxWeightGrams: 0,
  maxStowedVolumeMl: 0,
  loadFactor: 1,
  uses: [],
};

type CompactReply = Extract<WorkerReply, { type: 'compactSnapshot' }>;

/** Zero-copy compact frame view over a Worker `compactSnapshot` reply. */
export function compactFrameFromMessage(message: CompactReply): CompactSnapshotView {
  return new CompactSnapshotView(
    message.tick,
    message.elapsed,
    message.unitCount,
    message.buffer,
    message.result,
    message.impacts,
    message.viewerContacts,
    message.objectives,
    message.officer,
    message.groups,
    message.emplacedWeapons,
  );
}

/**
 * Live state of soldier `unitId` in `frame`, filled with the latest inspection replies; `null`
 * until the first inspection reply for him arrives (one Worker round trip after selecting him).
 */
export function liveUnitState(
  frame: CompactSnapshotView | null,
  unitId: number | null,
  inspectedInventory: { unitId: number; inventory: InventorySnapshot } | null,
  inspection: UnitContactsUpdate | null,
): UnitSnapshot | null {
  if (!frame || unitId === null || inspection?.unitId !== unitId) return null;
  const inv =
    inspectedInventory?.unitId === unitId ? inspectedInventory.inventory : EMPTY_INVENTORY;
  return frame.unitSnapshot(unitId, inv, inspection);
}

/**
 * True while the inspected soldier has no inventory reply yet. Never true for an enemy whose
 * supply fog of war withholds: the Worker sends no inventory for it.
 */
export function inventoryPending(
  frame: CompactSnapshotView | null,
  unitId: number | null,
  inspectedInventory: { unitId: number } | null,
): boolean {
  if (!frame || unitId === null) return false;
  if (inspectedInventory?.unitId === unitId) return false;
  const index = frame.indexOf(unitId);
  return index === undefined || !frame.supplyWithheld(index);
}

/** Nearest visible, unfled soldier within `radius` m of `(x, y)`. */
export function nearestLiveUnit(
  frame: CompactSnapshotView | null,
  x: number,
  y: number,
  radius: number,
): number | null {
  return frame ? frame.findNearest(x, y, radius) : null;
}
