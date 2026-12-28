/**
 * Officer Mode order drafting controller (Svelte 5 runes, ADR 0021 Part B / ADR 0024 §2–§3):
 * the armed map tool, order recipients (one squad or the voice; Shift-click adds more squads),
 * route and beaten-zone options, follow settings, the stacked-plan draft with its recording
 * slot, and the right dock's open tab (Plan, Events or Inspect; a map click that picks a
 * soldier or heavy MG opens Inspect). Keys `1`–`7` arm the tools in `TOOL_KEYS` order, and Esc
 * stops recording or returns to Inspect, the resting tool: every order given returns to it, so a
 * stray click never sends the officer walking. A click on a friendly soldier selects his squad and
 * inspects him; other map clicks become
 * a commander move, a soldier inspection, a plan step (while recording) or an immediate squad /
 * voice order. Orders and plans go once to each selected squad, through `LiveBattle.issueOrders`;
 * Rust re-validates every order and plan, and `checkPlan` shows Rust's refusals for the draft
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
import { defaultSquadChoice } from '../../lib/officer-setup';
import { describeRefusals, type SquadOrder, type SquadRefusal } from '../../lib/order-dispatch';
import type { PointerModifiers } from '../../lib/battlefield';
import type { OrderInput, RoutePreference, Scenario } from '../../lib/types';
import { PICK_RADIUS_M, soldiersOf } from '../../lib/unit-selection';
import type { LiveBattle } from '../live-battle.svelte';

/** Click radius (metres) for picking a visible soldier to inspect. */
const INSPECT_PICK_RADIUS_M = 1.2;

/** The map tools keys `1`–`7` arm, in order. */
export const TOOL_KEYS: readonly ArmedOrderTool[] = [
  'commanderMove',
  'inspect',
  'moveAdvance',
  'holdAtPoint',
  'assaultCharge',
  'fallBackRally',
  'beatenZone',
];

/** The tool armed when no order is being given: a click only selects and inspects. */
const RESTING_TOOL: ArmedOrderTool = 'inspect';

/** The tabs of the Officer Mode right dock. */
export type DockTab = 'plan' | 'events' | 'inspect';

export class OfficerOrders {
  armedTool = $state<ArmedOrderTool>(RESTING_TOOL);
  /** `nearby` (voice range) or `group:<id>`. */
  selectedTarget = $state('nearby');
  moveRoute = $state<RoutePreference | 'doctrine'>('doctrine');
  beatenRadius = $state(8);
  followGroupId = $state<number | null>(null);
  followDistance = $state(12);
  planDraft = $state.raw<PlanDraft>(EMPTY_PLAN);
  planRecording = $state<PlanSlot | null>(null);
  /** Rust's refusals for the current draft (empty when every selected squad would accept it). */
  planRefusals = $state.raw<string[]>([]);
  /** A draft check is in flight; Send waits for it. */
  planChecking = $state(false);
  private planCheck = 0;
  /** Soldier shown in the live status card. */
  selectedUnitId = $state<number | null>(null);
  /** Heavy MG shown in the live gun card, in place of a soldier. */
  selectedGunId = $state<number | null>(null);
  /** Squads Shift-clicked on the map besides the recipient; orders go to each of them too. */
  extraGroups = $state.raw<number[]>([]);
  /** The right dock's open tab. */
  dockTab = $state<DockTab>('plan');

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

  /** The default recipient and follow target for a newly chosen scenario or side. */
  chooseDefaults(scenario: Scenario, factionId: number) {
    const { target, followGroupId } = defaultSquadChoice(scenario, factionId);
    this.selectTarget(target);
    this.resetPlan();
    this.followGroupId = followGroupId;
  }

  /** Back to the defaults a new or reset battle starts with. */
  resetForBattle() {
    this.extraGroups = [];
    this.selectedUnitId = null;
    this.selectedGunId = null;
    this.armedTool = RESTING_TOOL;
    this.dockTab = 'plan';
    this.resetPlan();
  }

  /** Key `digit` (1–7) arms its tool; `false` for other digits. */
  armByKey(digit: number): boolean {
    const tool = TOOL_KEYS[digit - 1];
    if (!tool) return false;
    this.armedTool = tool;
    return true;
  }

  /** Esc: stop recording a plan, else go back to Inspect; `false` when there was nothing to do. */
  escape(): boolean {
    if (this.planRecording !== null) {
      this.planRecording = null;
      return true;
    }
    if (this.armedTool === RESTING_TOOL) return false;
    this.armedTool = RESTING_TOOL;
    return true;
  }

  /** Shows soldier `unitId` (or gun `gunId`) in the Inspect tab. */
  private inspectOnMap(unitId: number | null, gunId: number | null) {
    this.selectedUnitId = unitId;
    this.selectedGunId = gunId;
    if (unitId !== null || gunId !== null) this.dockTab = 'inspect';
  }

  /** Shows the soldier or gun at `(x, y)`, on the field of a battle that is over. */
  inspectAt(x: number, y: number) {
    const pick = livePick(this.battle.snapshot, x, y, PICK_RADIUS_M);
    this.inspectOnMap(
      pick?.kind === 'soldier' ? pick.id : null,
      pick?.kind === 'gun' ? pick.id : null,
    );
  }

  /** Makes `target` the only recipient. A plan drafted for it is kept if it already was one. */
  selectTarget(target: string) {
    if (target !== this.selectedTarget) this.resetPlan();
    this.selectedTarget = target;
    this.extraGroups = [];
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

  /** One order per selected squad, naming the squads when there are several. */
  private perSquad(orderFor: (groupId: number) => OrderInput): SquadOrder[] {
    const groups = this.scenario()?.groups ?? [];
    const several = this.targetGroups.length > 1;
    return this.targetGroups.map((groupId) => ({
      order: orderFor(groupId),
      ...(several
        ? { squad: groups.find((g) => g.id === groupId)?.name ?? `Squad #${groupId}` }
        : {}),
    }));
  }

  /** Sends `order`; a squad order goes to every selected squad, one order each. */
  async issue(order: OrderInput) {
    await this.battle.issueOrders(
      order.target.kind === 'group'
        ? this.perSquad((groupId) => ({ ...order, target: { kind: 'group', groupId } }))
        : [{ order }],
    );
  }

  /** The visible soldier of the commander's faction within `radius` of `(x, y)`, if any. */
  private friendlyAt(x: number, y: number, radius: number) {
    const faction = this.battle.officer?.playerFaction;
    const id = nearestLiveUnit(this.battle.snapshot, x, y, radius);
    const unit = id === null ? null : this.scenario()?.units.find((u) => u.id === id);
    return unit && unit.faction === faction ? unit : null;
  }

  /** Asks Rust whether each selected squad would accept the draft; a newer check supersedes this. */
  async checkPlan() {
    const check = ++this.planCheck;
    const draft = this.planDraft;
    const orders = this.perSquad((groupId) => planOrder(groupId, draft));
    this.planChecking = orders.length > 0;
    const reasons = await Promise.all(orders.map(({ order }) => this.battle.checkOrder(order)));
    if (check !== this.planCheck) return;
    const refusals = reasons.flatMap((reason, i): SquadRefusal[] =>
      reason === null ? [] : [{ squad: orders[i].squad, reason }],
    );
    this.planRefusals = describeRefusals(refusals, orders.length);
    this.planChecking = false;
  }

  /** Sends the draft to every selected squad; it is kept if any of them refuses. */
  async sendPlan() {
    const draft = this.planDraft;
    if (this.planGroupId === null || draft.steps.length === 0) return;
    const accepted = await this.battle.issueOrders(
      this.perSquad((groupId) => planOrder(groupId, draft)),
    );
    if (accepted) this.resetPlan();
  }

  mapClick(x: number, y: number, modifiers: PointerModifiers = { additive: false }) {
    const battle = this.battle;
    if (!battle.live) return;
    const inspecting = this.armedTool === 'commanderMove' || this.armedTool === 'inspect';
    const radius = this.armedTool === 'inspect' ? INSPECT_PICK_RADIUS_M : PICK_RADIUS_M;
    const pick = livePick(battle.snapshot, x, y, radius);
    if (pick?.kind === 'gun' && inspecting && !modifiers.additive && this.planRecording === null) {
      this.inspectOnMap(null, pick.id);
      return;
    }
    const friend = this.friendlyAt(x, y, radius);
    const selecting = modifiers.additive || inspecting;
    if (friend && friend.group !== undefined && selecting && this.planRecording === null) {
      if (modifiers.additive) this.toggleSquad(friend.group);
      else this.selectTarget(`group:${friend.group}`);
      this.inspectOnMap(friend.id, null);
      return;
    }
    if (this.armedTool === 'inspect') {
      this.inspectOnMap(pick?.kind === 'soldier' ? pick.id : null, null);
      return;
    }
    const pt = { x: Number(x.toFixed(2)), y: Number(y.toFixed(2)) };
    if (this.armedTool === 'requestFire') {
      void this.issue({
        target: { kind: 'commanderSelf' },
        payload: { kind: 'requestFire', center: pt },
      });
      this.armedTool = RESTING_TOOL;
      return;
    }
    if (this.armedTool === 'commanderMove') {
      void this.issue({
        target: { kind: 'commanderSelf' },
        payload: { kind: 'commanderMove', destination: pt },
      });
      this.armedTool = RESTING_TOOL;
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
    this.armedTool = RESTING_TOOL;
  }
}
