/**
 * Officer Mode order drafting controller (Svelte 5 runes, ADR 0021 Part B / ADR 0024 §2–§3):
 * the armed map tool, order recipients (one squad or the voice; Shift-click adds more squads),
 * route and beaten-zone options, follow settings, and the stacked-plan draft with its recording
 * slot. A click on a friendly soldier selects his squad and inspects him; other map clicks become
 * a commander move, a soldier inspection, a plan step (while recording) or an immediate squad /
 * voice order, sent once to each selected squad. Dispatch goes through `LiveBattle.issueOrder`;
 * Rust re-validates every order and plan, and `checkPlan` shows Rust's refusal for the draft
 * before it is sent.
 */
import { livePick, nearestLiveUnit } from '../../lib/live-frame';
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
import type { PointerModifiers } from '../../lib/battlefield';
import type { OrderInput, RoutePreference, Scenario } from '../../lib/types';
import { PICK_RADIUS_M, soldiersOf } from '../../lib/unit-selection';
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
  /** Heavy MG shown in the live gun card, in place of a soldier. */
  selectedGunId = $state<number | null>(null);
  /** Squads Shift-clicked on the map besides the recipient; orders go to each of them too. */
  extraGroups = $state.raw<number[]>([]);

  readonly planGroupId = $derived(
    this.selectedTarget.startsWith('group:')
      ? Number(this.selectedTarget.slice('group:'.length))
      : null,
  );
  /** Every squad an order goes to: the recipient, then the extra squads. */
  readonly targetGroups: number[] = $derived(
    this.planGroupId === null
      ? []
      : [this.planGroupId, ...this.extraGroups.filter((g) => g !== this.planGroupId)],
  );
  /** Soldiers to ring on the map: the ordered squads and the inspected soldier. */
  readonly highlighted: ReadonlySet<number> = $derived.by(() =>
    soldiersOf(this.scenario(), this.targetGroups, this.selectedUnitId),
  );

  constructor(
    private readonly battle: LiveBattle,
    private readonly scenario: () => Scenario | null,
  ) {}

  /** Clears the plan draft and stops recording. */
  resetPlan() {
    this.planDraft = EMPTY_PLAN;
    this.planRecording = null;
  }

  /** Back to the defaults a new or reset battle starts with. */
  resetForBattle() {
    this.selectedUnitId = null;
    this.selectedGunId = null;
    this.armedTool = 'commanderMove';
    this.resetPlan();
  }

  selectTarget(target: string) {
    this.selectedTarget = target;
    this.extraGroups = [];
    this.resetPlan();
  }

  /** Shift-click on a squad: add it to (or remove it from) the ordered squads. */
  toggleSquad(groupId: number) {
    if (this.planGroupId === null) {
      this.selectTarget(`group:${groupId}`);
    } else if (groupId === this.planGroupId) {
      const [next, ...rest] = this.extraGroups;
      if (next === undefined) return;
      this.selectTarget(`group:${next}`);
      this.extraGroups = rest;
    } else {
      this.extraGroups = this.extraGroups.includes(groupId)
        ? this.extraGroups.filter((g) => g !== groupId)
        : [...this.extraGroups, groupId];
    }
  }

  /** Sends `order`; a squad order goes to every selected squad, one order each. */
  async issue(order: OrderInput) {
    if (order.target.kind !== 'group' || this.extraGroups.length === 0) {
      await this.battle.issueOrder(order);
      return;
    }
    for (const groupId of this.targetGroups) {
      await this.battle.issueOrder({ ...order, target: { kind: 'group', groupId } });
    }
  }

  /** The visible soldier of the commander's faction under `(x, y)`, if any. */
  private friendlyAt(x: number, y: number) {
    const faction = this.battle.officer?.playerFaction;
    const id = nearestLiveUnit(this.battle.snapshot, x, y, PICK_RADIUS_M);
    const unit = id === null ? null : this.scenario()?.units.find((u) => u.id === id);
    return unit && unit.faction === faction ? unit : null;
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

  mapClick(x: number, y: number, modifiers: PointerModifiers = { additive: false }) {
    const battle = this.battle;
    if (!battle.live) return;
    const inspecting = this.armedTool === 'commanderMove' || this.armedTool === 'inspect';
    const radius = this.armedTool === 'inspect' ? INSPECT_PICK_RADIUS_M : PICK_RADIUS_M;
    const pick = livePick(battle.snapshot, x, y, radius);
    if (pick?.kind === 'gun' && inspecting && !modifiers.additive && this.planRecording === null) {
      this.selectedGunId = pick.id;
      this.selectedUnitId = null;
      return;
    }
    const friend = this.friendlyAt(x, y);
    const selecting = modifiers.additive || inspecting;
    if (friend && friend.group !== undefined && selecting && this.planRecording === null) {
      if (modifiers.additive) this.toggleSquad(friend.group);
      else this.selectTarget(`group:${friend.group}`);
      this.selectedUnitId = friend.id;
      this.selectedGunId = null;
      return;
    }
    if (this.armedTool === 'inspect') {
      this.selectedUnitId = pick?.kind === 'soldier' ? pick.id : null;
      this.selectedGunId = null;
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
            radiusM: Math.max(5, battle.officer?.effectiveVoiceRange ?? 30),
          } as const);
    void this.issue({ target, payload });
    this.armedTool = 'commanderMove';
  }
}
