/**
 * Pure Skirmish setup helpers: the empty scenario for a built-in map, soldier placement on a
 * cell centre, per-soldier patches and doctrine edits, clearing the deployment, the scenario a
 * Skirmish battle runs, time-limit parsing, and the battle clock label.
 * Each returns a new scenario; Rust validates placements and starting setups before they are
 * kept or started.
 */
import { copy } from './editor';
import type {
  ArenaMap,
  Catalog,
  Doctrine,
  DoctrineOverrides,
  Point,
  Scenario,
  UnitPlacement,
} from './types';

/** A built-in map with default factions and seed, no soldiers, and the default time limit. */
export function emptySkirmishScenario(catalog: Catalog, map: ArenaMap): Scenario {
  return {
    map: copy(map),
    seed: catalog.defaultSeed,
    factions: copy(catalog.defaultFactions),
    groups: [],
    units: [],
    loadouts: [],
    objectiveZones: [],
    emplacedWeapons: [],
    timeLimit: catalog.defaultTimeLimit,
  };
}

/** Centre of the map cell holding `p`, where a single soldier or gun is set down. */
export function cellCentre(p: Point): Point {
  return { x: Math.floor(p.x) + 0.5, y: Math.floor(p.y) + 0.5 };
}

/** `scenario` plus a new soldier at the centre of the cell holding `point`, and its id. */
export function withPlacedUnit(
  scenario: Scenario,
  faction: number,
  definitionId: string,
  point: Point,
): { scenario: Scenario; id: number } {
  const candidate = copy(scenario);
  const ids = new Set(candidate.units.map((unit) => unit.id));
  let id = 1;
  while (ids.has(id)) id++;
  candidate.units.push({
    id,
    faction,
    definitionId,
    position: cellCentre(point),
    doctrine: {},
  });
  return { scenario: candidate, id };
}

export function withUnitPatch(
  scenario: Scenario,
  id: number,
  patch: Partial<UnitPlacement>,
): Scenario {
  return {
    ...scenario,
    units: scenario.units.map((unit) => (unit.id === id ? { ...unit, ...patch } : unit)),
  };
}

/** `unit`'s doctrine overrides after setting one field, resetting one, or merging a preset. */
export function unitDoctrineAfter(
  unit: UnitPlacement,
  change:
    | { set: keyof Doctrine; value: Doctrine[keyof Doctrine] }
    | { reset: keyof Doctrine }
    | { preset: DoctrineOverrides },
): DoctrineOverrides {
  if ('set' in change) return { ...unit.doctrine, [change.set]: change.value };
  if ('preset' in change) return { ...unit.doctrine, ...copy(change.preset) };
  const next = { ...unit.doctrine };
  delete next[change.reset];
  return next;
}

/**
 * The scenario a Skirmish battle runs for `setup`: a Vanilla run without its Officer Mode block.
 * Skirmish has no order screen and offers every viewer, while an Officer Mode battle locks the
 * viewer to the commander, so a scenario authored with Officer Mode defaults could not start here.
 * The setup itself keeps the block, for Reset and for opening it in Map Maker.
 */
export function skirmishRun(setup: Scenario): Scenario {
  const run = { ...setup };
  delete run.officerMode;
  return run;
}

/** Seconds for a minutes input, or `null` outside 1 second … 60 minutes. */
export function timeLimitSeconds(raw: string): number | null {
  const minutes = Number(raw);
  const seconds = Math.round(minutes * 60);
  if (raw.trim() === '' || !Number.isFinite(minutes) || seconds < 1 || seconds > 3600) return null;
  return seconds;
}

/** `mm:ss` for a non-negative number of seconds. */
export function formatClock(seconds: number): string {
  const whole = Math.max(0, Math.round(seconds));
  const mins = Math.floor(whole / 60);
  const secs = whole % 60;
  return `${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
}

/**
 * `scenario` with no soldiers, squads or guns: the deployment cleared. The map, factions,
 * objectives, named loadouts and time limit stay; an Officer Mode block, which names a
 * commander, goes with the soldiers.
 */
export function withForcesCleared(scenario: Scenario): Scenario {
  const next: Scenario = { ...scenario, units: [], groups: [], emplacedWeapons: [] };
  delete next.officerMode;
  return next;
}
