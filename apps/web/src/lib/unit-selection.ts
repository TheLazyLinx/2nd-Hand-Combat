/**
 * Multi-soldier selection helpers for the deployment screens (Skirmish setup, Map Maker): the
 * Shift/Ctrl-click toggle, box (marquee) selection, picking the soldier under the cursor, moving a
 * selection together with the guns its squads serve, and removing a selection with any squad and
 * gun it leaves without soldiers.
 *
 * Invariant: pure; selections are soldier-ID arrays in the order they were chosen. Rust validates
 * every moved or reduced scenario before a screen keeps it.
 */
import { copy } from './editor';
import { deleteEmplaced, deleteGroup, dropMissingCommander } from './editor-entities';
import type { Point, Scenario, UnitPlacement } from './types';

/** Click radius (metres) for picking a placed soldier. */
export const PICK_RADIUS_M = 0.65;

/** Modifier keys held during a map or roster click. */
export interface Modifiers {
  /** Shift, Ctrl or Cmd: add to or remove from the selection instead of replacing it. */
  additive: boolean;
}

/** The selection after clicking soldier `id` (or empty ground, `null`). */
export function clickSelection(
  current: readonly number[],
  id: number | null,
  { additive }: Modifiers,
): number[] {
  if (!additive) return id === null ? [] : [id];
  if (id === null) return [...current];
  return current.includes(id) ? current.filter((x) => x !== id) : [...current, id];
}

/** The selection after box-selecting `boxed` (added to `current` when additive). */
export function boxSelection(
  current: readonly number[],
  boxed: readonly number[],
  { additive }: Modifiers,
): number[] {
  if (!additive) return [...boxed];
  return [...current, ...boxed.filter((id) => !current.includes(id))];
}

/** The nearest of `units` within `radius` of `point`, if any. */
export function unitAt(
  units: readonly UnitPlacement[],
  point: Point,
  radius = PICK_RADIUS_M,
): number | null {
  let best: number | null = null;
  let bestDistance = radius;
  for (const u of units) {
    const d = Math.hypot(u.position.x - point.x, u.position.y - point.y);
    if (d < bestDistance) {
      best = u.id;
      bestDistance = d;
    }
  }
  return best;
}

/** IDs of `units` inside the rectangle spanned by `a` and `b`. */
export function unitsInBox(units: readonly UnitPlacement[], a: Point, b: Point): number[] {
  const [x0, x1] = [Math.min(a.x, b.x), Math.max(a.x, b.x)];
  const [y0, y1] = [Math.min(a.y, b.y), Math.max(a.y, b.y)];
  return units
    .filter((u) => u.position.x >= x0 && u.position.x <= x1 && u.position.y >= y0)
    .filter((u) => u.position.y <= y1)
    .map((u) => u.id);
}

/** `ids` as a read-only set, for the renderer's selection rings. */
export function idSet(ids: Iterable<number>): ReadonlySet<number> {
  return new Set(ids);
}

/** Soldiers of squads `groupIds`, plus `extra` when given (e.g. an inspected soldier). */
export function soldiersOf(
  scenario: Scenario | null,
  groupIds: readonly number[],
  extra: number | null = null,
): ReadonlySet<number> {
  const ids = new Set<number>();
  for (const u of scenario?.units ?? []) {
    if (u.group !== undefined && groupIds.includes(u.group)) ids.add(u.id);
  }
  if (extra !== null) ids.add(extra);
  return ids;
}

/** All soldiers of squad `groupId`. */
export function squadMembers(scenario: Scenario, groupId: number): number[] {
  return scenario.units.filter((u) => u.group === groupId).map((u) => u.id);
}

/** Squads every one of whose soldiers is in `ids`. */
function wholeSquads(scenario: Scenario, ids: readonly number[]): Set<number> {
  const squads = new Set<number>();
  for (const g of scenario.groups) {
    const members = scenario.units.filter((u) => u.group === g.id);
    if (members.length > 0 && members.every((u) => ids.includes(u.id))) squads.add(g.id);
  }
  return squads;
}

/**
 * `scenario` with soldiers `ids` shifted by (`dx`, `dy`) metres; a gun moves with them when its
 * whole squad does. Positions keep two decimals.
 */
export function withUnitsMoved(
  scenario: Scenario,
  ids: readonly number[],
  dx: number,
  dy: number,
): Scenario {
  const next = copy(scenario);
  const shift = (p: Point) => ({
    x: Math.round((p.x + dx) * 100) / 100,
    y: Math.round((p.y + dy) * 100) / 100,
  });
  const squads = wholeSquads(next, ids);
  for (const u of next.units) if (ids.includes(u.id)) u.position = shift(u.position);
  for (const m of next.emplacedWeapons ?? []) {
    if (m.assignedGroup !== undefined && squads.has(m.assignedGroup)) {
      m.position = shift(m.position);
    }
  }
  return next;
}

/**
 * `scenario` without soldiers `ids`. A squad they leave empty (with no subgroups) is removed,
 * and so is the gun it served; squads they only led lose their designated leader.
 */
export function withUnitsRemoved(scenario: Scenario, ids: readonly number[]): Scenario {
  const next = copy(scenario);
  const emptied = [...wholeSquads(next, ids)].filter(
    (id) => !next.groups.some((g) => g.parent === id),
  );
  next.units = next.units.filter((u) => !ids.includes(u.id));
  for (const g of next.groups) {
    if (g.leader !== undefined && ids.includes(g.leader)) delete g.leader;
  }
  dropMissingCommander(next);
  for (const id of emptied) {
    for (const m of next.emplacedWeapons ?? []) {
      if (m.assignedGroup === id) deleteEmplaced(next, m.id);
    }
    deleteGroup(next, id);
  }
  return next;
}
