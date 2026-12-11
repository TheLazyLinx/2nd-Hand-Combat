/**
 * Squad deployment and organisation helpers shared by Skirmish and Map Maker: a squad template's
 * footprint (soldier and gun positions for an anchor and facing, in open order or a drill
 * formation), the default facing toward the enemy, placing a template as a group with its leader and emplaced gun, and forming, joining and
 * disbanding squads from selected soldiers.
 *
 * Invariant: pure. Each helper returns a new scenario (or edits a copy the caller owns) and never
 * decides validity; Rust validates every placement before a screen keeps it.
 */
import { copy } from './editor';
import { deleteGroup } from './editor-entities';
import type { Formation, Point, Scenario, SquadFormationLayout, SquadTemplate } from './types';

/** Names of the placement formations: drill formations, and `null` for open order. */
export function formationLabel(formation: Formation | null): string {
  if (formation === 'line') return 'Line';
  if (formation === 'skirmishLine') return 'Skirmish line';
  if (formation === 'column') return 'Column';
  return 'Open order';
}

/** Where a template's soldiers and gun stand for one anchor and facing. */
export interface SquadFootprint {
  members: { definitionId: string; position: Point; leader: boolean }[];
  gun: { definitionId: string; position: Point; ammoRounds: number } | null;
  facingRad: number;
}

export const round2 = (v: number) => Math.round(v * 100) / 100;

/** Smallest positive integers not in `used`, `count` of them, ascending. */
export function freeIds(used: Iterable<number>, count: number): number[] {
  const taken = new Set(used);
  const ids: number[] = [];
  for (let id = 1; ids.length < count; id++) if (!taken.has(id)) ids.push(id);
  return ids;
}

/** `offset` (forward, right) from `anchor` turned to `facingRad`; y grows southward. */
function local(anchor: Point, facingRad: number, offset: Point): Point {
  const cos = Math.cos(facingRad);
  const sin = Math.sin(facingRad);
  return {
    x: round2(anchor.x + offset.x * cos - offset.y * sin),
    y: round2(anchor.y + offset.x * sin + offset.y * cos),
  };
}

/** `template`'s layout for drill `formation`, or `null` for open order (or none offered). */
export function formationLayout(
  template: SquadTemplate,
  formation: Formation | null,
): SquadFormationLayout | null {
  return template.formations.find((l) => l.formation === formation) ?? null;
}

/**
 * Where `template` stands anchored at `anchor` and turned to `facingRad`: in `formation`'s layout
 * when the template offers it, else in its open-order layout.
 */
export function squadFootprint(
  template: SquadTemplate,
  anchor: Point,
  facingRad: number,
  formation: Formation | null = null,
): SquadFootprint {
  const layout = formationLayout(template, formation);
  return {
    members: template.members.map((m, k) => ({
      definitionId: m.definitionId,
      position: local(anchor, facingRad, layout?.offsets[k] ?? m.offset),
      leader: m.leader,
    })),
    gun: template.gun
      ? {
          definitionId: template.gun.definitionId,
          position: local(anchor, facingRad, template.gun.offset),
          ammoRounds: template.gun.ammoRounds,
        }
      : null,
    facingRad,
  };
}

/** Facing from `anchor` toward the centre of the other factions' soldiers, else the map centre. */
export function defaultFacing(scenario: Scenario, faction: number, anchor: Point): number {
  const enemies = scenario.units.filter((u) => u.faction !== faction);
  const target =
    enemies.length > 0
      ? {
          x: enemies.reduce((sum, u) => sum + u.position.x, 0) / enemies.length,
          y: enemies.reduce((sum, u) => sum + u.position.y, 0) / enemies.length,
        }
      : { x: scenario.map.width / 2, y: scenario.map.height / 2 };
  const dx = target.x - anchor.x;
  const dy = target.y - anchor.y;
  if (Math.hypot(dx, dy) < 1) return faction === scenario.factions[0]?.id ? 0 : Math.PI;
  // Quantised to 15° so a squad's line stays tidy on the grid.
  const step = Math.PI / 12;
  return Math.round(Math.atan2(dy, dx) / step) * step;
}

/** The next "<base> <n>" name among `faction`'s groups. */
function nextGroupName(scenario: Scenario, faction: number, base: string): string {
  const taken = new Set(scenario.groups.filter((g) => g.faction === faction).map((g) => g.name));
  let n = 1;
  while (taken.has(`${base} ${n}`)) n++;
  return `${base} ${n}`;
}

/**
 * `scenario` plus `template` as a new group of `faction` (its leader designated, its doctrine
 * copied) and, for a heavy MG team, its gun emplaced, held and assigned to the team. Placed in a
 * drill `formation` the template offers, the squad stands in that formation's slots and its
 * doctrine keeps the formation; otherwise it deploys in open order with the template's doctrine.
 */
export function withSquad(
  scenario: Scenario,
  template: SquadTemplate,
  faction: number,
  anchor: Point,
  facingRad: number,
  formation: Formation | null = null,
): { scenario: Scenario; groupId: number; unitIds: number[] } {
  const next = copy(scenario);
  const footprint = squadFootprint(template, anchor, facingRad, formation);
  const drill = formationLayout(template, formation)?.formation;
  const [groupId] = freeIds(
    next.groups.map((g) => g.id),
    1,
  );
  const unitIds = freeIds(
    next.units.map((u) => u.id),
    footprint.members.length,
  );
  footprint.members.forEach((m, k) => {
    next.units.push({
      id: unitIds[k],
      faction,
      definitionId: m.definitionId,
      position: m.position,
      doctrine: {},
      group: groupId,
    });
  });
  const leaderIndex = footprint.members.findIndex((m) => m.leader);
  next.groups.push({
    id: groupId,
    name: nextGroupName(next, faction, template.groupName),
    faction,
    ...(leaderIndex >= 0 ? { leader: unitIds[leaderIndex] } : {}),
    doctrine: drill ? { ...copy(template.doctrine), formation: drill } : copy(template.doctrine),
  });
  if (footprint.gun) {
    const mounts = next.emplacedWeapons ?? [];
    const [gunId] = freeIds(
      mounts.map((m) => m.id),
      1,
    );
    next.emplacedWeapons = [
      ...mounts,
      {
        id: gunId,
        definitionId: footprint.gun.definitionId,
        position: footprint.gun.position,
        facingRad: round2(facingRad),
        initialState: 'emplaced',
        initialFaction: faction,
        ammoRounds: footprint.gun.ammoRounds,
        assignedGroup: groupId,
        // A gun set down at deployment has not ranged its ground yet (ADR 0026 §4a).
        rangedIn: false,
      },
    ];
  }
  return { scenario: next, groupId, unitIds };
}

/** The leader a new squad of `ids` gets: its officer if it has one, else its lowest ID. */
function chooseLeader(scenario: Scenario, ids: readonly number[]): number {
  const members = scenario.units.filter((u) => ids.includes(u.id));
  const officer = members.find((u) => u.definitionId.includes('officer'));
  return officer?.id ?? Math.min(...members.map((u) => u.id));
}

/**
 * Moves soldiers `ids` into `groupId`: groups they leave lose them as leader, and a group left
 * with no soldiers and no subgroups is removed, handing its assigned guns to `groupId`.
 */
function moveIntoGroup(scenario: Scenario, ids: readonly number[], groupId: number) {
  const left = new Set<number>();
  for (const unit of scenario.units) {
    if (!ids.includes(unit.id) || unit.group === groupId) continue;
    if (unit.group !== undefined) {
      left.add(unit.group);
      const old = scenario.groups.find((g) => g.id === unit.group);
      if (old?.leader === unit.id) delete old.leader;
    }
    unit.group = groupId;
  }
  for (const id of left) {
    const empty =
      !scenario.units.some((u) => u.group === id) && !scenario.groups.some((g) => g.parent === id);
    if (!empty) continue;
    for (const mount of scenario.emplacedWeapons ?? []) {
      if (mount.assignedGroup === id) mount.assignedGroup = groupId;
    }
    deleteGroup(scenario, id);
  }
}

/**
 * Soldiers `ids` formed into a new squad named after `name` (numbered), led by their officer or
 * lowest ID; `null` when they are empty or not all of one faction.
 */
export function withSquadFormed(
  scenario: Scenario,
  ids: readonly number[],
  name = 'Squad',
): { scenario: Scenario; groupId: number } | null {
  const members = scenario.units.filter((u) => ids.includes(u.id));
  if (members.length === 0) return null;
  const faction = members[0].faction;
  if (members.some((u) => u.faction !== faction)) return null;
  const next = copy(scenario);
  const [groupId] = freeIds(
    next.groups.map((g) => g.id),
    1,
  );
  next.groups.push({
    id: groupId,
    name: nextGroupName(next, faction, name),
    faction,
    leader: chooseLeader(next, ids),
    doctrine: {},
  });
  moveIntoGroup(next, ids, groupId);
  return { scenario: next, groupId };
}

/** Soldiers `ids` added to squad `groupId`; `null` if any is of another faction. */
export function withSquadJoined(
  scenario: Scenario,
  ids: readonly number[],
  groupId: number,
): Scenario | null {
  const group = scenario.groups.find((g) => g.id === groupId);
  const members = scenario.units.filter((u) => ids.includes(u.id));
  if (!group || members.length === 0 || members.some((u) => u.faction !== group.faction)) {
    return null;
  }
  const next = copy(scenario);
  moveIntoGroup(next, ids, groupId);
  return next;
}

/** `scenario` without squad `groupId`; its soldiers stay on the map unassigned. */
export function withSquadDisbanded(scenario: Scenario, groupId: number): Scenario {
  const next = copy(scenario);
  deleteGroup(next, groupId);
  return next;
}

/** The squad whose soldiers are exactly `ids`, if there is one. */
export function squadOfExactly(scenario: Scenario, ids: readonly number[]): number | null {
  if (ids.length === 0) return null;
  const group = scenario.units.find((u) => u.id === ids[0])?.group;
  if (group === undefined) return null;
  const members = scenario.units.filter((u) => u.group === group);
  return members.length === ids.length && members.every((u) => ids.includes(u.id)) ? group : null;
}
