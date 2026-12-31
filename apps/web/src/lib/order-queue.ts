/**
 * Lining up orders with Shift: what a squad already has to do, so that a further step comes after it
 * instead of in its place. An order replaces the one before (ADR 0021 §5), so the squad is sent all
 * of it again as one plan.
 *
 * Invariant: pure, and only from what the player's officer knows: the orders he gave, and his squads'
 * orders as `OfficerSnapshot` tells him of them.
 */
import { DEFAULT_ARRIVAL_RADIUS_M, defaultCompletion, payloadPoint } from './order-plan';
import { hasArrived, type MarchContext } from './squad-march';
import type {
  ContingencyBranch,
  OfficerSnapshot,
  OrderInput,
  OrderPayload,
  OrderStep,
} from './types';

/** The last manoeuvre given to a squad, with its Plan B and C, and when. */
export interface GivenOrder {
  steps: OrderStep[];
  contingencies: ContingencyBranch[];
  tick: number;
}

/** A step for `payload` with others to come after it: wherever it goes, the squad gets there first. */
export function stackedStep(payload: OrderPayload): OrderStep {
  return {
    payload,
    advanceWhen: payloadPoint(payload)
      ? { kind: 'onArrival', radiusM: DEFAULT_ARRIVAL_RADIUS_M }
      : defaultCompletion(payload),
  };
}

const MANOEUVRES: readonly OrderPayload['kind'][] = [
  'moveAdvance',
  'hold',
  'assaultCharge',
  'fallBackRally',
];

/** The steps `order` gives a squad, or `null` when it leaves its manoeuvre as it was. */
export function manoeuvreOf(order: OrderInput): OrderStep[] | null {
  if (order.plan) return order.plan.steps;
  if (order.payload.kind === 'cancelOrder') return [];
  return MANOEUVRES.includes(order.payload.kind) ? [stackedStep(order.payload)] : null;
}

/**
 * What squad `groupId` still has to do of the orders the player gave it, first step first. The plan its
 * author gave it does not count: the player's first order takes its place, lined up or not.
 */
export function stepsInHand(
  ctx: MarchContext,
  officer: OfficerSnapshot | null,
  groupId: number,
  given: GivenOrder | undefined,
): OrderStep[] {
  if (!given) return [];
  const active = officer?.activeGroupOrders.find((a) => a.groupId === groupId);
  const onItsWay = officer?.inTransitOrders.some(
    (o) => o.target.kind === 'group' && o.target.groupId === groupId,
  );
  const known = active && !onItsWay && active.deliveredTick >= given.tick;
  const steps = known ? active.remainingSteps : given.steps;
  if (steps.length !== 1) return steps;
  // The last step stays with a squad that has carried it out. A report that it got there settles
  // it (a single order's step is "done" once given, so only one that waits on arrival); otherwise
  // it is done once its leader is known to be there, never because a straggler is (#310).
  const [last] = steps;
  const to = payloadPoint(last.payload);
  const reached = known && active.lastStepDone && last.advanceWhen.kind === 'onArrival';
  if (!to || reached || hasArrived(ctx, groupId, to, DEFAULT_ARRIVAL_RADIUS_M)) return [];
  return [stackedStep(last.payload)];
}
