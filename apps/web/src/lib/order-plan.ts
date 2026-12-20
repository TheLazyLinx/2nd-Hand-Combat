/**
 * Officer Mode v2 plan drafting (ADR 0024 §2–§3): pure helpers that turn map clicks and panel
 * choices into an `OrderPlan` (stacked steps plus Plan B/C contingency branches) for one squad.
 *
 * Invariants:
 * - Presentation only. Rust owns plan validation (`validate_order_plan`): Officer Mode shows the
 *   Worker's `checkOrder` dry run, and Map Maker shows the analysis issues. Nothing here repeats it.
 * - Capacity comes from the commander's experience (`OfficerSnapshot.maxQueueSteps` /
 *   `maxContingencies`), capped at the engine maxima below. Drafts are immutable values.
 */
import { ORDER_PLAN_LIMITS } from '../generated/sim-types';
import { formatDecimal } from './format';
import type {
  ContingencyBranch,
  ContingencyTrigger,
  GroupDefinition,
  OfficerSnapshot,
  OrderInput,
  OrderPayload,
  OrderStep,
  Point,
  RoutePreference,
  Scenario,
  StepCompletion,
} from './types';

/** The map-click tool currently armed in the Officer command panel. */
export type ArmedOrderTool =
  | 'requestFire'
  | 'commanderMove'
  | 'inspect'
  | 'moveAdvance'
  | 'holdAtPoint'
  | 'assaultCharge'
  | 'fallBackRally'
  | 'beatenZone';

/** Engine maxima, generated from `crates/sim-core/src/orders/experience.rs` (`ORDER_PLAN_LIMITS`). */
export const ENGINE_MAX_STEPS = ORDER_PLAN_LIMITS.maxSteps;
export const ENGINE_MAX_BRANCHES = ORDER_PLAN_LIMITS.maxContingencies;
export const BRANCH_MAX_STEPS = ORDER_PLAN_LIMITS.maxContingencySteps;
export const LABEL_MAX = ORDER_PLAN_LIMITS.maxLabelLength;
/** Arrival radius given to movement steps unless the player changes it. */
export const DEFAULT_ARRIVAL_RADIUS_M = 6;

export interface PlanDraft {
  steps: OrderStep[];
  contingencies: ContingencyBranch[];
}

/** Where recorded steps go: the main queue or contingency branch `n`. */
export type PlanSlot = 'main' | number;

export interface PlanCaps {
  steps: number;
  branches: number;
}

export const EMPTY_PLAN: PlanDraft = { steps: [], contingencies: [] };

export function planCaps(officer: OfficerSnapshot | null): PlanCaps {
  return {
    steps: Math.min(officer?.maxQueueSteps ?? 1, ENGINE_MAX_STEPS),
    branches: Math.min(officer?.maxContingencies ?? 0, ENGINE_MAX_BRANCHES),
  };
}

/** Squad payload for a map click with `tool` armed, or `null` for non-squad tools. */
export function payloadForTool(
  tool: ArmedOrderTool,
  pt: Point,
  opts: { moveRoute: RoutePreference | 'doctrine'; beatenRadius: number },
): OrderPayload | null {
  switch (tool) {
    case 'moveAdvance':
      return {
        kind: 'moveAdvance',
        destination: pt,
        ...(opts.moveRoute !== 'doctrine' ? { route: opts.moveRoute } : {}),
      };
    case 'holdAtPoint':
      return { kind: 'hold', position: pt };
    case 'assaultCharge':
      return { kind: 'assaultCharge', targetPoint: pt };
    case 'fallBackRally':
      return { kind: 'fallBackRally', destination: pt };
    case 'beatenZone':
      return { kind: 'fireOnBeatenZone', center: pt, radius: opts.beatenRadius };
    case 'requestFire':
    case 'commanderMove':
    case 'inspect':
      return null;
  }
}

/** The map point a squad payload moves toward or holds, if any. */
export function payloadPoint(payload: OrderPayload): Point | null {
  switch (payload.kind) {
    case 'moveAdvance':
    case 'fallBackRally':
      return payload.destination;
    case 'hold':
      return payload.position ?? null;
    case 'assaultCharge':
      return payload.targetPoint;
    default:
      return null;
  }
}

/** Movement steps advance on arrival; formation changes once formed; the rest at once. */
export function defaultCompletion(payload: OrderPayload): StepCompletion {
  if (payloadPoint(payload) && payload.kind !== 'hold') {
    return { kind: 'onArrival', radiusM: DEFAULT_ARRIVAL_RADIUS_M };
  }
  if (payload.kind === 'setFormation') return { kind: 'onFormationReady' };
  return { kind: 'immediate' };
}

function slotSteps(draft: PlanDraft, slot: PlanSlot): OrderStep[] | null {
  if (slot === 'main') return draft.steps;
  return draft.contingencies[slot]?.steps ?? null;
}

function withSlotSteps(draft: PlanDraft, slot: PlanSlot, steps: OrderStep[]): PlanDraft {
  if (slot === 'main') return { ...draft, steps };
  return {
    ...draft,
    contingencies: draft.contingencies.map((b, i) => (i === slot ? { ...b, steps } : b)),
  };
}

/** Room left in `slot` for another step. */
export function slotHasRoom(draft: PlanDraft, slot: PlanSlot, caps: PlanCaps): boolean {
  const steps = slotSteps(draft, slot);
  if (!steps) return false;
  return steps.length < (slot === 'main' ? caps.steps : BRANCH_MAX_STEPS);
}

/** Appends `payload` to `slot` with its default completion; unchanged when the slot is full. */
export function appendStep(
  draft: PlanDraft,
  slot: PlanSlot,
  payload: OrderPayload,
  caps: PlanCaps,
): PlanDraft {
  const steps = slotSteps(draft, slot);
  if (!steps || !slotHasRoom(draft, slot, caps)) return draft;
  return withSlotSteps(draft, slot, [
    ...steps,
    { payload, advanceWhen: defaultCompletion(payload) },
  ]);
}

export function removeStep(draft: PlanDraft, slot: PlanSlot, index: number): PlanDraft {
  const steps = slotSteps(draft, slot);
  if (!steps) return draft;
  return withSlotSteps(
    draft,
    slot,
    steps.filter((_, i) => i !== index),
  );
}

export function setStepCompletion(
  draft: PlanDraft,
  slot: PlanSlot,
  index: number,
  advanceWhen: StepCompletion,
): PlanDraft {
  const steps = slotSteps(draft, slot);
  if (!steps) return draft;
  return withSlotSteps(
    draft,
    slot,
    steps.map((s, i) => (i === index ? { ...s, advanceWhen } : s)),
  );
}

/** Adds an empty "Plan B" / "Plan C" branch fired by a 10 s pin. */
export function addBranch(draft: PlanDraft, caps: PlanCaps): PlanDraft {
  if (draft.contingencies.length >= caps.branches) return draft;
  const label = `Plan ${String.fromCharCode(66 + draft.contingencies.length)}`;
  return {
    ...draft,
    contingencies: [
      ...draft.contingencies,
      { label, trigger: { kind: 'pinnedForSeconds', seconds: 10 }, steps: [] },
    ],
  };
}

export function removeBranch(draft: PlanDraft, index: number): PlanDraft {
  return { ...draft, contingencies: draft.contingencies.filter((_, i) => i !== index) };
}

export function updateBranch(
  draft: PlanDraft,
  index: number,
  change: Partial<Pick<ContingencyBranch, 'label' | 'trigger'>>,
): PlanDraft {
  return {
    ...draft,
    contingencies: draft.contingencies.map((b, i) => (i === index ? { ...b, ...change } : b)),
  };
}

export const COMPLETION_KINDS: readonly { kind: StepCompletion['kind']; label: string }[] = [
  { kind: 'immediate', label: 'Then at once' },
  { kind: 'onArrival', label: 'On arrival' },
  { kind: 'onFormationReady', label: 'When formed' },
  { kind: 'afterSeconds', label: 'After seconds' },
  { kind: 'onObjectiveCaptured', label: 'Objective taken' },
  { kind: 'onGroupStepCompleted', label: "After another squad's step" },
];

export const TRIGGER_KINDS: readonly { kind: ContingencyTrigger['kind']; label: string }[] = [
  { kind: 'pinnedForSeconds', label: 'Pinned for (s)' },
  { kind: 'casualtiesExceedPercent', label: 'Casualties over (%)' },
  { kind: 'ammoBelowPercent', label: 'Ammo below (%)' },
  { kind: 'officerContactLostSeconds', label: 'No officer contact (s)' },
  { kind: 'objectiveCaptured', label: 'Objective taken' },
  { kind: 'heavyMgJammedOrLost', label: 'Heavy MG jammed or lost' },
  { kind: 'groupStepCompleted', label: "Another squad's step done" },
];

/**
 * Squads a plan for `planGroupId` can wait on (ADR 0024 §2a): the other squads of its side.
 * Rust still checks that the step exists and that waits do not loop.
 */
export function waitableGroups(scenario: Scenario, planGroupId: number | null): GroupDefinition[] {
  const own = scenario.groups.find((g) => g.id === planGroupId);
  if (!own) return [];
  return scenario.groups.filter((g) => g.faction === own.faction && g.id !== own.id);
}

/**
 * A completion of `kind` with a sensible value; objective kinds use the first objective. The
 * "another squad's step" kind (ADR 0024 §2a) takes the group as `value` (by default the first
 * squad `planGroupId` can wait on) and the 0-based `stepIndex`.
 */
export function completionOfKind(
  kind: StepCompletion['kind'],
  scenario: Scenario,
  value?: number,
  stepIndex = 0,
  planGroupId: number | null = null,
): StepCompletion {
  switch (kind) {
    case 'immediate':
    case 'onFormationReady':
      return { kind };
    case 'onArrival':
      return { kind, radiusM: value ?? DEFAULT_ARRIVAL_RADIUS_M };
    case 'afterSeconds':
      return { kind, seconds: value ?? 20 };
    case 'onObjectiveCaptured':
      return { kind, objectiveId: value ?? scenario.objectiveZones[0]?.id ?? -1 };
    case 'onGroupStepCompleted':
      return { kind, groupId: value ?? firstWaitable(scenario, planGroupId), stepIndex };
  }
}

/** A trigger of `kind` with a sensible value, as `completionOfKind`. */
export function triggerOfKind(
  kind: ContingencyTrigger['kind'],
  scenario: Scenario,
  value?: number,
  stepIndex = 0,
  planGroupId: number | null = null,
): ContingencyTrigger {
  switch (kind) {
    case 'pinnedForSeconds':
      return { kind, seconds: value ?? 10 };
    case 'officerContactLostSeconds':
      return { kind, seconds: value ?? 60 };
    case 'casualtiesExceedPercent':
      return { kind, percent: value ?? 30 };
    case 'ammoBelowPercent':
      return { kind, percent: value ?? 25 };
    case 'objectiveCaptured':
      return { kind, objectiveId: value ?? scenario.objectiveZones[0]?.id ?? -1 };
    case 'heavyMgJammedOrLost':
      return { kind };
    case 'groupStepCompleted':
      return { kind, groupId: value ?? firstWaitable(scenario, planGroupId), stepIndex };
  }
}

/** The first squad to wait on, or -1 (which Rust refuses as an unknown group) when none. */
function firstWaitable(scenario: Scenario, planGroupId: number | null): number {
  return waitableGroups(scenario, planGroupId)[0]?.id ?? -1;
}

/** The numeric value a completion or trigger carries, for its editor field. */
export function conditionValue(c: StepCompletion | ContingencyTrigger): number | null {
  if ('radiusM' in c) return c.radiusM;
  if ('seconds' in c) return c.seconds;
  if ('percent' in c) return c.percent;
  if ('objectiveId' in c) return c.objectiveId;
  return null;
}

/**
 * The order that sends `draft` to group `groupId`; the first step doubles as the payload. An
 * empty draft carries a hold payload so Rust can still check it (and refuse the empty plan).
 */
export function planOrder(groupId: number, draft: PlanDraft): OrderInput {
  return {
    target: { kind: 'group', groupId },
    payload: draft.steps[0]?.payload ?? { kind: 'hold' },
    plan: { steps: draft.steps, contingencies: draft.contingencies },
  };
}

/** A group's display name. */
export function groupLabel(scenario: Scenario, groupId: number): string {
  return scenario.groups.find((g) => g.id === groupId)?.name ?? `Group #${groupId}`;
}

/** Short player-facing name of an order payload. */
export function payloadLabel(scenario: Scenario, payload: OrderPayload): string {
  switch (payload.kind) {
    case 'commanderMove':
      return 'Move Commander';
    case 'requestFire':
      return 'Request artillery';
    case 'commanderFollow':
      return `Follow ${groupLabel(scenario, payload.groupId)}`;
    case 'moveAdvance':
      return 'Move / Advance';
    case 'hold':
      return payload.position ? 'Hold Position' : 'Hold Here';
    case 'assaultCharge':
      return 'Assault / Charge';
    case 'fallBackRally':
      return 'Fall Back / Rally';
    case 'fireOnBeatenZone':
      return `Beaten Zone (${formatDecimal(payload.radius, 1)} m)`;
    case 'setFormation':
      return `Formation: ${payload.formation}`;
    case 'setFireDiscipline':
      return { atWill: 'Fire at Will', volley: 'Volley Fire', holdFire: 'Hold Fire' }[
        payload.discipline
      ];
    case 'orientEmplaced':
      return `Orient MG #${payload.mountId}`;
    case 'relocateEmplaced':
      return `Relocate MG #${payload.mountId}`;
    case 'cancelOrder':
      return 'Cancel Orders';
  }
}

/** One numbered map stop of a plan's route chain. */
export interface RouteStop {
  point: Point;
  label: string;
}

/**
 * Map stops of the movement steps in order, for route-chain drawing. Each keeps its step number
 * in the plan (`firstNumber` for `steps[0]`, counting non-movement steps too) after `prefix`.
 */
export function routeStops(steps: readonly OrderStep[], prefix = '', firstNumber = 1): RouteStop[] {
  const stops: RouteStop[] = [];
  steps.forEach((s, i) => {
    const point = payloadPoint(s.payload);
    if (point) stops.push({ point, label: `${prefix}${firstNumber + i}` });
  });
  return stops;
}

/** Map stops of a whole draft: the main queue, then each branch lettered B, C, … */
export function draftRouteStops(draft: PlanDraft): RouteStop[][] {
  return [
    routeStops(draft.steps),
    ...draft.contingencies.map((b, i) => routeStops(b.steps, String.fromCharCode(66 + i))),
  ];
}
