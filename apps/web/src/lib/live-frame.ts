/**
 * Live battle-frame helpers shared by the Skirmish and Officer Mode workspaces: builds the
 * `CompactSnapshotView` for a Worker `compactSnapshot` reply and resolves the inspected soldier's
 * live state from it and the inspection replies. Presentation only; decodes what the Worker sent.
 */
import { CompactSnapshotView } from './compact-snapshot';
import { GUN_PICK_RADIUS_M } from './guns';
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
export function compactFrameFromMessage(
  message: CompactReply,
  previous?: CompactSnapshotView | null,
): CompactSnapshotView {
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
    message.terrainDelta ?? (message.tick === 0 ? undefined : previous?.terrainDelta),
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

/** What a click on the live map picks. */
export type LivePick = { kind: 'soldier'; id: number } | { kind: 'gun'; id: number };

/**
 * What a click at `(x, y)` picks: the nearest shown heavy MG within `GUN_PICK_RADIUS_M`, unless
 * the nearest visible soldier within `soldierRadius` m is nearer and not one of its crew. The
 * gunner lies on his gun, so a click on a gun picks the gun; its crew list reaches the men.
 * Fog of war has already left out hostile guns never spotted.
 */
export function livePick(
  frame: CompactSnapshotView | null,
  x: number,
  y: number,
  soldierRadius: number,
): LivePick | null {
  if (!frame) return null;
  let gun: { id: number; d: number; crewIds: number[] } | null = null;
  for (const m of frame.emplacedWeapons) {
    const d = Math.hypot(m.position.x - x, m.position.y - y);
    if (d <= GUN_PICK_RADIUS_M && (!gun || d < gun.d)) gun = { id: m.id, d, crewIds: m.crewIds };
  }
  const soldier = frame.findNearest(x, y, soldierRadius);
  const index = soldier === null ? undefined : frame.indexOf(soldier);
  if (soldier === null || index === undefined) return gun && { kind: 'gun', id: gun.id };
  const soldierD = Math.hypot(frame.x(index) - x, frame.y(index) - y);
  if (gun && (gun.d <= soldierD || gun.crewIds.includes(soldier))) {
    return { kind: 'gun', id: gun.id };
  }
  return { kind: 'soldier', id: soldier };
}

/** A soldier's posture as the live inspector names it (ADR 0025, ADR 0027). */
export type Posture = 'standing' | 'kneeling' | 'crouched' | 'ducked' | 'prone';

/**
 * Live posture of soldier `unitId`: prone, else ducked below his cover, else crouched to it,
 * else kneeling or standing. `null` when the frame keeps it private (an enemy under fog of war,
 * or a soldier without a morale model) or he is down.
 */
export function livePosture(
  frame: CompactSnapshotView | null,
  unitId: number | null,
): Posture | null {
  if (!frame || unitId === null) return null;
  const i = frame.indexOf(unitId);
  if (i === undefined || frame.moraleState(i) === null) return null;
  const injury = frame.injuryState(i);
  if (injury === 'incapacitated' || injury === 'killed') return null;
  if (frame.prone(i)) return 'prone';
  if (frame.ducked(i)) return 'ducked';
  if (frame.crouched(i)) return 'crouched';
  return frame.kneeling(i) ? 'kneeling' : 'standing';
}
