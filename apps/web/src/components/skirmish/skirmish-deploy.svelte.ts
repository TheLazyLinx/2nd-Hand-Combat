/**
 * Skirmish deployment controller (Svelte 5 runes): the deploying faction, the armed soldier type,
 * squad template or heavy MG with its facing and (for a rifle squad) drill formation, the
 * placement ghost under the pointer, palette drag-and-drop, and the setup map gestures: click to
 * place (Shift keeps the placement armed), click or Shift/Ctrl-click soldiers to select, drag a
 * box to select, drag a selection (or a gun) to move it. Squad actions (form, join, disband,
 * remove) act on the selection; gun work is delegated to `SkirmishGuns` (`guns`).
 *
 * Invariant: every scenario change goes through `SkirmishSetup.apply`, so Rust validates it
 * before it is kept; ghosts and the selection box are presentation only.
 */
import type {
  GunFocus,
  PlacementGhost,
  PointerModifiers,
  SelectionBox,
} from '../../lib/battlefield';
import { factionColor } from '../../lib/factions';
import { gunAt } from '../../lib/guns';
import { cellCentre, withPlacedUnit } from '../../lib/skirmish-setup';
import {
  defaultFacing,
  formationLayout,
  squadFootprint,
  withSquad,
  withSquadDisbanded,
  withSquadFormed,
  withSquadJoined,
} from '../../lib/squads';
import type { Formation, Point, Scenario, SquadTemplate } from '../../lib/types';
import {
  boxSelection,
  clickSelection,
  squadMembers,
  unitAt,
  unitsInBox,
  withUnitsMoved,
  withUnitsRemoved,
} from '../../lib/unit-selection';
import type { LiveBattle } from '../live-battle.svelte';
import { SkirmishGuns } from './skirmish-guns.svelte';
import type { SkirmishSetup } from './skirmish-setup.svelte';

/** What a map click deploys: one soldier type, a whole squad template or a heavy MG. */
export type Deployable =
  { kind: 'soldier'; id: string } | { kind: 'squad'; id: string } | { kind: 'gun'; id: string };

/** Map travel (metres) under which a press counts as a click rather than a drag. */
const DRAG_SLOP_M = 0.3;
/** One press of R turns the armed placement by this much. */
const ROTATE_STEP_RAD = Math.PI / 4;

type Drag =
  | { kind: 'move'; from: Point; to: Point; ids: number[]; toggleOff: number[] }
  | { kind: 'gun'; from: Point; to: Point; id: number }
  | { kind: 'box'; from: Point; to: Point; additive: boolean };

export class SkirmishDeploy {
  /** The faction new soldiers and squads join. */
  faction = $state(0);
  armed = $state.raw<Deployable | null>(null);
  /** Facing chosen with R; `null` faces the enemy automatically. */
  facing = $state<number | null>(null);
  /** Drill formation for the armed rifle squad (F cycles); `null` is open order. */
  formation = $state<Formation | null>(null);
  pointer = $state.raw<Point | null>(null);
  private drag = $state.raw<Drag | null>(null);
  readonly guns: SkirmishGuns;

  constructor(
    private readonly setup: SkirmishSetup,
    private readonly battle: LiveBattle,
  ) {
    this.guns = new SkirmishGuns(setup, battle);
  }

  /** The armed squad template, if a squad is armed. */
  readonly armedTemplate: SquadTemplate | null = $derived(
    this.armed ? this.template(this.armed) : null,
  );
  /** Drill formations the armed squad can deploy in (`null`: open order first). */
  readonly formations: (Formation | null)[] = $derived(
    this.armedTemplate?.formations.length
      ? [null, ...this.armedTemplate.formations.map((l) => l.formation)]
      : [],
  );

  readonly box: SelectionBox | null = $derived(
    this.drag?.kind === 'box' ? { a: this.drag.from, b: this.drag.to } : null,
  );

  /** Where the armed placement, or the dragged selection, would stand. */
  readonly ghost: PlacementGhost | null = $derived.by(() => {
    const scenario = this.setup.scenario;
    if (!scenario) return null;
    const drag = this.drag;
    if (drag?.kind === 'move') return this.moveGhost(scenario, drag);
    if (drag?.kind === 'gun')
      return this.guns.dragGhost(
        scenario,
        drag.id,
        drag.to.x - drag.from.x,
        drag.to.y - drag.from.y,
      );
    const pointer = this.pointer;
    if (!this.armed || !pointer) return null;
    if (this.armed.kind === 'gun') {
      const facing = this.facingAt(cellCentre(pointer));
      return this.guns.placementGhost(scenario, this.faction, pointer, facing);
    }
    const color = factionColor(scenario.factions, this.faction);
    const template = this.armedTemplate;
    if (!template) return { color, soldiers: [cellCentre(pointer)], gun: null, facingRad: null };
    const footprint = squadFootprint(template, pointer, this.facingAt(pointer), this.formation);
    return {
      color,
      soldiers: footprint.members.map((m) => m.position),
      gun: footprint.gun
        ? { position: footprint.gun.position, facingRad: footprint.facingRad }
        : null,
      facingRad: footprint.facingRad,
    };
  });

  /** The selected gun's crew radius and crew squad, for the map (hidden while it is dragged). */
  readonly gunFocus: GunFocus | null = $derived.by(() => {
    const scenario = this.setup.scenario;
    return scenario && this.drag?.kind !== 'gun' ? this.guns.focus(scenario) : null;
  });

  arm(next: Deployable | null) {
    const sameSquad = next?.kind === 'squad' && next.id === this.armed?.id;
    this.armed = next;
    this.facing = null;
    // A formation chosen for one squad type carries over to another that offers it.
    if (!sameSquad && next?.kind === 'squad') {
      const template = this.template(next);
      if (!template || !formationLayout(template, this.formation)) this.formation = null;
    }
  }

  /** Steps the armed rifle squad to its next drill formation (F), wrapping to open order. */
  cycleFormation() {
    const options = this.formations;
    if (options.length === 0) return;
    this.formation = options[(options.indexOf(this.formation) + 1) % options.length];
  }

  /** Turns the armed placement, or else the selected gun, a step clockwise (`reverse`: back). */
  rotate(reverse = false) {
    if (!this.armed && this.setup.selectedGun !== null) {
      void this.guns.turn(reverse ? -ROTATE_STEP_RAD : ROTATE_STEP_RAD);
      return;
    }
    if (!this.armed || !this.pointer) return;
    const current = this.facing ?? this.facingAt(this.pointer);
    this.facing = current + (reverse ? -ROTATE_STEP_RAD : ROTATE_STEP_RAD);
  }

  /** Esc: cancel the armed placement or a drag, else clear the selection. */
  cancel() {
    if (this.armed || this.drag) {
      this.arm(null);
      this.drag = null;
    } else this.setup.selectGun(null);
  }

  private template(d: Deployable): SquadTemplate | null {
    if (d.kind !== 'squad') return null;
    return this.battle.catalog?.squadTemplates.find((t) => t.id === d.id) ?? null;
  }

  private facingAt(point: Point): number {
    const scenario = this.setup.scenario;
    if (this.facing !== null || !scenario) return this.facing ?? 0;
    return defaultFacing(scenario, this.faction, point);
  }

  /** Deploys the armed (or `what`) soldier or squad at `point`; Shift keeps it armed. */
  async placeAt(point: Point, keepArmed: boolean, what = this.armed) {
    const scenario = this.setup.scenario;
    if (!scenario || !what) return;
    if (what.kind === 'gun') {
      const facing = this.facingAt(cellCentre(point));
      const kept = await this.guns.place(what.id, this.faction, point, facing);
      if (kept && !keepArmed && this.armed === what) this.arm(null);
      return;
    }
    const template = this.template(what);
    let candidate: Scenario;
    let selection: number[];
    if (template) {
      const facing = this.facingAt(point);
      const placed = withSquad(scenario, template, this.faction, point, facing, this.formation);
      candidate = placed.scenario;
      selection = placed.unitIds;
    } else {
      const placed = withPlacedUnit(scenario, this.faction, what.id, point);
      candidate = placed.scenario;
      selection = [placed.id];
    }
    const kept = await this.setup.apply(candidate, selection);
    if (kept && !keepArmed && this.armed === what) this.arm(null);
  }

  gestureStart(point: Point, { additive }: PointerModifiers) {
    const scenario = this.setup.scenario;
    if (!scenario || !this.setup.editable || this.armed) return;
    const plate = this.battle.battlefield?.squadPlateAt(point);
    if (plate != null) {
      const members = squadMembers(scenario, plate);
      const selected = members.every((id) => this.setup.selection.includes(id));
      if (!selected) this.selectSquad(plate, { additive });
      this.drag = {
        kind: 'move',
        from: point,
        to: point,
        ids: this.setup.selection,
        toggleOff: additive && selected ? members : [],
      };
      return;
    }
    const hit = unitAt(scenario.units, point);
    if (hit === null) {
      const gun = additive ? null : gunAt(scenario, point);
      if (gun !== null) {
        this.setup.selectGun(gun);
        this.drag = { kind: 'gun', from: point, to: point, id: gun };
        return;
      }
      if (!additive) this.setup.selectGun(null);
      this.drag = { kind: 'box', from: point, to: point, additive };
      return;
    }
    const current = this.setup.selection;
    const wasSelected = current.includes(hit);
    if (!wasSelected) this.setup.selection = clickSelection(current, hit, { additive });
    this.drag = {
      kind: 'move',
      from: point,
      to: point,
      ids: this.setup.selection,
      // Shift-clicking a selected soldier deselects him unless the press becomes a drag.
      toggleOff: additive && wasSelected ? [hit] : [],
    };
  }

  gestureMove(point: Point) {
    if (this.drag) this.drag = { ...this.drag, to: point };
  }

  /** An interrupted press places and moves nothing; an armed placement stays armed. */
  gestureCancel() {
    this.drag = null;
  }

  async gestureEnd(point: Point, modifiers: PointerModifiers) {
    const scenario = this.setup.scenario;
    if (!scenario) return;
    if (this.armed) {
      await this.placeAt(point, modifiers.additive);
      return;
    }
    const drag = this.drag;
    this.drag = null;
    if (!drag) return;
    const moved = Math.hypot(point.x - drag.from.x, point.y - drag.from.y) > DRAG_SLOP_M;
    if (drag.kind === 'gun') {
      if (moved) await this.guns.move(drag.id, point.x - drag.from.x, point.y - drag.from.y);
      return;
    }
    if (drag.kind === 'box') {
      const boxed = moved ? unitsInBox(scenario.units, drag.from, point) : [];
      this.setup.selection = boxSelection(this.setup.selection, boxed, drag);
      return;
    }
    if (!moved) {
      if (drag.toggleOff.length > 0) {
        this.setup.selection = this.setup.selection.filter((id) => !drag.toggleOff.includes(id));
      }
      return;
    }
    const dx = point.x - drag.from.x;
    const dy = point.y - drag.from.y;
    await this.setup.apply(withUnitsMoved(scenario, drag.ids, dx, dy), drag.ids);
  }

  private moveGhost(scenario: Scenario, drag: Extract<Drag, { kind: 'move' }>) {
    const dx = drag.to.x - drag.from.x;
    const dy = drag.to.y - drag.from.y;
    if (Math.hypot(dx, dy) <= DRAG_SLOP_M) return null;
    const moved = withUnitsMoved(scenario, drag.ids, dx, dy);
    const soldiers = moved.units.filter((u) => drag.ids.includes(u.id)).map((u) => u.position);
    const first = scenario.units.find((u) => u.id === drag.ids[0]);
    const color = first ? factionColor(scenario.factions, first.faction) : 0xffffff;
    return { color, soldiers, gun: null, facingRad: null };
  }

  /** A roster click: select soldier `id`, or add/remove him with Shift/Ctrl. */
  rosterClick(id: number, modifiers: PointerModifiers) {
    this.setup.selection = clickSelection(this.setup.selection, id, modifiers);
  }

  /** Selects every soldier of squad `groupId` (added to the selection with Shift/Ctrl). */
  selectSquad(groupId: number, { additive }: PointerModifiers) {
    const scenario = this.setup.scenario;
    if (!scenario) return;
    this.setup.selection = boxSelection(this.setup.selection, squadMembers(scenario, groupId), {
      additive,
    });
  }

  async formSquad() {
    const scenario = this.setup.scenario;
    const ids = this.setup.selection;
    if (!scenario || ids.length === 0) return;
    const formed = withSquadFormed(scenario, ids);
    if (!formed) {
      this.battle.error = 'A squad can only be formed from soldiers of one faction.';
      return;
    }
    await this.setup.apply(formed.scenario, ids);
  }

  async joinSquad(groupId: number) {
    const scenario = this.setup.scenario;
    const ids = this.setup.selection;
    if (!scenario || ids.length === 0) return;
    const joined = withSquadJoined(scenario, ids, groupId);
    if (!joined) {
      this.battle.error = 'Soldiers can only join a squad of their own faction.';
      return;
    }
    await this.setup.apply(joined, ids);
  }

  async disband(groupId: number) {
    const scenario = this.setup.scenario;
    if (scenario)
      await this.setup.apply(withSquadDisbanded(scenario, groupId), this.setup.selection);
  }

  async removeSelected() {
    const scenario = this.setup.scenario;
    const ids = this.setup.selection;
    if (!scenario) return;
    if (ids.length > 0) await this.setup.apply(withUnitsRemoved(scenario, ids), []);
    else await this.guns.remove();
  }
}
