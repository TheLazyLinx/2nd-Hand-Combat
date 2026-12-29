/**
 * Squads dragged to other places before a battle, in Officer Mode's briefing and in linked battles.
 * Pure; Rust decides whether the men may stand there.
 */
import type { PlacementGhost } from './battlefield';
import { factionColor } from './factions';
import type { Point, Scenario, UnitPlacement } from './types';

/** What a refused move tells the player. It says no more, or it could give away a hidden enemy. */
export const NO_ROOM = 'There is no room for them there.';

const round2 = (v: number) => Math.round(v * 100) / 100;

/** The soldiers who are in one of the squads `groupIds` themselves. */
export function menOf(scenario: Scenario, groupIds: readonly number[]): UnitPlacement[] {
  return scenario.units.filter((u) => u.group !== undefined && groupIds.includes(u.group));
}

/**
 * `scenario` with the squads `groupIds`, and the guns they crew, shifted by (`dx`, `dy`) metres. It
 * keeps the same map.
 */
export function withSquadsMoved(
  scenario: Scenario,
  groupIds: readonly number[],
  dx: number,
  dy: number,
): Scenario {
  const shifted = <T extends { position: Point }>(item: T, group: number | undefined): T =>
    group !== undefined && groupIds.includes(group)
      ? {
          ...item,
          position: { x: round2(item.position.x + dx), y: round2(item.position.y + dy) },
        }
      : item;
  const { units, emplacedWeapons } = scenario;
  return {
    ...scenario,
    units: units.map((u) => shifted(u, u.group)),
    ...(emplacedWeapons && {
      emplacedWeapons: emplacedWeapons.map((gun) => shifted(gun, gun.assignedGroup)),
    }),
  };
}

/** Where the squads `groupIds` would stand, to show while they are dragged. */
export function squadsGhost(
  scenario: Scenario,
  groupIds: readonly number[],
  dx: number,
  dy: number,
): PlacementGhost | null {
  const moved = withSquadsMoved(scenario, groupIds, dx, dy);
  const men = menOf(moved, groupIds);
  if (men.length === 0) return null;
  const gun = moved.emplacedWeapons?.find(
    (m) => m.assignedGroup !== undefined && groupIds.includes(m.assignedGroup),
  );
  return {
    color: factionColor(scenario.factions, men[0].faction),
    soldiers: men.map((u) => u.position),
    gun: gun ? { position: gun.position, facingRad: gun.facingRad } : null,
    facingRad: null,
  };
}
