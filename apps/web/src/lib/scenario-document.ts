/**
 * Portable scenario JSON parsing and v1-v7 -> v8 in-memory migration (split from
 * `scenario-library.ts`, review ARCH-1). Checks only the portable envelope and field shapes;
 * Rust validates values, enums, and gameplay ranges.
 *
 * Invariants:
 * - Migration is in memory only: callers decide whether an upgraded document is ever stored.
 * - v4/v5 -> v6 needs no doctrine field rewrite: overrides are partial, so the v6 fields
 *   (1914 squad doctrine overrides, `objectiveZones`, optional `officerMode`) inherit catalog
 *   defaults (`loose`, `atWill`, `high`, `1.0`, `fireAtSuspected: false`, `objectiveZones: []`)
 *   preserving pre-v6 behaviour cleanly.
 * - v6 -> v7 adds only optional Sprint F fields (`emplacedWeapons`, unit `proficiencies`,
 *   `startingCondition`, `nonBattleCondition`, `officerExperience`, group `standingPlan`); a
 *   document without them keeps v6 behaviour (no mounts, catalog proficiencies, full condition,
 *   `Regular` officers, no standing plan).
 * - v7 -> v8 (ADR 0026 §7) adds doctrine `fireTempo` and `tempoLatitude` and emplaced-weapon
 *   `rangedIn`. Doctrine overrides stay partial, so the two fields inherit the catalog and preset
 *   values (`aimed`, `limited`). Each pre-v8 placement gets an explicit `rangedIn`: true when it
 *   starts `emplaced`, false when `packed`.
 */

import { normalizeOverrides } from './doctrine-overrides';
import { defaultLegacyFaction } from './factions';
import type {
  Catalog,
  Doctrine,
  DoctrineOverrides,
  FactionDefinition,
  GroupDefinition,
  ScenarioDocument,
} from './types';

export type MigrationDefaults = Pick<Catalog, 'defaultDoctrine' | 'defaultFactions'>;
type SchemaVersion = 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8;

export const MAX_DOCUMENT_BYTES = 8 * 1024 * 1024;

export function record(value: unknown, label: string): Record<string, unknown> {
  if (typeof value !== 'object' || value === null || Array.isArray(value))
    throw new Error(`${label} must be an object.`);
  return value as Record<string, unknown>;
}
function list(value: unknown, label: string): unknown[] {
  if (!Array.isArray(value)) throw new Error(`${label} must be an array.`);
  return value;
}
export function text(
  value: unknown,
  label: string,
  maximum: number,
  required = false,
): asserts value is string {
  if (typeof value !== 'string' || value.length > maximum || (required && !value.trim()))
    throw new Error(
      `${label} must ${required ? 'be non-empty and ' : ''}contain at most ${maximum} characters.`,
    );
}

/**
 * Upgrade legacy v1/v2/v3 unit doctrines to overrides (preserving every field set on v3 so
 * migration never changes simulation outcomes) or normalize partial v4/v5 overrides.
 */
function migrateUnitDoctrine(
  raw: unknown,
  schemaVersion: SchemaVersion,
  defaults?: Doctrine,
): DoctrineOverrides {
  if (schemaVersion >= 4) {
    return normalizeOverrides(raw, 'Doctrine');
  }
  const doctrine = record(raw, 'Doctrine');
  function requireDefaults(): Doctrine {
    if (!defaults) throw new Error('The simulation catalog is required to open legacy scenarios.');
    return defaults;
  }
  function v1Field(key: 'grenades' | 'medical' | 'outOfAmmoBehavior'): unknown {
    if (doctrine[key] !== undefined || schemaVersion !== 1) return doctrine[key];
    return structuredClone(requireDefaults()[key]);
  }
  const grenades = record(v1Field('grenades'), 'Grenade doctrine');
  const medical = record(v1Field('medical'), 'Medical doctrine');
  const outOfAmmoBehavior = v1Field('outOfAmmoBehavior');
  if (typeof outOfAmmoBehavior !== 'string') throw new Error('Unknown empty-rifle behavior.');
  const fireWhileMoving =
    doctrine.fireWhileMoving === undefined && schemaVersion < 3
      ? requireDefaults().fireWhileMoving
      : doctrine.fireWhileMoving;
  if (typeof fireWhileMoving !== 'boolean')
    throw new Error('Fire while moving doctrine must be a boolean.');
  return {
    ...doctrine,
    grenades,
    medical,
    outOfAmmoBehavior,
    fireWhileMoving,
  } as DoctrineOverrides;
}

/** Upgrade numeric v1/v2 faction arrays and v3 faction definitions (adding doctrine overrides). */
function migrateFactions(
  raw: unknown,
  schemaVersion: SchemaVersion,
  defaultFactions?: FactionDefinition[],
): FactionDefinition[] {
  const entries = list(raw, 'Factions');
  if (schemaVersion < 3) {
    return entries.map((value, index) => {
      if (typeof value !== 'number' || !Number.isInteger(value) || value < 0)
        throw new Error('Legacy faction entries must be non-negative integers.');
      return defaultLegacyFaction(value, index, defaultFactions);
    });
  }
  return entries.map((value) => {
    const f = record(value, 'Faction');
    if (typeof f.id !== 'number' || !Number.isInteger(f.id) || f.id < 0)
      throw new Error('Faction ID must be a non-negative integer.');
    // Shape only: Rust validates the name length, colour range, and patrol direction.
    if (typeof f.name !== 'string') throw new Error('Faction name must be text.');
    if (typeof f.color !== 'number') throw new Error('Faction color must be a number.');
    if (typeof f.patrolDirection !== 'string')
      throw new Error('Faction patrol direction must be a name.');
    const doctrine = schemaVersion >= 4 ? normalizeOverrides(f.doctrine, 'Faction doctrine') : {};
    return {
      id: f.id,
      name: f.name,
      color: f.color,
      patrolDirection: f.patrolDirection as FactionDefinition['patrolDirection'],
      doctrine,
    };
  });
}

/** Shape checks for the optional v7 soldier fields; Rust validates their values. */
function checkUnitV7Fields(unit: Record<string, unknown>): void {
  if (unit.proficiencies !== undefined) {
    for (const p of list(unit.proficiencies, 'Soldier proficiencies'))
      if (typeof p !== 'string') throw new Error('Soldier proficiencies must be names.');
  }
  if (unit.startingCondition !== undefined && typeof unit.startingCondition !== 'number')
    throw new Error('Soldier starting condition must be a number.');
  if (unit.nonBattleCondition !== undefined && typeof unit.nonBattleCondition !== 'string')
    throw new Error('Unknown soldier illness.');
  if (unit.officerExperience !== undefined && typeof unit.officerExperience !== 'string')
    throw new Error('Unknown officer experience.');
}

/** Shape-checks heavy MG placements and gives pre-v8 ones `rangedIn` from their starting state. */
function migrateEmplaced(raw: unknown, schemaVersion: SchemaVersion): unknown[] {
  return list(raw, 'Emplaced weapons').map((value) => {
    const mount = record(value, 'Emplaced weapon');
    if (mount.rangedIn !== undefined && typeof mount.rangedIn !== 'boolean')
      throw new Error('Emplaced weapon "ranged in" must be true or false.');
    if (schemaVersion >= 8 || mount.rangedIn !== undefined) return mount;
    return { ...mount, rangedIn: mount.initialState === 'emplaced' };
  });
}

function migrateGroups(raw: unknown, schemaVersion: SchemaVersion): GroupDefinition[] {
  if (schemaVersion < 4 || raw === undefined) return [];
  return list(raw, 'Groups').map((value) => {
    const g = record(value, 'Group');
    if (g.standingPlan !== undefined) {
      const plan = record(g.standingPlan, 'Group standing plan');
      list(plan.steps, 'Standing plan steps');
      list(plan.contingencies ?? [], 'Standing plan contingencies');
    }
    return {
      ...g,
      doctrine: normalizeOverrides(g.doctrine, 'Group doctrine'),
    } as unknown as GroupDefinition;
  });
}

/** Checks portable envelope and upgrades v1-v7 in memory to v8; Rust owns gameplay validation. */
export function parseScenarioDocument(
  json: string,
  defaults?: MigrationDefaults,
): ScenarioDocument {
  if (new TextEncoder().encode(json).byteLength > MAX_DOCUMENT_BYTES)
    throw new Error('Scenario files must be no larger than 8 MiB.');
  let parsed: unknown;
  try {
    parsed = JSON.parse(json);
  } catch {
    throw new Error('This file is not valid scenario JSON.');
  }
  const doc = record(parsed, 'Scenario document');
  if (doc.format !== '2nd-hand-combat-scenario')
    throw new Error('This file is not a 2nd Hand Combat scenario.');
  if (
    doc.schemaVersion !== 1 &&
    doc.schemaVersion !== 2 &&
    doc.schemaVersion !== 3 &&
    doc.schemaVersion !== 4 &&
    doc.schemaVersion !== 5 &&
    doc.schemaVersion !== 6 &&
    doc.schemaVersion !== 7 &&
    doc.schemaVersion !== 8
  )
    throw new Error('This scenario version is not supported.');
  const version = doc.schemaVersion;
  text(doc.name, 'Scenario name', 100, true);
  const description = doc.description === undefined ? '' : doc.description;
  text(description, 'Description', 2000);
  const scenario = record(doc.scenario, 'Scenario');
  const factions = migrateFactions(scenario.factions, version, defaults?.defaultFactions);
  const groups = migrateGroups(scenario.groups, version);
  const loadouts = scenario.loadouts === undefined ? [] : list(scenario.loadouts, 'Loadouts');
  const objectiveZones =
    scenario.objectiveZones === undefined ? [] : list(scenario.objectiveZones, 'Objective zones');
  const emplacedWeapons =
    scenario.emplacedWeapons === undefined
      ? undefined
      : migrateEmplaced(scenario.emplacedWeapons, version);
  if (scenario.officerMode !== undefined) {
    record(scenario.officerMode, 'Officer Mode');
  }
  const units = list(scenario.units, 'Units').map((value) => {
    const unit = record(value, 'Soldier');
    checkUnitV7Fields(unit);
    return {
      ...unit,
      doctrine: migrateUnitDoctrine(unit.doctrine, version, defaults?.defaultDoctrine),
    };
  });
  // Parsing makes a detached plain-data document. Unknown metadata has no executable behavior.
  return {
    format: '2nd-hand-combat-scenario',
    schemaVersion: 8,
    name: doc.name,
    description,
    scenario: {
      ...scenario,
      factions,
      groups,
      loadouts,
      objectiveZones,
      ...(emplacedWeapons !== undefined ? { emplacedWeapons } : {}),
      units,
    } as unknown as ScenarioDocument['scenario'],
  };
}
