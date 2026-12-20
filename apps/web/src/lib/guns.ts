/**
 * Pure heavy-MG deployment helpers for Skirmish setup: setting a gun down for the deploying
 * faction (emplaced, facing the enemy, handed to the nearest friendly squad that can crew it),
 * finding the gun under the cursor, changing its crew squad or facing, moving and removing it,
 * and the starting ammunition a gun brings.
 *
 * Crew rules are Rust's (`mounts/crew`): an assigned squad's soldiers within
 * `Catalog.gunCrewRadius` walk to the gun and crew it; a gun without a squad is taken up by any
 * friendly soldier within `Catalog.gunPickupRadius`. These helpers only choose the assignment;
 * Rust validates every placement.
 */
import { copy } from './editor';
import { freeIds, round2 } from './squads';
import type { Catalog, EmplacedWeaponPlacement, Point, Scenario } from './types';

/**
 * The scenario's heavy MGs. A scenario imported from a file may omit the list (the parser keeps
 * the document as authored), so read it through here rather than directly.
 */
export function gunsOf(scenario: Scenario): EmplacedWeaponPlacement[] {
  return scenario.emplacedWeapons ?? [];
}

/** Click radius (metres) for picking a placed gun. */
export const GUN_PICK_RADIUS_M = 1;

/** A squad able to crew a gun, with its soldier nearest the gun. */
export interface CrewCandidate {
  groupId: number;
  name: string;
  /** Distance (metres) from the gun to the squad's nearest soldier. */
  distance: number;
  nearest: Point;
}

/** Squads of `faction` with soldiers, nearest first, measured from `point`. */
export function crewCandidates(scenario: Scenario, faction: number, point: Point): CrewCandidate[] {
  const out: CrewCandidate[] = [];
  for (const group of scenario.groups) {
    if (group.faction !== faction) continue;
    let best: { distance: number; nearest: Point } | null = null;
    for (const u of scenario.units) {
      if (u.group !== group.id) continue;
      const distance = Math.hypot(u.position.x - point.x, u.position.y - point.y);
      if (!best || distance < best.distance) best = { distance, nearest: u.position };
    }
    if (best) out.push({ groupId: group.id, name: group.name, ...best });
  }
  return out.sort((a, b) => a.distance - b.distance || a.groupId - b.groupId);
}

/**
 * The squad a gun set down at `point` is handed to: the nearest squad of `faction` within the
 * crew radius, preferring one that does not already serve a gun; `null` when none is in reach.
 */
export function defaultCrew(
  scenario: Scenario,
  catalog: Catalog,
  faction: number,
  point: Point,
): CrewCandidate | null {
  const inReach = crewCandidates(scenario, faction, point).filter(
    (c) => c.distance <= catalog.gunCrewRadius,
  );
  const serving = new Set(gunsOf(scenario).map((m) => m.assignedGroup));
  return inReach.find((c) => !serving.has(c.groupId)) ?? inReach[0] ?? null;
}

/** Starting rounds for gun `definitionId`: what its MG team template carries, else one feed. */
export function startingAmmo(catalog: Catalog, definitionId: string): number {
  if (definitionId === 'canon-75' || definitionId === 'fk-77') return 24;
  const team = catalog.squadTemplates.find((t) => t.gun?.definitionId === definitionId);
  const def = catalog.emplacedWeapons.find((d) => d.id === definitionId);
  return team?.gun?.ammoRounds ?? def?.feedCapacity ?? 0;
}

/**
 * `scenario` plus gun `definitionId` emplaced for `faction` at the centre of the cell holding
 * `point`, facing `facingRad`, held by `faction` and assigned to its `defaultCrew`.
 */
export function withGunPlaced(
  scenario: Scenario,
  catalog: Catalog,
  definitionId: string,
  faction: number,
  point: Point,
  facingRad: number,
): { scenario: Scenario; gunId: number } {
  const next = copy(scenario);
  const position = { x: Math.floor(point.x) + 0.5, y: Math.floor(point.y) + 0.5 };
  const crew = defaultCrew(scenario, catalog, faction, position);
  const [gunId] = freeIds(
    gunsOf(next).map((m) => m.id),
    1,
  );
  const gun: EmplacedWeaponPlacement = {
    id: gunId,
    definitionId,
    position,
    facingRad: round2(facingRad),
    initialState: 'emplaced',
    initialFaction: faction,
    ammoRounds: startingAmmo(catalog, definitionId),
    // A gun set down at deployment has not ranged its ground yet (ADR 0026 §4a).
    rangedIn: false,
  };
  if (crew) gun.assignedGroup = crew.groupId;
  next.emplacedWeapons = [...gunsOf(next), gun];
  return { scenario: next, gunId };
}

/** The gun nearest `point` within `GUN_PICK_RADIUS_M`, or `null`. */
export function gunAt(scenario: Scenario, point: Point): number | null {
  let best: { id: number; d: number } | null = null;
  for (const m of gunsOf(scenario)) {
    const d = Math.hypot(m.position.x - point.x, m.position.y - point.y);
    if (d <= GUN_PICK_RADIUS_M && (!best || d < best.d)) best = { id: m.id, d };
  }
  return best?.id ?? null;
}

/** `scenario` with gun `id` changed by `patch`; `assignedGroup: null` leaves it without a squad. */
export function withGunPatched(
  scenario: Scenario,
  id: number,
  patch: { assignedGroup?: number | null; facingRad?: number; position?: Point },
): Scenario {
  return {
    ...scenario,
    emplacedWeapons: gunsOf(scenario).map((m) => {
      if (m.id !== id) return m;
      const next = { ...m };
      if (patch.facingRad !== undefined) next.facingRad = round2(patch.facingRad);
      if (patch.position) next.position = patch.position;
      if (patch.assignedGroup === null) delete next.assignedGroup;
      else if (patch.assignedGroup !== undefined) next.assignedGroup = patch.assignedGroup;
      return next;
    }),
  };
}

/** `scenario` without gun `id`. */
export function withGunRemoved(scenario: Scenario, id: number): Scenario {
  return { ...scenario, emplacedWeapons: gunsOf(scenario).filter((m) => m.id !== id) };
}
