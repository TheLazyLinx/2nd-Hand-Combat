/**
 * What the left button does on Officer Mode's map (Svelte 5 runes). During a battle a press is a
 * click for `OfficerOrders`, and a drag draws a box that selects the squads with a man in it
 * (#274). While squads can be placed, a press selects a squad and a drag moves every selected one
 * (#279), or draws a box on open ground. Lined-up orders go out when Shift comes up, and are dropped
 * when the window loses the keyboard.
 *
 * Invariant: presentation only. Orders go through `OfficerOrders` and moves through `Placement`,
 * which asks Rust. Make it while a component is being set up: it installs itself on the map.
 */
import type { GestureHandlers, PlacementGhost, PointerModifiers } from '../../lib/battlefield';
import { squadsGhost } from '../../lib/squad-placement';
import { chosenSquads } from '../../lib/squad-selection';
import type { Point, Scenario } from '../../lib/types';
import { squadAt } from '../../lib/regroup';
import type { LiveBattle } from '../live-battle.svelte';
import type { OfficerOrders } from './officer-orders.svelte';

/** Pointer travel (CSS px) under which a press is a click. */
const CLICK_SLOP_PX = 6;
/** How near (CSS px) to a soldier a press picks his squad. */
const PICK_RADIUS_PX = 10;

/** How squads are placed before a battle. */
export interface Placement {
  /** Whose squads they are. */
  faction: number;
  /** Shifts the squads by (`dx`, `dy`) metres if there is room for all of them. */
  move: (groupIds: readonly number[], dx: number, dy: number) => Promise<unknown>;
}

interface Drag {
  /** The squad pressed on, to place it. A box is drawn from open ground. */
  squad: number | null;
  /** It was selected before the press. */
  wasSelected: boolean;
  additive: boolean;
  from: Point;
  to: Point;
}

const within = (p: Point, a: Point, b: Point) =>
  p.x >= Math.min(a.x, b.x) &&
  p.x <= Math.max(a.x, b.x) &&
  p.y >= Math.min(a.y, b.y) &&
  p.y <= Math.max(a.y, b.y);

export class OfficerGestures {
  private drag = $state.raw<Drag | null>(null);

  private readonly mode = $derived.by(() =>
    this.battle.live ? 'battle' : this.placement() ? 'placing' : null,
  );
  /** The drag, once the pointer has gone too far for a click. */
  private readonly dragged = $derived(this.drag && this.isDrag(this.drag) ? this.drag : null);
  private readonly box = $derived(
    this.dragged && this.dragged.squad === null && this.canBox
      ? { a: this.dragged.from, b: this.dragged.to }
      : null,
  );
  private readonly ghost: PlacementGhost | null = $derived.by(() => {
    const [scenario, drag] = [this.scenario(), this.dragged];
    if (!scenario || !drag || drag.squad === null) return null;
    const [dx, dy] = [drag.to.x - drag.from.x, drag.to.y - drag.from.y];
    return squadsGhost(scenario, this.orders.targetGroups, dx, dy);
  });

  constructor(
    private readonly battle: LiveBattle,
    private readonly orders: OfficerOrders,
    private readonly scenario: () => Scenario | null,
    /** `null` while nobody can be placed. */
    private readonly placement: () => Placement | null,
  ) {
    const handlers: GestureHandlers = {
      onStart: (point, modifiers) => this.start(point, modifiers),
      onMove: (point) => {
        if (this.drag) this.drag = { ...this.drag, to: point };
      },
      onEnd: (point, modifiers) => void this.end(point, modifiers),
      onCancel: () => (this.drag = null),
    };
    $effect(() => {
      this.battle.battlefield?.setGestures(this.mode ? handlers : null);
      return () => (this.drag = null);
    });
    $effect(() => this.battle.battlefield?.setSelectionBox(this.box));
    $effect(() => this.battle.battlefield?.setGhost(this.ghost));
    $effect(() => {
      const keyup = (e: KeyboardEvent) => {
        if (!e.shiftKey && !e.ctrlKey && !e.metaKey) void this.orders.sendStack();
      };
      const blur = () => this.orders.clearStack();
      window.addEventListener('keyup', keyup);
      window.addEventListener('blur', blur);
      return () => {
        window.removeEventListener('keyup', keyup);
        window.removeEventListener('blur', blur);
      };
    });
  }

  /** With an order armed, the pointer points at a place and a drag selects nobody. */
  private get canBox() {
    return this.mode === 'placing' || this.orders.resting;
  }

  private metres(px: number) {
    return px * (this.battle.battlefield?.metresPerPixel() ?? 0);
  }

  private isDrag({ from, to }: Drag) {
    return Math.hypot(to.x - from.x, to.y - from.y) > this.metres(CLICK_SLOP_PX);
  }

  /** The squad that can be placed under `point`: by its plate, or by a man near it. */
  private squadUnder(point: Point): number | null {
    const [scenario, faction] = [this.scenario(), this.placement()?.faction];
    if (!scenario || faction === undefined) return null;
    const plate = this.battle.battlefield?.squadPlateAt(point) ?? null;
    if (scenario.groups.some((g) => g.id === plate && g.faction === faction)) return plate;
    return squadAt(scenario.units, faction, point.x, point.y, this.metres(PICK_RADIUS_PX));
  }

  private start(point: Point, { additive }: PointerModifiers) {
    const { orders } = this;
    const placing = this.mode === 'placing' && !this.battle.busy;
    const squad = placing ? this.squadUnder(point) : null;
    const wasSelected = squad !== null && orders.targetGroups.includes(squad);
    if (squad !== null && !wasSelected)
      orders.choose({ squads: [squad], officer: false }, additive);
    this.drag = { squad, wasSelected, additive, from: point, to: point };
  }

  private async end(point: Point, modifiers: PointerModifiers) {
    if (!this.drag) return;
    const drag = { ...this.drag, to: point };
    this.drag = null;
    const { orders } = this;
    const additive = drag.additive || modifiers.additive;
    const moved = this.isDrag(drag) || (modifiers.travelPx ?? 0) > CLICK_SLOP_PX;
    if (drag.squad !== null) {
      const [dx, dy] = [point.x - drag.from.x, point.y - drag.from.y];
      if (moved) await this.placement()?.move(orders.targetGroups, dx, dy);
      else if (drag.wasSelected && additive) orders.toggleSquad(drag.squad);
      else if (drag.wasSelected) orders.choose({ squads: [drag.squad], officer: false });
    } else if (moved) {
      if (this.canBox) this.selectBox(drag, additive);
    } else if (this.mode === 'battle') orders.mapClick(point.x, point.y, modifiers);
  }

  private selectBox({ from, to }: Drag, additive: boolean) {
    const [scenario, { snapshot, officer }] = [this.scenario(), this.battle];
    if (!scenario) return;
    const placement = this.placement();
    if (placement) {
      const men = scenario.units.filter((u) => within(u.position, from, to)).map((u) => u.id);
      const all = chosenSquads(scenario, placement.faction, men, null, true);
      this.orders.choose(all, additive);
    } else if (snapshot && officer) {
      const seen = scenario.units.flatMap(({ id }) => {
        const i = snapshot.indexOf(id);
        const there = i !== undefined && snapshot.isFit(id);
        return there && within({ x: snapshot.x(i), y: snapshot.y(i) }, from, to) ? [id] : [];
      });
      const { playerFaction, activeCommanderId } = officer;
      this.orders.choose(
        chosenSquads(scenario, playerFaction, seen, activeCommanderId ?? null),
        additive,
      );
    }
  }
}
