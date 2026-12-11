/**
 * Skirmish heavy-MG controller: setting a gun down for the deploying faction, moving, turning,
 * re-crewing and removing the selected gun, and what the map shows of a gun's crew reach (the
 * crew radius and the squad that will crew it) while it is placed, dragged or selected. The
 * deployment gestures that drive it live in `skirmish-deploy.svelte.ts`.
 *
 * Invariant: every scenario change goes through `SkirmishSetup.apply`, so Rust validates it
 * before it is kept; ghosts and crew focus are presentation only.
 */
import type { GunFocus, PlacementGhost } from '../../lib/battlefield';
import { factionColor } from '../../lib/factions';
import {
  crewCandidates,
  defaultCrew,
  gunsOf,
  withGunPatched,
  withGunPlaced,
  withGunRemoved,
} from '../../lib/guns';
import { cellCentre } from '../../lib/skirmish-setup';
import type { EmplacedWeaponPlacement, Point, Scenario } from '../../lib/types';
import type { LiveBattle } from '../live-battle.svelte';
import type { SkirmishSetup } from './skirmish-setup.svelte';

export class SkirmishGuns {
  constructor(
    private readonly setup: SkirmishSetup,
    private readonly battle: LiveBattle,
  ) {}

  /** The selected gun, if any. */
  get selected(): EmplacedWeaponPlacement | null {
    const scenario = this.setup.scenario;
    const id = this.setup.selectedGun;
    return (scenario && gunsOf(scenario).find((m) => m.id === id)) || null;
  }

  /** The selected gun's crew radius and crew squad, for the map. */
  focus(scenario: Scenario): GunFocus | null {
    const gun = this.selected;
    return gun
      ? this.crewFocus(scenario, gun.position, gun.initialFaction ?? -1, gun.assignedGroup)
      : null;
  }

  /**
   * Crew reach of a gun at `position`: its squad `assigned` (`undefined`: none; `null`: the squad
   * a new gun would be handed to).
   */
  private crewFocus(
    scenario: Scenario,
    position: Point,
    faction: number,
    assigned: number | null | undefined,
  ): GunFocus | null {
    const catalog = this.battle.catalog;
    if (!catalog) return null;
    const crew =
      assigned === null
        ? defaultCrew(scenario, catalog, faction, position)
        : crewCandidates(scenario, faction, position).find((c) => c.groupId === assigned);
    return { position, radius: catalog.gunCrewRadius, crew: crew?.nearest ?? null };
  }

  /** The ghost of a gun about to be set down at `pointer` for `faction`, facing `facingRad`. */
  placementGhost(scenario: Scenario, faction: number, pointer: Point, facingRad: number) {
    const position = cellCentre(pointer);
    return {
      color: factionColor(scenario.factions, faction),
      soldiers: [],
      gun: { position, facingRad },
      facingRad: null,
      focus: this.crewFocus(scenario, position, faction, null),
    } satisfies PlacementGhost;
  }

  /** The ghost of gun `id` dragged by (`dx`, `dy`), set down on a cell centre. */
  dragGhost(scenario: Scenario, id: number, dx: number, dy: number): PlacementGhost | null {
    const gun = gunsOf(scenario).find((m) => m.id === id);
    if (!gun) return null;
    const position = cellCentre({ x: gun.position.x + dx, y: gun.position.y + dy });
    const faction = gun.initialFaction ?? -1;
    return {
      color: factionColor(scenario.factions, faction),
      soldiers: [],
      gun: { position, facingRad: gun.facingRad },
      facingRad: null,
      focus: this.crewFocus(scenario, position, faction, gun.assignedGroup),
    };
  }

  /** Sets gun `definitionId` down for `faction` at `point` and selects it; resolves to kept. */
  async place(definitionId: string, faction: number, point: Point, facingRad: number) {
    const scenario = this.setup.scenario;
    const catalog = this.battle.catalog;
    if (!scenario || !catalog) return false;
    const at = cellCentre(point);
    const placed = withGunPlaced(scenario, catalog, definitionId, faction, at, facingRad);
    const kept = await this.setup.apply(placed.scenario, []);
    if (kept) this.setup.selectGun(placed.gunId);
    return kept;
  }

  /** Moves gun `id` by (`dx`, `dy`) to the centre of the cell it lands in. */
  async move(id: number, dx: number, dy: number) {
    const scenario = this.setup.scenario;
    const gun = scenario && gunsOf(scenario).find((m) => m.id === id);
    if (!scenario || !gun) return;
    const position = cellCentre({ x: gun.position.x + dx, y: gun.position.y + dy });
    await this.setup.apply(withGunPatched(scenario, id, { position }), []);
  }

  /** Hands the selected gun to squad `groupId`, or (`null`) to whoever reaches it. */
  async setCrew(groupId: number | null) {
    const scenario = this.setup.scenario;
    const gun = this.selected;
    if (scenario && gun)
      await this.setup.apply(withGunPatched(scenario, gun.id, { assignedGroup: groupId }), []);
  }

  /** Turns the selected gun by `deltaRad` (clockwise positive). */
  async turn(deltaRad: number) {
    const scenario = this.setup.scenario;
    const gun = this.selected;
    if (!scenario || !gun) return;
    const turned = gun.facingRad + deltaRad;
    const facingRad = Math.atan2(Math.sin(turned), Math.cos(turned));
    await this.setup.apply(withGunPatched(scenario, gun.id, { facingRad }), []);
  }

  /** Removes the selected gun. */
  async remove() {
    const scenario = this.setup.scenario;
    const gun = this.selected;
    if (scenario && gun && (await this.setup.apply(withGunRemoved(scenario, gun.id), [])))
      this.setup.selectGun(null);
  }
}
