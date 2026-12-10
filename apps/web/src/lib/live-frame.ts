/**
 * Live battle-frame helpers shared by the Skirmish and Officer Mode workspaces: builds the
 * `CompactSnapshotView` for a Worker `compactSnapshot` reply and resolves the inspected soldier's
 * live state from either frame kind. Presentation only; decodes what the Worker sent.
 */
import { CompactSnapshotView, isCompactFrame, type LiveFrame } from './compact-snapshot';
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

/** Live state of soldier `unitId` in `frame`, filled with the latest inspection replies. */
export function liveUnitState(
  frame: LiveFrame | null,
  unitId: number | null,
  inspectedInventory: { unitId: number; inventory: InventorySnapshot } | null,
  inspectedContacts: UnitContactsUpdate | null,
): UnitSnapshot | null {
  if (!frame || unitId === null) return null;
  if (!isCompactFrame(frame)) return frame.units.find((u) => u.id === unitId) ?? null;
  const inv =
    inspectedInventory?.unitId === unitId ? inspectedInventory.inventory : EMPTY_INVENTORY;
  const inspected = inspectedContacts?.unitId === unitId ? inspectedContacts : null;
  return frame.unitSnapshot(
    unitId,
    inv,
    inspected?.contacts ?? [],
    inspected?.morale ?? null,
    inspected?.weapon ?? null,
    inspected?.vitals ?? null,
  );
}

/**
 * True while a compact frame's inspected soldier has no inventory reply yet. Never true for an
 * enemy whose supply fog of war withholds: the Worker sends no inventory for it.
 */
export function inventoryPending(
  frame: LiveFrame | null,
  unitId: number | null,
  inspectedInventory: { unitId: number } | null,
): boolean {
  if (!frame || !isCompactFrame(frame) || unitId === null) return false;
  if (inspectedInventory?.unitId === unitId) return false;
  const index = frame.indexOf(unitId);
  return index === undefined || !frame.supplyWithheld(index);
}

/** Nearest visible, unfled soldier within `radius` m of `(x, y)` in either frame kind. */
export function nearestLiveUnit(
  frame: LiveFrame | null,
  x: number,
  y: number,
  radius: number,
): number | null {
  if (!frame) return null;
  if (isCompactFrame(frame)) return frame.findNearest(x, y, radius);
  let bestId: number | null = null;
  let bestDist = radius;
  for (const u of frame.units) {
    if (u.behavior === 'fled') continue;
    const d = Math.hypot(u.position.x - x, u.position.y - y);
    if (d < bestDist) {
      bestDist = d;
      bestId = u.id;
    }
  }
  return bestId;
}
