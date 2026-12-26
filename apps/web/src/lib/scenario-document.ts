/**
 * Portable scenario JSON parsing. Checks only
 * the portable envelope and field shapes; Rust validates values, enums, and gameplay ranges.
 *
 * Invariants:
 * - Only the current schema, v10 (ADR 0033), opens. Before beta, saves from older versions are not carried
 *   forward (owner, 10 December 2026), so there is no migration: any other
 *   version raises `UnsupportedScenarioVersionError`, which says which version it found.
 * - Parsing makes a detached plain-data document; doctrine overrides are normalized to their
 *   partial shape. A missing time limit is no limit, as Rust reads it.
 */

import { normalizeOverrides } from './doctrine-overrides';
import type { FactionDefinition, GroupDefinition, ScenarioDocument } from './types';

export const SCENARIO_SCHEMA_VERSION: ScenarioDocument['schemaVersion'] = 10;
export const MAX_DOCUMENT_BYTES = 8 * 1024 * 1024;

/** A well-formed scenario document from another version of the game. */
export class UnsupportedScenarioVersionError extends Error {
  constructor(readonly schemaVersion: unknown) {
    super(
      `This scenario version (format ${String(schemaVersion)}) is not supported: it was made by ${
        typeof schemaVersion === 'number' && schemaVersion > SCENARIO_SCHEMA_VERSION
          ? 'a newer version of the game'
          : 'an older version of the game'
      }. This version opens format ${SCENARIO_SCHEMA_VERSION} only.`,
    );
    this.name = 'UnsupportedScenarioVersionError';
  }
}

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

function parseFactions(raw: unknown): FactionDefinition[] {
  return list(raw, 'Factions').map((value) => {
    const f = record(value, 'Faction');
    if (typeof f.id !== 'number' || !Number.isInteger(f.id) || f.id < 0)
      throw new Error('Faction ID must be a non-negative integer.');
    // Shape only: Rust validates the name length, colour range, and patrol direction.
    if (typeof f.name !== 'string') throw new Error('Faction name must be text.');
    if (typeof f.color !== 'number') throw new Error('Faction color must be a number.');
    if (typeof f.patrolDirection !== 'string')
      throw new Error('Faction patrol direction must be a name.');
    return {
      id: f.id,
      name: f.name,
      color: f.color,
      patrolDirection: f.patrolDirection as FactionDefinition['patrolDirection'],
      doctrine: normalizeOverrides(f.doctrine, 'Faction doctrine'),
    };
  });
}

/** Shape checks for the optional soldier fields; Rust validates their values. */
function checkUnitFields(unit: Record<string, unknown>): void {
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

/** Shape-checks heavy MG placements. */
function checkEmplaced(raw: unknown): unknown[] {
  return list(raw, 'Emplaced weapons').map((value) => {
    const mount = record(value, 'Emplaced weapon');
    if (mount.rangedIn !== undefined && typeof mount.rangedIn !== 'boolean')
      throw new Error('Emplaced weapon "ranged in" must be true or false.');
    return mount;
  });
}

function parseGroups(raw: unknown): GroupDefinition[] {
  if (raw === undefined) return [];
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

/** Checks the portable envelope and field shapes of a v10 document; Rust owns gameplay validation. */
export function parseScenarioDocument(json: string): ScenarioDocument {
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
  if (doc.schemaVersion !== SCENARIO_SCHEMA_VERSION)
    throw new UnsupportedScenarioVersionError(doc.schemaVersion);
  text(doc.name, 'Scenario name', 100, true);
  const description = doc.description === undefined ? '' : doc.description;
  text(description, 'Description', 2000);
  const scenario = record(doc.scenario, 'Scenario');
  const map = record(scenario.map, 'Map');
  if (map.battlefield != null) {
    const field = record(map.battlefield, 'Battlefield');
    for (const entry of list(field.rooms, 'Rooms')) {
      const room = record(entry, 'Room');
      if (
        !Number.isInteger(room.x) ||
        !Number.isInteger(room.y) ||
        !['stone', 'timber', 'earth', 'brick'].includes(String(room.material))
      )
        throw new Error('Invalid room coordinates or material.');
    }
    for (const entry of list(field.batteries, 'Batteries')) {
      const b = record(entry, 'Battery');
      const target = record(b.target, 'Battery target');
      if (
        ![b.faction, b.rounds, b.startSeconds, b.intervalSeconds].every(Number.isInteger) ||
        typeof target.x !== 'number' ||
        typeof target.y !== 'number' ||
        typeof b.gun !== 'string' ||
        !['he', 'shrapnel'].includes(String(b.shell)) ||
        typeof b.holdForOrders !== 'boolean' ||
        typeof b.liftForFriendlies !== 'boolean'
      )
        throw new Error('Invalid battery settings.');
    }
  }
  const factions = parseFactions(scenario.factions);
  const groups = parseGroups(scenario.groups);
  const loadouts = scenario.loadouts === undefined ? [] : list(scenario.loadouts, 'Loadouts');
  const objectiveZones =
    scenario.objectiveZones === undefined ? [] : list(scenario.objectiveZones, 'Objective zones');
  const emplacedWeapons =
    scenario.emplacedWeapons === undefined ? undefined : checkEmplaced(scenario.emplacedWeapons);
  if (scenario.officerMode !== undefined) {
    record(scenario.officerMode, 'Officer Mode');
  }
  const units = list(scenario.units, 'Units').map((value) => {
    const unit = record(value, 'Soldier');
    checkUnitFields(unit);
    return { ...unit, doctrine: normalizeOverrides(unit.doctrine, 'Doctrine') };
  });
  // Parsing makes a detached plain-data document. Unknown metadata has no executable behavior.
  return {
    format: '2nd-hand-combat-scenario',
    schemaVersion: SCENARIO_SCHEMA_VERSION,
    name: doc.name,
    description,
    scenario: {
      ...scenario,
      timeLimit: scenario.timeLimit ?? null,
      factions,
      groups,
      loadouts,
      objectiveZones,
      ...(emplacedWeapons !== undefined ? { emplacedWeapons } : {}),
      units,
    } as unknown as ScenarioDocument['scenario'],
  };
}
