/**
 * Officer Mode order drafting controller (Svelte 5 runes, ADR 0021 Part B / ADR 0024 §2–§3):
 * the armed map tool, what a click on the map means, route and beaten-zone options, follow settings,
 * the stacked-plan draft with its recording slot, and the right dock's open tab (Plan, Events or
 * Inspect; a map click that picks a soldier or heavy MG opens Inspect). Who gets an order is in
 * `order-recipients.svelte.ts`, and sending it in `order-sender.svelte.ts`.
 *
 * Keys `1`–`7` arm the tools in `TOOL_KEYS` order, and Esc stops recording or returns to Inspect,
 * the resting tool: every order given returns to it, so a stray click never sends the officer
 * walking. A click on a friendly soldier or his squad's plate selects the squad and inspects him;
 * one on the officer selects the officer. Other clicks become a commander move, a soldier
 * inspection, a plan step (while recording) or an immediate order; with Shift the order is lined up.
 * A right click sends whoever is selected there, or puts an armed tool away. `checkPlan` shows
 * Rust's refusals for the draft before it is sent.
 */
import { livePick, nearestLiveUnit } from '../../lib/live-frame';
import {
  appendStep,
  EMPTY_PLAN,
  payloadForTool,
  draftRouteStops,
  planCaps,
  slotHasRoom,
  type ArmedOrderTool,
  type PlanDraft,
  type PlanSlot,
} from '../../lib/order-plan';
import { defaultSquadChoice } from '../../lib/officer-setup';
import { describeRefusals, type SquadRefusal } from '../../lib/order-dispatch';
import type { PointerModifiers } from '../../lib/battlefield';
import type { OrderPayload, Point, RoutePreference, Scenario } from '../../lib/types';
import { PICK_RADIUS_M } from '../../lib/unit-selection';
import { OrderSender } from './order-sender.svelte';

/** Click radius for picking a visible soldier: the larger of these, so he can be hit at any zoom. */
const INSPECT_PICK_RADIUS_M = 1.2;
const INSPECT_PICK_RADIUS_PX = 10;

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

const rounded = (x: number, y: number): Point => ({
  x: Number(x.toFixed(2)),
  y: Number(y.toFixed(2)),
});

/** The tabs of the Officer Mode right dock. */
export type DockTab = 'plan' | 'events' | 'inspect';

export class OfficerOrders extends OrderSender {
  armedTool = $state<ArmedOrderTool>(RESTING_TOOL);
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
  /** Heavy MG shown in the live gun card, in place of a soldier. */
  selectedGunId = $state<number | null>(null);
  /** The right dock's open tab. */
  dockTab = $state<DockTab>('plan');

  /** No order is being given: the map is for picking soldiers. */
  readonly resting = $derived(this.armedTool === RESTING_TOOL && this.planRecording === null);
  /** The routes to show on the map: of the lined-up orders, or else of the drafted plan. */
  readonly routes = $derived(
    this.stack.length > 0 ? this.stackPreview : draftRouteStops(this.planDraft),
  );

  /** Clears the plan draft and stops recording. */
  resetPlan() {
    this.planDraft = EMPTY_PLAN;
    this.planRecording = null;
  }

  /** The default recipient and follow target for a newly chosen scenario or side. */
  chooseDefaults(scenario: Scenario, factionId: number) {
    const { target, followGroupId } = defaultSquadChoice(scenario, factionId);
    this.selectTarget(target);
    this.squadGroups = [];
    this.resetPlan();
    this.followGroupId = followGroupId;
  }

  /** Back to the defaults a new or reset battle starts with. */
  resetForBattle() {
    this.extraGroups = [];
    this.withOfficer = false;
    this.forgetOrders();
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

  /** Esc: drop lined-up orders, stop recording a plan or go back to Inspect; else `false`. */
  escape(): boolean {
    if (this.stack.length > 0) {
      this.stack = [];
      return true;
    }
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
  override selectTarget(target: string) {
    if (target !== this.selectedTarget) this.resetPlan();
    this.stack = [];
    super.selectTarget(target);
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
    const orders = this.draftOrders(draft);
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
    if (await this.dispatch(this.draftOrders(draft))) this.resetPlan();
  }

  /** The own soldier a click at `(x, y)` picks to select: from his squad's plate, or near him. */
  private friendToSelect(x: number, y: number, radius: number) {
    const { battlefield, officer, snapshot } = this.battle;
    const plate = this.armedTool === 'inspect' ? battlefield?.squadPlateAt({ x, y }) : null;
    const members = this.scenario()?.units.filter((u) => u.group === (plate ?? undefined)) ?? [];
    if (plate == null || members[0]?.faction !== officer?.playerFaction)
      return this.friendlyAt(x, y, radius);
    const away = (id: number) => {
      const i = snapshot?.indexOf(id);
      return snapshot && i !== undefined && snapshot.isFit(id)
        ? Math.hypot(snapshot.x(i) - x, snapshot.y(i) - y)
        : Infinity;
    };
    return [...members].sort((a, b) => away(a.id) - away(b.id))[0];
  }

  mapClick(x: number, y: number, modifiers: PointerModifiers = { additive: false }) {
    const battle = this.battle;
    if (!battle.live) return;
    const inspecting = this.armedTool === 'commanderMove' || this.armedTool === 'inspect';
    const reach = INSPECT_PICK_RADIUS_PX * (battle.battlefield?.metresPerPixel() ?? 0);
    const radius =
      this.armedTool === 'inspect' ? Math.max(INSPECT_PICK_RADIUS_M, reach) : PICK_RADIUS_M;
    const pick = livePick(battle.snapshot, x, y, radius);
    if (pick?.kind === 'gun' && inspecting && !modifiers.additive && this.planRecording === null) {
      this.inspectOnMap(null, pick.id);
      return;
    }
    const friend = this.friendToSelect(x, y, radius);
    const selecting = modifiers.additive || inspecting;
    if (friend && friend.group !== undefined && selecting && this.planRecording === null) {
      this.selectFriend(friend.id, friend.group, modifiers.additive);
      return;
    }
    if (this.armedTool === 'inspect') {
      this.inspectOnMap(pick?.kind === 'soldier' ? pick.id : null, null);
      return;
    }
    this.useTool(this.armedTool, rounded(x, y), modifiers.additive);
  }

  private selectFriend(id: number, group: number, additive: boolean) {
    const isOfficer = id === this.battle.officer?.activeCommanderId;
    if (additive) {
      if (isOfficer) this.toggleOfficer();
      else this.toggleSquad(group);
    } else this.selectTarget(isOfficer ? 'officer' : `group:${group}`);
    this.inspectOnMap(id, null);
  }

  /** A right click: puts an armed tool away, else sends whoever is selected to `(x, y)`. */
  rightClick({ x, y }: Point, { additive }: PointerModifiers) {
    if (!this.battle.live) return;
    if (this.planRecording === null && this.armedTool !== RESTING_TOOL)
      this.armedTool = RESTING_TOOL;
    else this.useTool('moveAdvance', rounded(x, y), additive);
  }

  /** Gives the order `tool` stands for at `point`, lines it up or adds it to the recorded plan. */
  private useTool(tool: ArmedOrderTool, point: Point, additive: boolean) {
    const { battle, moveRoute, beatenRadius } = this;
    const payload = payloadForTool(tool, point, { moveRoute, beatenRadius });
    if (payload && this.planRecording !== null && this.planGroupId !== null) {
      this.recordStep(payload);
      return;
    }
    const alone = this.selectedTarget === 'officer';
    if (payload && additive && !alone) {
      this.lineUp(payload);
      return;
    }
    this.armedTool = RESTING_TOOL;
    if (tool === 'requestFire' || tool === 'commanderMove') {
      void this.issue({
        target: { kind: 'commanderSelf' },
        payload:
          tool === 'requestFire'
            ? { kind: 'requestFire', center: point }
            : { kind: 'commanderMove', destination: point },
      });
    } else if (payload?.kind === 'moveAdvance') void this.sendTo(point, payload);
    else if (alone) battle.orderError = 'Pick a squad for that order.';
    else if (payload) {
      const target =
        this.planGroupId === null
          ? this.voice()
          : ({ kind: 'group', groupId: this.planGroupId } as const);
      void this.issue({ target, payload });
    }
  }

  /** Adds `payload` to the plan being recorded; the tool stays armed for the next waypoint. */
  private recordStep(payload: OrderPayload) {
    const caps = planCaps(this.battle.officer);
    if (this.planRecording !== null && slotHasRoom(this.planDraft, this.planRecording, caps)) {
      this.planDraft = appendStep(this.planDraft, this.planRecording, payload, caps);
    } else {
      this.battle.orderError = 'That plan has no room for another step.';
    }
  }
}
