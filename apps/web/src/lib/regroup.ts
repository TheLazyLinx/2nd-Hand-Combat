/**
 * The break between two linked battles, worked out from Rust's report (`RegroupReport`): where each
 * squad stands as the player posts it, what the break and the second battle look like on the map,
 * and what became of the squad leaders.
 *
 * Invariants:
 * - The men, their squads, the ground and the clock are Rust's and never change here; only whole
 *   squads move, onto the places the author gave an area.
 * - `breakScenario` holds nobody of the enemy, whoever watches.
 * - Rust has the last word on a deployment. A post offered here is one it is expected to accept.
 */
import { gunsOf } from './guns';
import { PICK_RADIUS_M } from './unit-selection';
import type { CompactSnapshotView } from './compact-snapshot';
import type {
  Behavior,
  Deployment,
  DeploymentAreas,
  Fate,
  GroupDefinition,
  ManReport,
  OperationSetup,
  Point,
  RegroupReport,
  Scenario,
  SquadTally,
  UnitPlacement,
  Viewer,
} from './types';

/** The area each moved squad is sent to, by its index. A squad not listed stays where it was put. */
export type Posts = Readonly<Record<number, number>>;

/** Where the player dragged men, by their IDs. No post moves them from there. */
export type Stands = ReadonlyMap<number, Point>;

export const NOBODY_DRAGGED: Stands = new Map();

/** `stands` with `men` where they are now. */
export const withStanding = (stands: Stands, men: readonly UnitPlacement[]): Stands =>
  new Map([...stands, ...men.map((u) => [u.id, u.position] as const)]);

/** `stands` without `men`, whose squad is posted instead. */
export function withoutStanding(stands: Stands, men: readonly UnitPlacement[]): Stands {
  const left = new Map(stands);
  for (const u of men) left.delete(u.id);
  return left;
}

/** A squad that can fight on, with its record if it fought the first battle. */
export interface ReadySquad {
  group: GroupDefinition;
  men: UnitPlacement[];
  /** `null` for reinforcements. */
  tally: SquadTally | null;
  /** How many of `men` are new, each in the place of a man taken prisoner. */
  replacements: number;
  /** Who leads it as the second battle starts, which may be a deputy. */
  leader: UnitPlacement | null;
}

/** Two men closer than this are in each other's way (`MIN_PLACEMENT_GAP_M`). */
const MAN_GAP_M = 0.5;

const apart = (a: Point, b: Point) => Math.hypot(a.x - b.x, a.y - b.y) >= MAN_GAP_M;

/**
 * `units` with the squads in `posts` on the places of their areas and the men in `stands` where the
 * player dragged them. Those that stay keep their ground, and the others take the free places in the
 * order of the squads. `null` when an area has too few.
 */
export function placeSquads(
  units: readonly UnitPlacement[],
  groups: readonly GroupDefinition[],
  areas: DeploymentAreas,
  posts: Posts,
  stands: Stands = NOBODY_DRAGGED,
): UnitPlacement[] | null {
  const areaOf = (u: UnitPlacement) =>
    u.group === undefined || stands.has(u.id) ? undefined : posts[u.group];
  const taken = units
    .filter((u) => areaOf(u) === undefined)
    .map((u) => stands.get(u.id) ?? u.position);
  const placed = new Map(stands);
  for (const group of groups) {
    const area = posts[group.id];
    if (area === undefined) continue;
    for (const man of units.filter((u) => u.group === group.id && !stands.has(u.id))) {
      const place = areas[area]?.places.find((p) => taken.every((other) => apart(p, other)));
      if (!place) return null;
      taken.push(place);
      placed.set(man.id, place);
    }
  }
  return units.map((u) => ({ ...u, position: placed.get(u.id) ?? u.position }));
}

/**
 * The squad of the man of `faction` nearest to `(x, y)`, if one stands close enough to pick: within
 * `radius` metres, or a little even if that is less.
 */
export function squadAt(
  units: readonly UnitPlacement[],
  faction: number,
  x: number,
  y: number,
  radius = 0,
): number | null {
  const far = (u: UnitPlacement) => Math.hypot(u.position.x - x, u.position.y - y);
  const near = units.filter(
    (u) => u.faction === faction && far(u) <= Math.max(radius, PICK_RADIUS_M),
  );
  return near.sort((a, b) => far(a) - far(b))[0]?.group ?? null;
}

/** The report's deployment with the squads posted as `posts` says; `null` when an area is full. */
export function deploy(report: RegroupReport, posts: Posts, stands?: Stands): Deployment | null {
  const authored = report.deployment;
  if (!authored) return null;
  const units = placeSquads(authored.units, authored.groups, report.deploymentAreas, posts, stands);
  return units && { ...authored, units };
}

/** `posts` with `groupId` sent to `area`, or back to where it was put with `null`. */
export function withPost(posts: Posts, groupId: number, area: number | null): Posts {
  const next: Record<number, number> = { ...posts };
  if (area === null) delete next[groupId];
  else next[groupId] = area;
  return next;
}

/** Whether all `men` stand in the areas marked out for them. */
export const allInside = (areas: DeploymentAreas, men: readonly UnitPlacement[]): boolean =>
  men.every((u) => areas.some((area) => inside(area, u.position)));

function inside(area: DeploymentAreas[number], p: Point): boolean {
  const { shape } = area;
  if (shape.kind === 'circle')
    return Math.hypot(p.x - shape.center.x, p.y - shape.center.y) <= shape.radius;
  return (
    p.x >= shape.x &&
    p.x <= shape.x + shape.width &&
    p.y >= shape.y &&
    p.y <= shape.y + shape.height
  );
}

/** The names of the areas `men` stand in, in the author's order. */
export function areasHolding(areas: DeploymentAreas, men: readonly UnitPlacement[]): string[] {
  const holding = new Set(men.map((u) => areas.find((area) => inside(area, u.position))?.name));
  return areas.map((area) => area.name).filter((name) => holding.has(name));
}

/** Every squad with men for the second battle: those that fought, and the reinforcements. */
export function readySquads(
  report: RegroupReport,
  deployment: Deployment,
): { fought: ReadySquad[]; fresh: ReadySquad[] } {
  const leaderOf = (groupId: number) => report.leaders.find((l) => l.group === groupId)?.leader;
  const squads = deployment.groups
    .map((group) => {
      const men = deployment.units.filter((u) => u.group === group.id);
      return {
        group,
        men,
        tally: report.squads.find((s) => s.group === group.id) ?? null,
        replacements: men.filter((u) => report.replacements.includes(u.id)).length,
        leader: men.find((u) => u.id === leaderOf(group.id)) ?? null,
      };
    })
    .filter((squad) => squad.men.length > 0);
  const isFresh = (squad: ReadySquad) => report.reinforcements.includes(squad.group.id);
  return { fought: squads.filter((s) => !isFresh(s)), fresh: squads.filter(isFresh) };
}

/** Squads that have nobody left to fight with, and any men outside a squad who are gone. */
export function spentSquads(report: RegroupReport): SquadTally[] {
  const goesOn = (s: SquadTally) =>
    report.deployment?.units.some((u) => (u.group ?? null) === s.group) ?? false;
  return report.squads.filter((s) => s.started > 0 && !goesOn(s));
}

export const fitMen = (report: RegroupReport): ManReport[] =>
  report.men.filter((man) => man.fate === 'fit');

/** How many men join the side for the second battle. */
export const freshMen = (report: RegroupReport): number =>
  report.deployment?.units.filter(
    (u) =>
      report.replacements.includes(u.id) ||
      (u.group !== undefined && report.reinforcements.includes(u.group)),
  ).length ?? 0;

/** The second battle's objectives: what the side fought for is its own, as Rust starts it. */
function heldZones(setup: OperationSetup) {
  const fought = new Set(setup.first.objectiveZones.map((zone) => zone.id));
  return setup.second.objectiveZones.map((zone) =>
    fought.has(zone.id) ? { ...zone, initialOwner: setup.faction } : zone,
  );
}

/** The names of what the side has to take in the second battle; none if it only has to hold. */
export const nextToTake = (setup: OperationSetup): string[] =>
  heldZones(setup)
    .filter((zone) => zone.initialOwner !== setup.faction)
    .map((zone) => zone.name);

function withOwnMen(setup: OperationSetup, deployment: Deployment): Scenario {
  const { second, faction } = setup;
  const own = { doctrine: deployment.doctrine };
  return {
    ...second,
    factions: second.factions.map((f) => (f.id === faction ? { ...f, ...own } : f)),
    objectiveZones: heldZones(setup),
    groups: deployment.groups,
    units: deployment.units,
  };
}

/** The ground of the second battle with the side's own men on it, and nobody else. */
export function breakScenario(setup: OperationSetup, deployment: Deployment): Scenario {
  const guns = gunsOf(setup.second).filter((gun) => gun.initialFaction === setup.faction);
  return { ...withOwnMen(setup, deployment), emplacedWeapons: guns };
}

/**
 * The second battle as `deployment` starts it, to draw its frames with. Every enemy is listed;
 * a frame shows only those in sight.
 */
export function secondScenario(setup: OperationSetup, deployment: Deployment): Scenario {
  const own = withOwnMen(setup, deployment);
  const enemy = (e: { faction: number }) => e.faction !== setup.faction;
  return {
    ...own,
    groups: [...own.groups, ...setup.second.groups.filter(enemy)],
    units: [...own.units, ...setup.second.units.filter(enemy)],
  };
}

/** The first battle before it starts, without the enemy unless `viewer` sees everything. */
export function briefingScenario(setup: OperationSetup, viewer: Viewer): Scenario {
  if (viewer.kind === 'allSeeing') return setup.first;
  const own = (e: { faction: number }) => e.faction === setup.faction;
  return {
    ...setup.first,
    groups: setup.first.groups.filter(own),
    units: setup.first.units.filter(own),
    emplacedWeapons: gunsOf(setup.first).filter((gun) => gun.initialFaction === setup.faction),
  };
}

/** A squad leader who did not come through a battle. */
export interface LostLeader {
  id: number;
  groupId: number;
}

/**
 * Whether a man who ends a battle so is lost to his squad: anything but fit (`Fate`). A broken man
 * is lost though he may still stand on the field; one who rallied before the end, or who is only
 * lightly wounded, is not.
 */
export const isLost = (fate: Fate): boolean => fate !== 'fit';

/** The men who led a squad into the first battle and were lost in it. */
export function leadersLostInFirst(report: RegroupReport): LostLeader[] {
  return report.men.flatMap((man) =>
    man.led !== null && isLost(man.fate) ? [{ id: man.id, groupId: man.led }] : [],
  );
}

/** Rust's `Fate::of`, read from how a frame shows a man. */
const FATE_OF: Partial<Record<Behavior, Fate>> = {
  dead: 'killed',
  incapacitated: 'incapacitated',
  fled: 'fled',
  surrendered: 'surrendered',
  routing: 'broken',
};

/**
 * What became of soldier `id` as `frame` has him, and whether the viewer sees him now rather than as
 * he was last reported; `null` when the frame has nothing of him.
 */
export function fateIn(
  frame: CompactSnapshotView,
  id: number,
): { fate: Fate; seen: boolean } | null {
  const now = frame.unitSummary(id);
  if (!now) return null;
  const morale: Fate | undefined =
    now.morale === 'surrendered' ? 'surrendered' : now.morale === 'broken' ? 'broken' : undefined;
  return { fate: FATE_OF[now.behavior] ?? morale ?? 'fit', seen: now.reportAge === null };
}

/** What the viewer knows of the men who led a squad into the second battle. */
export interface SecondLeaders {
  /** Seen lost. */
  lost: LostLeader[];
  /** Out of sight, and lost when last reported. */
  reportedLost: LostLeader[];
  /** Out of sight and fit when last reported, or not in the frame at all: nobody can say. */
  unknown: LostLeader[];
}

/**
 * Every man who led one of the side's squads in the second battle, by what `frame` tells of him:
 * the man who led it in (`RegroupReport.leaders`, deputies and fresh squads included) and each who
 * took over from him (`GroupSnapshot.ledBy`). Only a man seen fit is known to have come through.
 */
export function leadersLostInSecond(
  report: RegroupReport,
  frame: CompactSnapshotView,
): SecondLeaders {
  const known: SecondLeaders = { lost: [], reportedLost: [], unknown: [] };
  for (const { group: groupId, leader } of report.leaders) {
    const since = frame.groups.find((g) => g.groupId === groupId)?.ledBy ?? [];
    for (const id of new Set([leader, ...since])) {
      const now = fateIn(frame, id);
      const lost = now !== null && isLost(now.fate);
      const list = now?.seen ? (lost ? 'lost' : null) : lost ? 'reportedLost' : 'unknown';
      if (list) known[list].push({ id, groupId });
    }
  }
  return known;
}
