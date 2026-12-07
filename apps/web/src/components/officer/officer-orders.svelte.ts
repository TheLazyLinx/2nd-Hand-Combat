/**
 * Officer Mode order drafting controller (Svelte 5 runes, ADR 0021 Part B / ADR 0024 §2–§3):
 * the armed map tool, order recipient, route and beaten-zone options, follow settings, and the
 * stacked-plan draft with its recording slot. Map clicks become a commander move, a soldier
 * inspection, a plan step (while recording) or an immediate squad / voice order. Dispatch goes
 * through `LiveBattle.issueOrder`; Rust re-validates every order and plan, and `checkPlan` shows
 * Rust's refusal for the draft before it is sent.
 */
import { nearestLiveUnit } from '../../lib/live-frame';
import {
  appendStep,
  EMPTY_PLAN,
  payloadForTool,
  planCaps,
  planOrder,
  slotHasRoom,
  type ArmedOrderTool,
  type PlanDraft,
  type PlanSlot,
} from '../../lib/order-plan';
import type { RoutePreference } from '../../lib/types';
import type { LiveBattle } from '../live-battle.svelte';

/** Click radius (metres) for picking a visible soldier to inspect. */
const INSPECT_PICK_RADIUS_M = 1.2;

export class OfficerOrders {
  armedTool = $state<ArmedOrderTool>('commanderMove');
  /** `nearby` (voice range) or `group:<id>`. */
  selectedTarget = $state('nearby');
  moveRoute = $state<RoutePreference | 'doctrine'>('doctrine');
  beatenRadius = $state(8);
  followGroupId = $state<number | null>(null);
  followDistance = $state(12);
  planDraft = $state.raw<PlanDraft>(EMPTY_PLAN);
  planRecording = $state<PlanSlot | null>(null);
  /** Rust's refusal for the current draft (`null` when it would be accepted). */
  planRefusal = $state<string | null>(null);
  /** A draft check is in flight; Send waits for it. */
  planChecking = $state(false);
  private planCheck = 0;
  /** Soldier shown in the live status card. */
  selectedUnitId = $state<number | null>(null);

  readonly planGroupId = $derived(
    this.selectedTarget.startsWith('group:')
      ? Number(this.selectedTarget.slice('group:'.length))
      : null,
  );

  constructor(private readonly battle: LiveBattle) {}

  /** Clears the plan draft and stops recording. */
  resetPlan() {
    this.planDraft = EMPTY_PLAN;
    this.planRecording = null;
  }

  /** Back to the defaults a new or reset battle starts with. */
  resetForBattle() {
    this.selectedUnitId = null;
    this.armedTool = 'commanderMove';
    this.resetPlan();
  }

  selectTarget(target: string) {
    this.selectedTarget = target;
    this.resetPlan();
  }

  /** Asks Rust whether the current draft would be accepted; a newer check supersedes this one. */
  async checkPlan() {
    const check = ++this.planCheck;
    const groupId = this.planGroupId;
    if (groupId === null) {
      this.planRefusal = null;
      this.planChecking = false;
      return;
    }
    this.planChecking = true;
    const refusal = await this.battle.checkOrder(planOrder(groupId, this.planDraft));
    if (check !== this.planCheck) return;
    this.planRefusal = refusal;
    this.planChecking = false;
  }

  async sendPlan() {
    if (this.planGroupId === null || this.planDraft.steps.length === 0) return;
    await this.battle.issueOrder(planOrder(this.planGroupId, this.planDraft));
    if (!this.battle.orderError) this.resetPlan();
  }

  mapClick(x: number, y: number) {
    const battle = this.battle;
    if (!battle.live) return;
    if (this.armedTool === 'inspect') {
      this.selectedUnitId = nearestLiveUnit(battle.snapshot, x, y, INSPECT_PICK_RADIUS_M);
      return;
    }
    const pt = { x: Number(x.toFixed(2)), y: Number(y.toFixed(2)) };
    if (this.armedTool === 'commanderMove') {
      void battle.issueOrder({
        target: { kind: 'commanderSelf' },
        payload: { kind: 'commanderMove', destination: pt },
      });
      return;
    }
    const payload = payloadForTool(this.armedTool, pt, {
      moveRoute: this.moveRoute,
      beatenRadius: this.beatenRadius,
    });
    if (!payload) return;
    if (this.planRecording !== null && this.planGroupId !== null) {
      // Recording a plan: each click adds a step; the tool stays armed for the next waypoint.
      const caps = planCaps(battle.officer);
      if (slotHasRoom(this.planDraft, this.planRecording, caps)) {
        this.planDraft = appendStep(this.planDraft, this.planRecording, payload, caps);
      } else {
        battle.orderError = 'That plan has no room for another step.';
      }
      return;
    }
    const target =
      this.planGroupId !== null
        ? ({ kind: 'group', groupId: this.planGroupId } as const)
        : ({
            kind: 'nearbyVoice',
            radiusM: Math.max(5, Math.round(battle.officer?.effectiveVoiceRange ?? 30)),
          } as const);
    void battle.issueOrder({ target, payload });
    this.armedTool = 'commanderMove';
  }
}
