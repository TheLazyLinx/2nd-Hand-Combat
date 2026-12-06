/**
 * Officer Mode v2 plan drafting (ADR 0024 §2–§3): pure helpers that turn map clicks and panel
 * choices into an `OrderPlan` (stacked steps plus Plan B/C contingency branches) for one squad.
 *
 * Invariants:
 * - Presentation only. The Rust order system re-validates every plan (`validate_order_plan`);
 *   `planIssues` mirrors those rules so the Send button can explain a refusal before sending.
 * - Capacity comes from the commander's experience (`OfficerSnapshot.maxQueueSteps` /
 *   `maxContingencies`), capped at the engine maxima below. Drafts are immutable values.
 */
import type {
  ContingencyBranch,
  ContingencyTrigger,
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
  | 'commanderMove'
  | 'inspect'
  | 'moveAdvance'
  | 'holdAtPoint'
  | 'assaultCharge'
  | 'fallBackRally'
  | 'beatenZone';

/** Engine maxima (`ENGINE_MAX_PLAN_STEPS`, `ENGINE_MAX_CONTINGENCIES` and the branch rule). */
export const ENGINE_MAX_STEPS = 4;
export const ENGINE_MAX_BRANCHES = 2;
export const BRANCH_MAX_STEPS = 2;
export const LABEL_MAX = 48;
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
];

export const TRIGGER_KINDS: readonly { kind: ContingencyTrigger['kind']; label: string }[] = [
  { kind: 'pinnedForSeconds', label: 'Pinned for (s)' },
  { kind: 'casualtiesExceedPercent', label: 'Casualties over (%)' },
  { kind: 'ammoBelowPercent', label: 'Ammo below (%)' },
  { kind: 'officerContactLostSeconds', label: 'No officer contact (s)' },
  { kind: 'objectiveCaptured', label: 'Objective taken' },
  { kind: 'heavyMgJammedOrLost', label: 'Heavy MG jammed or lost' },
];

/** A completion of `kind` with a sensible value; objective kinds use the first objective. */
export function completionOfKind(
  kind: StepCompletion['kind'],
  scenario: Scenario,
  value?: number,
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
  }
}

/** A trigger of `kind` with a sensible value; objective kinds use the first objective. */
export function triggerOfKind(
  kind: ContingencyTrigger['kind'],
  scenario: Scenario,
  value?: number,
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
  }
}

/** The numeric value a completion or trigger carries, for its editor field. */
export function conditionValue(c: StepCompletion | ContingencyTrigger): number | null {
  if ('radiusM' in c) return c.radiusM;
  if ('seconds' in c) return c.seconds;
  if ('percent' in c) return c.percent;
  if ('objectiveId' in c) return c.objectiveId;
  return null;
}

/** Why the draft cannot be sent yet (mirrors the Rust plan validation); empty when ready. */
export function planIssues(draft: PlanDraft, caps: PlanCaps, scenario: Scenario): string[] {
  const issues: string[] = [];
  if (draft.steps.length === 0) issues.push('Add at least one step.');
  if (draft.steps.length > caps.steps) {
    issues.push(`This commander can queue at most ${caps.steps} step(s).`);
  }
  if (draft.contingencies.length > caps.branches) {
    issues.push(`This commander can prepare at most ${caps.branches} contingency plan(s).`);
  }
  const objectiveIds = new Set(scenario.objectiveZones.map((z) => z.id));
  const conditions: (StepCompletion | ContingencyTrigger)[] = draft.steps.map((s) => s.advanceWhen);
  for (const b of draft.contingencies) {
    const label = b.label.trim();
    if (!label || label.length > LABEL_MAX) {
      issues.push(`Contingency labels need 1–${LABEL_MAX} characters.`);
    }
    if (b.steps.length < 1 || b.steps.length > BRANCH_MAX_STEPS) {
      issues.push(`${label || 'A contingency'} needs 1–${BRANCH_MAX_STEPS} steps.`);
    }
    conditions.push(b.trigger, ...b.steps.map((s) => s.advanceWhen));
  }
  for (const c of conditions) {
    if ('objectiveId' in c && !objectiveIds.has(c.objectiveId)) {
      issues.push('A condition names an objective this map does not have.');
    }
    const v = conditionValue(c);
    if (v !== null && !Number.isFinite(v)) issues.push('Condition values must be numbers.');
  }
  return [...new Set(issues)];
}

/** The order that sends `draft` to group `groupId`; the first step doubles as the payload. */
export function planOrder(groupId: number, draft: PlanDraft): OrderInput {
  return {
    target: { kind: 'group', groupId },
    payload: draft.steps[0].payload,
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
      return `Beaten Zone (${payload.radius} m)`;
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
