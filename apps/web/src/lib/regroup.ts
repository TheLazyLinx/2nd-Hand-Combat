/**
 * The break between two linked battles, worked out from Rust's report (`RegroupReport`): where each
 * squad stands as the player posts it, which men would lie in a pit that faces the wrong way, what
 * the break and the second battle look like on the map, and what became of the squad leaders.
 *
 * Invariants:
 * - The men, their squads, the ground and the clock are Rust's and never change here; only whole
 *   squads move, onto the places the author gave an area.
 * - `breakScenario` holds nobody of the enemy, whoever watches.
 * - Rust has the last word on a deployment. A post offered here is one it is expected to accept.
 */
import { gunsOf } from './guns';
import type { CompactSnapshotView } from './compact-snapshot';
import type {
  Behavior,
  Deployment,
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

/** A squad that can fight on, with its record if it fought the first battle. */
export interface ReadySquad {
  group: GroupDefinition;
  men: UnitPlacement[];
  /** `null` for reinforcements. */
  tally: SquadTally | null;
}

/** Two men closer than this are in each other's way (`MIN_PLACEMENT_GAP_M`). */
const MAN_GAP_M = 0.5;
const PIT_HALF_M = 0.5;

const apart = (a: Point, b: Point) => Math.hypot(a.x - b.x, a.y - b.y) >= MAN_GAP_M;

/**
 * The report's deployment with the squads in `posts` on the places of their areas. Those that stay
 * keep their ground, and the others take the free places in the order of the squads. `null` when an
 * area has too few.
 */
export function deploy(report: RegroupReport, posts: Posts): Deployment | null {
  const authored = report.deployment;
  if (!authored) return null;
  const areaOf = (u: UnitPlacement) => (u.group === undefined ? undefined : posts[u.group]);
  const taken = authored.units.filter((u) => areaOf(u) === undefined).map((u) => u.position);
  const placed = new Map<number, Point>();
  for (const group of authored.groups) {
    const area = posts[group.id];
    if (area === undefined) continue;
    for (const man of authored.units.filter((u) => u.group === group.id)) {
      const place = report.deploymentAreas[area]?.places.find((p) =>
        taken.every((other) => apart(p, other)),
      );
      if (!place) return null;
      taken.push(place);
      placed.set(man.id, place);
    }
  }
  const units = authored.units.map((u) => ({ ...u, position: placed.get(u.id) ?? u.position }));
  return { ...authored, units };
}

/** `posts` with `groupId` sent to `area`, or back to where it was put with `null`. */
export function withPost(posts: Posts, groupId: number, area: number | null): Posts {
  const next: Record<number, number> = { ...posts };
  if (area === null) delete next[groupId];
  else next[groupId] = area;
  return next;
}

function inside(area: RegroupReport['deploymentAreas'][number], p: Point): boolean {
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
export function areasHolding(report: RegroupReport, men: readonly UnitPlacement[]): string[] {
  const holding = new Set(
    men.map((u) => report.deploymentAreas.find((area) => inside(area, u.position))?.name),
  );
  return report.deploymentAreas.map((area) => area.name).filter((name) => holding.has(name));
}

/** The men of `deployment` who would lie in a finished pit that does not cover them from the front. */
export function menInBlindPits(report: RegroupReport, deployment: Deployment): number[] {
  const blind = report.pits.filter((pit) => !pit.coversFront);
  const lies = ({ position: p }: UnitPlacement) =>
    blind.some(
      ({ position: pit }) =>
        Math.abs(p.x - pit.x) <= PIT_HALF_M && Math.abs(p.y - pit.y) <= PIT_HALF_M,
    );
  return deployment.units.filter(lies).map((u) => u.id);
}

/** Every squad with men for the second battle: those that fought, and the reinforcements. */
export function readySquads(
  report: RegroupReport,
  deployment: Deployment,
): { fought: ReadySquad[]; fresh: ReadySquad[] } {
  const squads = deployment.groups
    .map((group) => ({
      group,
      men: deployment.units.filter((u) => u.group === group.id),
      tally: report.squads.find((s) => s.group === group.id) ?? null,
    }))
    .filter((squad) => squad.men.length > 0);
  const isFresh = (squad: ReadySquad) => report.reinforcements.includes(squad.group.id);
  return { fought: squads.filter((s) => !isFresh(s)), fresh: squads.filter(isFresh) };
}

/** Squads that have nobody left to fight with, and any men outside a squad who are gone. */
export function spentSquads(report: RegroupReport): SquadTally[] {
  return report.squads.filter((s) => s.started > 0 && (s.fit === 0 || !report.deployment));
}

export const fitMen = (report: RegroupReport): ManReport[] =>
  report.men.filter((man) => man.fate === 'fit');

/** The second battle's objectives: what the side fought for is its own, as Rust starts it. */
function heldZones(setup: OperationSetup) {
  const fought = new Set(setup.first.objectiveZones.map((zone) => zone.id));
  return setup.second.objectiveZones.map((zone) =>
    fought.has(zone.id) ? { ...zone, initialOwner: setup.faction } : zone,
  );
}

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
 * The second battle as `deployment` starts it, to draw its frames with. Enemies who may stay away
 * are listed too; a frame shows only the men who are there and in sight.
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

const GONE: ReadonlySet<Behavior> = new Set(['dead', 'incapacitated', 'surrendered', 'fled']);

/** A squad leader who did not come through a battle. */
export interface LostLeader {
  id: number;
  groupId: number;
}

/** The men who led a squad into the first battle and were not fit after it. */
export function leadersLostInFirst(report: RegroupReport): LostLeader[] {
  return report.men.flatMap((man) =>
    man.led !== null && man.fate !== 'fit' ? [{ id: man.id, groupId: man.led }] : [],
  );
}

/** Those who led a squad into the second battle and are gone in `frame`, as far as it tells. */
export function leadersLostInSecond(
  report: RegroupReport,
  frame: CompactSnapshotView | null,
): LostLeader[] {
  const squads = report.deployment?.groups ?? [];
  return squads.flatMap(({ id: groupId, leader }) => {
    const id = report.squads.find((s) => s.group === groupId)?.leader ?? leader;
    const now = id === null || id === undefined ? null : (frame?.unitSummary(id) ?? null);
    return id != null && now && GONE.has(now.behavior) ? [{ id, groupId }] : [];
  });
}
