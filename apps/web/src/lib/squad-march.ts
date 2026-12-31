/**
 * Where several squads go when they are sent to one place together: side by side, facing the way
 * they march, in the order they stand in from left to right so that they do not cross. An officer
 * who goes with them keeps a little behind.
 *
 * Invariant: pure, and only a choice of points, as if the player had clicked one for each squad. It
 * reads the scenario and the viewer's own frame; Rust validates and carries out every order.
 */
import type { CompactSnapshotView } from './compact-snapshot';
import { groupSubtreeIds, resolveGroupDoctrineLocal } from './doctrine';
import { payloadPoint } from './order-plan';
import type { Doctrine, Formation, OrderPayload, OrderStep, Point, Scenario } from './types';

/** Men this far apart unless their doctrine says otherwise, as `formations/slots.rs` spaces them. */
const FILE_SPACING_M: Record<Formation, number> = {
  loose: 1.5,
  line: 1.5,
  skirmishLine: 5,
  column: 1.5,
};
/** Free ground between two squads. */
const SQUAD_GAP_M = 5;
/** The most front a squad gets: a deployed 1914 platoon of three covered about 120 m. */
const SQUAD_FRONT_MAX_M = 40;
/** How far behind the middle of his squads an officer goes. */
const OFFICER_BEHIND_M = 12;
/** Squads keep this far inside the map's edge. */
const EDGE_M = 1;

export interface MarchContext {
  scenario: Scenario;
  /** `null` before the battle. */
  frame: CompactSnapshotView | null;
  defaultDoctrine: Doctrine;
}

const round2 = (v: number) => Math.round(v * 100) / 100;
const mean = (values: readonly number[]) => values.reduce((a, b) => a + b, 0) / values.length;

/** Where soldier `id` is, if the viewer knows him to be fit and not broken (#310). */
function effectiveAt(frame: CompactSnapshotView, id: number): Point | null {
  const i = frame.indexOf(id);
  if (i === undefined || !frame.isFit(id)) return null;
  if (frame.behavior(i) === 'routing' || frame.moraleState(i) === 'broken') return null;
  return { x: frame.x(i), y: frame.y(i) };
}

/**
 * Where the soldiers of `groupId` and of the squads under it are, as far as the viewer knows: those
 * still fit to fight, or, when every one has broken, all who are still on the field.
 */
function positions({ scenario, frame }: MarchContext, groupId: number): Point[] {
  const groups = groupSubtreeIds(scenario.groups, groupId);
  const men = scenario.units.filter((u) => u.group !== undefined && groups.has(u.group));
  if (!frame) return men.map((u) => u.position);
  const fighting = men.flatMap(({ id }) => effectiveAt(frame, id) ?? []);
  if (fighting.length > 0) return fighting;
  return men.flatMap(({ id }) => {
    const i = frame.indexOf(id);
    return i !== undefined && frame.isFit(id) ? [{ x: frame.x(i), y: frame.y(i) }] : [];
  });
}

/** Where the leader of squad `groupId` is, as last seen or reported, while he can lead. */
function leaderAt(frame: CompactSnapshotView, groupId: number): Point | null {
  const leader = frame.groups.find((g) => g.groupId === groupId)?.leaderId;
  return leader == null ? null : effectiveAt(frame, leader);
}

/** As `groups::is_command_group`: an officer's party with fewer men than any squad under it. */
function isCommandGroup(scenario: Scenario, groupId: number): boolean {
  const men = (id: number) => scenario.units.filter((u) => u.group === id).length;
  const squads = scenario.groups
    .filter((g) => g.parent === groupId)
    .map((g) => men(g.id))
    .filter((n) => n > 0);
  return squads.length > 0 && men(groupId) < Math.min(...squads);
}

const median = (values: readonly number[]) => {
  const sorted = [...values].sort((a, b) => a - b);
  const n = sorted.length;
  return (sorted[(n - 1) >> 1] + sorted[n >> 1]) / 2;
};

/**
 * Whether `groupId` is known to have reached `point`, within `radius` metres, by the rule Rust
 * advances a plan by (`orders/places.rs`, `arrived`): a squad when its leader is there. A platoon's
 * squads each go to a place beside the point, around the middle of their leaders, so the platoon is
 * there when that middle is. A straggler or a routing man at the point does not count (#310).
 */
export function hasArrived(
  ctx: MarchContext,
  groupId: number,
  point: Point,
  radius: number,
): boolean {
  const { scenario, frame } = ctx;
  if (!frame) return false;
  const near = (p: Point) => Math.hypot(p.x - point.x, p.y - point.y) <= radius + 1e-9;
  if (isCommandGroup(scenario, groupId)) {
    const leaders = [...groupSubtreeIds(scenario.groups, groupId)]
      .filter((id) => !isCommandGroup(scenario, id))
      .flatMap((id) => leaderAt(frame, id) ?? []);
    if (leaders.length > 0) {
      return near({ x: median(leaders.map((p) => p.x)), y: median(leaders.map((p) => p.y)) });
    }
  }
  const leader = leaderAt(frame, groupId);
  return leader !== null && near(leader);
}

/** The middle of the squads `groupIds`, or `null` when nothing is known of any. */
function middleOf(ctx: MarchContext, groupIds: readonly number[]): Point | null {
  const men = groupIds.flatMap((id) => positions(ctx, id));
  return men.length === 0 ? null : { x: mean(men.map((p) => p.x)), y: mean(men.map((p) => p.y)) };
}

/** How much front squad `groupId` takes up. */
function frontage(ctx: MarchContext, groupId: number): number {
  const { formation, formationSpacing } = resolveGroupDoctrineLocal(
    ctx.scenario,
    groupId,
    ctx.defaultDoctrine,
  ).effective;
  const now = ctx.frame?.groups.find((g) => g.groupId === groupId)?.formation ?? formation;
  const spacing = formationSpacing > 0 ? formationSpacing : FILE_SPACING_M[now];
  const files = now === 'column' ? 2 : positions(ctx, groupId).length;
  return Math.min(SQUAD_FRONT_MAX_M - SQUAD_GAP_M, Math.max(1, files) * spacing);
}

/** The way from `from` to `to`, or the way the side of `groupId` advances when they are the same. */
function heading(ctx: MarchContext, groupId: number, from: Point | null, to: Point): Point {
  const [dx, dy] = from ? [to.x - from.x, to.y - from.y] : [0, 0];
  const length = Math.hypot(dx, dy);
  if (length > 1) return { x: dx / length, y: dy / length };
  const side = ctx.scenario.groups.find((g) => g.id === groupId)?.faction;
  const faction = ctx.scenario.factions.find((f) => f.id === side);
  return { x: faction?.patrolDirection === 'reverse' ? -1 : 1, y: 0 };
}

/**
 * The point each of `groupIds` goes to when all are sent to `to`, coming from `from` (by default
 * from where they are). One squad goes exactly where it was sent. A front too wide for the map is
 * drawn in to fit.
 */
export function placesAbreast(
  ctx: MarchContext,
  groupIds: readonly number[],
  to: Point,
  from: Point | null = null,
): Map<number, Point> {
  if (groupIds.length < 2) return new Map(groupIds.map((id) => [id, to]));
  const ahead = heading(ctx, groupIds[0], from ?? middleOf(ctx, groupIds), to);
  const right = { x: -ahead.y, y: ahead.x };
  const across = (p: Point) => p.x * right.x + p.y * right.y;
  const order = groupIds
    .map((id) => ({ id, at: middleOf(ctx, [id]), width: frontage(ctx, id) }))
    .sort((a, b) => (a.at ? across(a.at) : 0) - (b.at ? across(b.at) : 0) || a.id - b.id);
  const { width: mapWidth, height: mapHeight } = ctx.scenario.map;
  const front = order.reduce((sum, s) => sum + s.width, 0) + SQUAD_GAP_M * (order.length - 1);
  // The map's extent along the front.
  const room = Math.min(
    Math.abs(right.x) > 1e-6 ? (mapWidth - 2 * EDGE_M) / Math.abs(right.x) : Infinity,
    Math.abs(right.y) > 1e-6 ? (mapHeight - 2 * EDGE_M) / Math.abs(right.y) : Infinity,
  );
  const scale = Math.min(1, room / front);
  let edge = -front / 2;
  const offsets = order.map(({ width }) => {
    const middle = (edge + width / 2) * scale;
    edge += width + SQUAD_GAP_M;
    return { x: middle * right.x, y: middle * right.y };
  });
  // Moved as a whole to keep every squad on the map.
  const inside = (at: number, spread: number[], size: number) =>
    Math.max(EDGE_M - Math.min(...spread), Math.min(size - EDGE_M - Math.max(...spread), at));
  const x = inside(
    to.x,
    offsets.map((o) => o.x),
    mapWidth,
  );
  const y = inside(
    to.y,
    offsets.map((o) => o.y),
    mapHeight,
  );
  return new Map(
    order.map(({ id }, i) => [id, { x: round2(x + offsets[i].x), y: round2(y + offsets[i].y) }]),
  );
}

/** Where an officer goes who marches to `to` behind the squads `groupIds`. */
export function behindSquads(ctx: MarchContext, groupIds: readonly number[], to: Point): Point {
  if (groupIds.length === 0) return to;
  const ahead = heading(ctx, groupIds[0], middleOf(ctx, groupIds), to);
  const clamp = (v: number, size: number) => round2(Math.max(EDGE_M, Math.min(size - EDGE_M, v)));
  return {
    x: clamp(to.x - ahead.x * OFFICER_BEHIND_M, ctx.scenario.map.width),
    y: clamp(to.y - ahead.y * OFFICER_BEHIND_M, ctx.scenario.map.height),
  };
}

/** `payload` sent to `point` instead. A charge keeps its target: all go at the one pointed out. */
function sentTo(payload: OrderPayload, point: Point): OrderPayload {
  switch (payload.kind) {
    case 'moveAdvance':
    case 'fallBackRally':
      return { ...payload, destination: point };
    case 'hold':
      return { ...payload, position: point };
    default:
      return payload;
  }
}

/** `steps` for each of `groupIds`, with a place of its own at every stop, starting from `from`. */
export function stepsAbreast(
  ctx: MarchContext,
  groupIds: readonly number[],
  steps: readonly OrderStep[],
  from: Point | null = null,
): Map<number, OrderStep[]> {
  const result = new Map<number, OrderStep[]>(groupIds.map((id) => [id, []]));
  let last = from;
  for (const step of steps) {
    const to = payloadPoint(step.payload);
    const places = to && placesAbreast(ctx, groupIds, to, last);
    for (const [id, own] of result) {
      const place = places?.get(id);
      own.push(place ? { ...step, payload: sentTo(step.payload, place) } : step);
    }
    last = to ?? last;
  }
  return result;
}
