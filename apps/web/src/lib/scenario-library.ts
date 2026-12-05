/**
 * Portable scenario JSON parsing, v1-v5 -> v6 in-memory migration, and IndexedDB persistence.
 *
 * Invariant: opening legacy v1-v5 records from IndexedDB upgrades only the in-memory copy;
 * stored records are never rewritten automatically until an explicit Save or Rename.
 * v4/v5 -> v6 needs no doctrine field rewrite: overrides are partial, so the v6 fields
 * (1914 squad doctrine overrides, `objectiveZones`, optional `officerMode`) inherit catalog
 * defaults (`loose`, `atWill`, `high`, `1.0`, `fireAtSuspected: false`, `objectiveZones: []`)
 * preserving pre-v6 behaviour cleanly.
 */

import { defaultLegacyFaction } from './factions';
import type {
  Catalog,
  Doctrine,
  DoctrineOverrides,
  FactionDefinition,
  GroupDefinition,
  ScenarioDocument,
} from './types';

export interface SavedScenario {
  id: string;
  updatedAt: string;
  document: ScenarioDocument;
}

export type MigrationDefaults = Pick<Catalog, 'defaultDoctrine' | 'defaultFactions'>;
type SchemaVersion = 1 | 2 | 3 | 4 | 5 | 6;

export const MAX_DOCUMENT_BYTES = 8 * 1024 * 1024;
const DATABASE = '2nd-hand-combat';
const STORE = 'scenarios';

function record(value: unknown, label: string): Record<string, unknown> {
  if (typeof value !== 'object' || value === null || Array.isArray(value))
    throw new Error(`${label} must be an object.`);
  return value as Record<string, unknown>;
}
function list(value: unknown, label: string): unknown[] {
  if (!Array.isArray(value)) throw new Error(`${label} must be an array.`);
  return value;
}
function text(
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

/** Checks partial v4/v5 DoctrineOverrides container shapes; Rust validates values, enums, and numeric limits. */
function normalizeOverrides(raw: unknown, label: string): DoctrineOverrides {
  if (raw === undefined) return {};
  const overrides = record(raw, label);
  const out: Record<string, unknown> = { ...overrides };
  if (
    overrides.engagementDistance !== undefined &&
    typeof overrides.engagementDistance !== 'number'
  )
    throw new Error('Engagement distance doctrine must be a number.');
  if (overrides.fallbackHp !== undefined && typeof overrides.fallbackHp !== 'number')
    throw new Error('Fallback HP doctrine must be a number.');
  if (
    overrides.positionPreference !== undefined &&
    typeof overrides.positionPreference !== 'string'
  )
    throw new Error('Unknown position preference doctrine.');
  if (overrides.routePreference !== undefined && typeof overrides.routePreference !== 'string')
    throw new Error('Unknown route preference doctrine.');
  if (overrides.grenades !== undefined)
    out.grenades = record(overrides.grenades, 'Grenade doctrine');
  if (overrides.medical !== undefined) out.medical = record(overrides.medical, 'Medical doctrine');
  if (overrides.outOfAmmoBehavior !== undefined && typeof overrides.outOfAmmoBehavior !== 'string')
    throw new Error('Unknown empty-rifle behavior.');
  if (overrides.fireWhileMoving !== undefined && typeof overrides.fireWhileMoving !== 'boolean')
    throw new Error('Fire while moving doctrine must be a boolean.');
  if (overrides.mission !== undefined && typeof overrides.mission !== 'string')
    throw new Error('Unknown mission doctrine.');
  if (overrides.chargeDistance !== undefined && typeof overrides.chargeDistance !== 'number')
    throw new Error('Charge distance doctrine must be a number.');
  if (overrides.bayonet !== undefined && typeof overrides.bayonet !== 'string')
    throw new Error('Unknown bayonet doctrine.');
  if (
    overrides.maxShootersPerTarget !== undefined &&
    typeof overrides.maxShootersPerTarget !== 'number'
  )
    throw new Error('Shooters per target doctrine must be a number.');
  if (overrides.fireAtSuspected !== undefined && typeof overrides.fireAtSuspected !== 'boolean')
    throw new Error('Fire at suspected doctrine must be a boolean.');
  if (overrides.formation !== undefined && typeof overrides.formation !== 'string')
    throw new Error('Unknown formation doctrine.');
  if (overrides.formationSpacing !== undefined && typeof overrides.formationSpacing !== 'number')
    throw new Error('Formation spacing doctrine must be a number.');
  if (
    overrides.formationOverCover !== undefined &&
    typeof overrides.formationOverCover !== 'boolean'
  )
    throw new Error('Formation over cover doctrine must be a boolean.');
  if (overrides.fireDiscipline !== undefined && typeof overrides.fireDiscipline !== 'string')
    throw new Error('Unknown fire discipline doctrine.');
  if (overrides.initiative !== undefined && typeof overrides.initiative !== 'string')
    throw new Error('Unknown initiative doctrine.');
  if (overrides.deploymentInertia !== undefined && typeof overrides.deploymentInertia !== 'number')
    throw new Error('Deployment inertia doctrine must be a number.');
  return out as DoctrineOverrides;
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
    text(f.name, 'Faction name', 64, true);
    if (
      typeof f.color !== 'number' ||
      !Number.isInteger(f.color) ||
      f.color < 0 ||
      f.color > 0xffffff
    )
      throw new Error('Faction color must be a valid 24-bit RGB integer.');
    if (f.patrolDirection !== 'forward' && f.patrolDirection !== 'reverse')
      throw new Error('Faction patrol direction must be forward or reverse.');
    const doctrine = schemaVersion >= 4 ? normalizeOverrides(f.doctrine, 'Faction doctrine') : {};
    return {
      id: f.id,
      name: f.name,
      color: f.color,
      patrolDirection: f.patrolDirection,
      doctrine,
    };
  });
}

function migrateGroups(raw: unknown, schemaVersion: SchemaVersion): GroupDefinition[] {
  if (schemaVersion < 4 || raw === undefined) return [];
  return list(raw, 'Groups').map((value) => {
    const g = record(value, 'Group');
    return {
      ...g,
      doctrine: normalizeOverrides(g.doctrine, 'Group doctrine'),
    } as unknown as GroupDefinition;
  });
}

/** Checks portable envelope and upgrades v1-v5 in memory to v6; Rust owns gameplay validation. */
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
    doc.schemaVersion !== 6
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
      : list(scenario.emplacedWeapons, 'Emplaced weapons');
  if (scenario.officerMode !== undefined) {
    record(scenario.officerMode, 'Officer Mode');
  }
  const units = list(scenario.units, 'Units').map((value) => {
    const unit = record(value, 'Soldier');
    return {
      ...unit,
      doctrine: migrateUnitDoctrine(unit.doctrine, version, defaults?.defaultDoctrine),
    };
  });
  // Parsing makes a detached plain-data document. Unknown metadata has no executable behavior.
  return {
    format: '2nd-hand-combat-scenario',
    schemaVersion: 6,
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

function openDatabase(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    if (!globalThis.indexedDB) {
      reject(new Error('Browser scenario storage is unavailable. Export a JSON backup instead.'));
      return;
    }
    let request: IDBOpenDBRequest;
    let blocked = false;
    try {
      request = indexedDB.open(DATABASE, 1);
    } catch (error) {
      reject(error);
      return;
    }
    request.onupgradeneeded = () => {
      if (!request.result.objectStoreNames.contains(STORE))
        request.result.createObjectStore(STORE, { keyPath: 'id' });
    };
    request.onerror = () =>
      reject(
        new Error(
          `Cannot open the scenario library: ${request.error?.message ?? 'storage failed'}`,
        ),
      );
    request.onblocked = () => {
      blocked = true;
      reject(
        new Error('The scenario library is blocked by another tab. Close that tab and retry.'),
      );
    };
    request.onsuccess = () => {
      if (blocked) {
        request.result.close();
        return;
      }
      request.result.onversionchange = () => request.result.close();
      resolve(request.result);
    };
  });
}

async function transaction<T>(
  mode: IDBTransactionMode,
  operation: (store: IDBObjectStore) => IDBRequest<T>,
): Promise<T> {
  const db = await openDatabase();
  return new Promise((resolve, reject) => {
    let tx: IDBTransaction;
    try {
      tx = db.transaction(STORE, mode);
    } catch (error) {
      db.close();
      reject(error);
      return;
    }
    let result: T;
    let request: IDBRequest<T>;
    try {
      request = operation(tx.objectStore(STORE));
    } catch (error) {
      tx.abort();
      db.close();
      reject(error);
      return;
    }
    request.onsuccess = () => {
      result = request.result;
    };
    tx.oncomplete = () => {
      db.close();
      resolve(result);
    };
    const fail = () => {
      db.close();
      reject(
        new Error(
          `Scenario storage failed: ${tx.error?.message ?? request.error?.message ?? 'the transaction was aborted'}. Your draft is still open; export a JSON backup.`,
        ),
      );
    };
    tx.onerror = fail;
    tx.onabort = fail;
  });
}

export async function listScenarios(defaults: MigrationDefaults): Promise<SavedScenario[]> {
  const entries = await transaction<unknown[]>('readonly', (store) => store.getAll());
  return entries
    .map((value) => {
      const entry = record(value, 'Saved scenario');
      text(entry.id, 'Saved scenario ID', 100, true);
      text(entry.updatedAt, 'Modification time', 100, true);
      const document = parseScenarioDocument(JSON.stringify(entry.document), defaults);
      return { id: entry.id, updatedAt: entry.updatedAt, document };
    })
    .sort((a, b) => b.updatedAt.localeCompare(a.updatedAt) || a.id.localeCompare(b.id));
}

/** Caller must obtain structural approval from Rust before saving this editable document. */
export async function saveScenario(
  document: ScenarioDocument,
  id: string = crypto.randomUUID(),
): Promise<SavedScenario> {
  const safe = parseScenarioDocument(JSON.stringify(document));
  const entry: SavedScenario = { id, updatedAt: new Date().toISOString(), document: safe };
  await transaction('readwrite', (store) => store.put(entry));
  return structuredClone(entry);
}

/**
 * Atomically reads the current stored record, updates only its name and modification timestamp,
 * and writes it back inside a single IndexedDB read-write transaction so stale tabs cannot
 * revert newer edits or resurrect deleted scenarios.
 */
export async function renameScenario(
  id: string,
  name: string,
  defaults: MigrationDefaults,
): Promise<SavedScenario> {
  text(name, 'Scenario name', 100, true);
  const db = await openDatabase();
  return new Promise((resolve, reject) => {
    let tx: IDBTransaction;
    try {
      tx = db.transaction(STORE, 'readwrite');
    } catch (error) {
      db.close();
      reject(error);
      return;
    }
    const store = tx.objectStore(STORE);
    let updated: SavedScenario | null = null;
    let failure: Error | null = null;
    let settled = false;
    const finishError = (err: Error) => {
      if (settled) return;
      settled = true;
      db.close();
      reject(err);
    };
    const abortWith = (err: unknown) => {
      failure = err instanceof Error ? err : new Error(String(err));
      try {
        tx.abort();
      } catch {
        finishError(failure);
      }
    };
    const getReq = store.get(id);
    getReq.onsuccess = () => {
      try {
        const raw = getReq.result;
        if (raw === undefined) {
          abortWith(
            new Error(
              'This saved scenario no longer exists (it may have been deleted in another tab).',
            ),
          );
          return;
        }
        const entry = record(raw, 'Saved scenario');
        text(entry.id, 'Saved scenario ID', 100, true);
        text(entry.updatedAt, 'Modification time', 100, true);
        const document = parseScenarioDocument(JSON.stringify(entry.document), defaults);
        document.name = name;
        const safe = parseScenarioDocument(JSON.stringify(document));
        updated = { id: entry.id, updatedAt: new Date().toISOString(), document: safe };
        store.put(updated);
      } catch (err) {
        abortWith(err);
      }
    };
    tx.oncomplete = () => {
      if (settled) return;
      settled = true;
      db.close();
      if (updated) resolve(structuredClone(updated));
      else reject(new Error('Scenario rename completed without an updated record.'));
    };
    const fail = () => {
      finishError(
        failure ??
          new Error(
            `Scenario storage failed: ${tx.error?.message ?? getReq.error?.message ?? 'the transaction was aborted'}. Your draft is still open; export a JSON backup.`,
          ),
      );
    };
    tx.onerror = fail;
    tx.onabort = fail;
  });
}

export async function deleteScenario(id: string): Promise<void> {
  await transaction('readwrite', (store) => store.delete(id));
}

export function downloadScenario(document: ScenarioDocument): void {
  const safe = parseScenarioDocument(JSON.stringify(document));
  const url = URL.createObjectURL(new Blob([JSON.stringify(safe)], { type: 'application/json' }));
  const anchor = window.document.createElement('a');
  anchor.href = url;
  anchor.download = `${safe.name.replace(/[^a-zA-Z0-9_-]+/g, '-').slice(0, 80) || 'scenario'}.json`;
  anchor.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}
