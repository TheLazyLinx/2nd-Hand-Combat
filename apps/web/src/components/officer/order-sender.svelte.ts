/**
 * Sends Officer Mode's orders to whoever is selected (Svelte 5 runes): once to each squad, with a
 * place of its own beside the others (`lib/squad-march.ts`, #277), and lines orders up while Shift
 * is held (`stack`, #276) until `sendStack` gives each squad all of them in one go.
 *
 * Invariant: these are the orders the player could give squad by squad. Rust validates each of them
 * and decides when it arrives and whether it is obeyed.
 */
import { manoeuvreOf, stackedStep, stepsInHand, type GivenOrder } from '../../lib/order-queue';
import { groupSubtreeIds } from '../../lib/doctrine';
import type { SquadOrder } from '../../lib/order-dispatch';
import {
  payloadPoint,
  planCaps,
  planOrder,
  routeStops,
  type PlanDraft,
  type RouteStop,
} from '../../lib/order-plan';
import { behindSquads, stepsAbreast, type MarchContext } from '../../lib/squad-march';
import type { OrderInput, OrderPayload, OrderStep, Point } from '../../lib/types';
import { OrderRecipients } from './order-recipients.svelte';

/** Where the last of `steps` that goes anywhere leads. */
const endOf = (steps: readonly OrderStep[]): Point | null =>
  steps
    .map((s) => payloadPoint(s.payload))
    .filter((p) => p !== null)
    .at(-1) ?? null;

export class OrderSender extends OrderRecipients {
  /** Orders lined up with Shift and not yet sent, as pointed out on the map. */
  stack = $state.raw<OrderStep[]>([]);
  /** The last manoeuvre given to each squad in this battle. */
  private given: Record<number, GivenOrder> = {};

  /** The route each selected squad takes once the lined-up orders are sent. */
  readonly stackPreview: RouteStop[][] = $derived.by(() =>
    this.stack.length === 0 ? [] : this.stacked().map(({ steps }) => routeStops(steps)),
  );

  /** Undo can never put a sent or abandoned queue back in the player's hand. */
  clearStack() {
    this.stack = [];
    this.battle.edits.discard('queue');
  }

  /** Forgets what was ordered in the battle before. */
  protected forgetOrders() {
    this.clearStack();
    this.given = {};
  }

  private march(): MarchContext | null {
    const [scenario, catalog] = [this.scenario(), this.battle.catalog];
    if (!scenario || !catalog) return null;
    const { defaultDoctrine } = catalog;
    return { scenario, frame: this.battle.snapshot, defaultDoctrine };
  }

  /** `steps` for each selected squad, with a place of its own at every stop. */
  private abreast(steps: readonly OrderStep[], from: Point | null = null) {
    const ctx = this.march();
    return ctx && stepsAbreast(ctx, this.targetGroups, steps, from);
  }

  /** One order per selected squad, naming the squads when there are several. */
  protected perSquad(orderFor: (groupId: number) => OrderInput): SquadOrder[] {
    const groups = this.scenario()?.groups ?? [];
    const several = this.targetGroups.length > 1;
    return this.targetGroups.map((groupId) => ({
      order: orderFor(groupId),
      ...(several
        ? { squad: groups.find((g) => g.id === groupId)?.name ?? `Squad #${groupId}` }
        : {}),
    }));
  }

  /** Sends `orders` and remembers what they told each squad to do; `true` if all were accepted. */
  protected async dispatch(orders: SquadOrder[]): Promise<boolean> {
    const tick = this.battle.snapshot?.tick ?? 0;
    if (!(await this.battle.issueOrders(orders, this.scenario()))) return false;
    const manoeuvres = orders.flatMap(({ order }) => {
      const steps = order.target.kind === 'group' ? manoeuvreOf(order) : null;
      return order.target.kind === 'group' && steps
        ? [{ groupId: order.target.groupId, steps, contingencies: order.plan?.contingencies ?? [] }]
        : [];
    });
    // A cancel, a plan or a manoeuvre replaces what the squads under it were told before, as
    // `known_orders.rs` has it: Shift must not send them those orders again (#334). A squad's own
    // order sent with its section's is kept.
    for (const { groupId } of manoeuvres) {
      for (const below of groupSubtreeIds(this.scenario()?.groups ?? [], groupId)) {
        delete this.given[below];
      }
    }
    for (const { groupId, steps, contingencies } of manoeuvres) {
      this.given[groupId] = { steps, contingencies, tick };
    }
    return true;
  }

  /** Sends `order`; a squad order goes to every selected squad, one order each. */
  async issue(order: OrderInput) {
    if (order.target.kind === 'group') await this.dispatch(this.toSquads(order));
    else await this.dispatch([{ order }]);
  }

  private toSquads(order: OrderInput): SquadOrder[] {
    const places = this.abreast([stackedStep(order.payload)]);
    return this.perSquad((groupId) => ({
      ...order,
      target: { kind: 'group', groupId },
      payload: places?.get(groupId)?.[0].payload ?? order.payload,
    }));
  }

  /** The officer's own way to `to`, or to just behind the squads that go there with him. */
  private officerTo(to: Point): SquadOrder[] {
    const ctx = this.march();
    if (!this.choice.officer) return [];
    const destination = ctx ? behindSquads(ctx, this.targetGroups, to) : to;
    const payload = { kind: 'commanderMove', destination } as const;
    return [{ order: { target: { kind: 'commanderSelf' }, payload }, squad: 'Your officer' }];
  }

  /** Sends whoever is selected by `payload`, a march to `to`. */
  protected async sendTo(to: Point, payload: OrderPayload) {
    const squads =
      this.selectedTarget === 'nearby'
        ? [{ order: { target: this.voice(), payload } }]
        : this.toSquads({ target: { kind: 'group', groupId: this.planGroupId ?? 0 }, payload });
    // The officer first: the notice is about the squads, whose order takes time to arrive.
    await this.dispatch([...this.officerTo(to), ...squads]);
  }

  protected voice(): OrderInput['target'] {
    const radiusM = Math.max(5, this.battle.officer?.effectiveVoiceRange ?? 30);
    return { kind: 'nearbyVoice', radiusM };
  }

  /** What each selected squad has to do, with the lined-up orders and `more` after the present ones. */
  private stacked(more: readonly OrderStep[] = []): { groupId: number; steps: OrderStep[] }[] {
    const ctx = this.march();
    const next = this.abreast([...this.stack, ...more]);
    if (!ctx || !next) return [];
    return [...next].map(([groupId, steps]) => {
      const now = stepsInHand(ctx, this.battle.officer, groupId, this.given[groupId]);
      return { groupId, steps: [...now, ...steps] };
    });
  }

  /** Lines up `payload` after what the selected squads have to do, if the officer can order so much. */
  protected lineUp(payload: OrderPayload) {
    const { battle } = this;
    battle.orderError = '';
    if (this.targetGroups.length === 0) {
      battle.orderError = 'Pick a squad to line up orders for.';
      return;
    }
    const step = stackedStep(payload);
    const { steps: most } = planCaps(battle.officer);
    if (this.stacked([step]).some(({ steps }) => steps.length > most)) {
      const tier = battle.officer?.commanderExperience ?? 'regular';
      const limit = most === 1 ? 'one order' : `${most} orders`;
      battle.orderError = `A ${tier} officer can give a squad ${limit} at a time.`;
      return;
    }
    battle.edits.save(
      'queued order',
      () => this.stack,
      (steps) => {
        this.stack = steps;
        battle.orderError = '';
      },
      'queue',
    );
    this.stack = [...this.stack, step];
  }

  /** Shift is up: sends each selected squad its lined-up orders in one go. */
  async sendStack() {
    const end = endOf(this.stack);
    if (this.stack.length === 0) {
      this.battle.edits.discard('queue');
      return;
    }
    const plans = this.stacked();
    this.clearStack();
    await this.dispatch([
      ...(end ? this.officerTo(end) : []),
      ...this.perSquad((groupId) =>
        planOrder(groupId, {
          steps: plans.find((p) => p.groupId === groupId)?.steps ?? [],
          contingencies: this.given[groupId]?.contingencies ?? [],
        }),
      ),
    ]);
  }

  /** The drafted plan for each selected squad, in its own place at every stop. */
  protected draftOrders(draft: PlanDraft): SquadOrder[] {
    const main = this.abreast(draft.steps);
    const branches = draft.contingencies.map((b) => this.abreast(b.steps, endOf(draft.steps)));
    return this.perSquad((groupId) =>
      planOrder(groupId, {
        steps: main?.get(groupId) ?? draft.steps,
        contingencies: draft.contingencies.map((b, i) => ({
          ...b,
          steps: branches[i]?.get(groupId) ?? b.steps,
        })),
      }),
    );
  }
}
