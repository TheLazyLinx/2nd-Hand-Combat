/**
 * IndexedDB scenario library (`2nd-hand-combat` / `scenarios`) and JSON export. Every record
 * read or written passes through `parseScenarioDocument` (`scenario-document.ts`).
 *
 * Invariants:
 * - Stored records are never rewritten automatically, only by an explicit Save or Rename.
 * - A record that cannot be opened (saved by another version of the game, or malformed) is listed
 *   as unsupported with the reason, so it never hides the rest of the library and can be deleted.
 */

import {
  parseScenarioDocument,
  record,
  text,
  UnsupportedScenarioVersionError,
} from './scenario-document';
import type { ScenarioDocument } from './types';

export interface SavedScenario {
  id: string;
  updatedAt: string;
  document: ScenarioDocument;
}

/**
 * A stored record from another version of the game, or a malformed one: listed so it can be
 * deleted, never opened.
 */
export interface UnsupportedSavedScenario {
  id: string;
  /** Empty when the record has no usable date. */
  updatedAt: string;
  /** The record's name, when it has a usable one. */
  name: string;
  /** Why it cannot open: the version found, or what is wrong with the record. */
  reason: string;
}

export interface ScenarioLibrary {
  saved: SavedScenario[];
  unsupported: UnsupportedSavedScenario[];
}

const DATABASE = '2nd-hand-combat';
const STORE = 'scenarios';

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

const newestFirst = (a: { id: string; updatedAt: string }, b: { id: string; updatedAt: string }) =>
  b.updatedAt.localeCompare(a.updatedAt) || a.id.localeCompare(b.id);

/** The entry for a record that failed to open with `error`, or `null` without an ID to delete by. */
function unsupportedEntry(value: unknown, error: unknown): UnsupportedSavedScenario | null {
  const entry = (value ?? {}) as Record<string, unknown>;
  if (typeof entry.id !== 'string' || !entry.id) return null;
  const name = (entry.document as { name?: unknown } | null | undefined)?.name;
  const why = error instanceof Error ? error.message : String(error);
  return {
    id: entry.id,
    updatedAt: typeof entry.updatedAt === 'string' ? entry.updatedAt : '',
    name: typeof name === 'string' && name.trim() ? name.slice(0, 100) : 'Untitled scenario',
    reason:
      error instanceof UnsupportedScenarioVersionError
        ? why
        : `This saved scenario is damaged and cannot be opened: ${why}`,
  };
}

/** Every stored record, newest first; one that cannot be opened is `unsupported`. */
export async function listScenarios(): Promise<ScenarioLibrary> {
  const entries = await transaction<unknown[]>('readonly', (store) => store.getAll());
  const library: ScenarioLibrary = { saved: [], unsupported: [] };
  for (const value of entries) {
    try {
      const entry = record(value, 'Saved scenario');
      text(entry.id, 'Saved scenario ID', 100, true);
      text(entry.updatedAt, 'Modification time', 100, true);
      const document = parseScenarioDocument(JSON.stringify(entry.document));
      library.saved.push({ id: entry.id, updatedAt: entry.updatedAt, document });
    } catch (error) {
      const entry = unsupportedEntry(value, error);
      if (entry) library.unsupported.push(entry);
    }
  }
  library.saved.sort(newestFirst);
  library.unsupported.sort(newestFirst);
  return library;
}

/** Caller must obtain structural approval from Rust before saving this editable document. */
export async function saveScenario(
  document: ScenarioDocument,
  baseline?: { id: string; snapshot: string | null },
): Promise<SavedScenario> {
  const safe = parseScenarioDocument(JSON.stringify(document));
  if (baseline) {
    // The editor fingerprints the draft before storage normalizes optional fields.
    const expected = baseline.snapshot && JSON.stringify(parseScenarioDocument(baseline.snapshot));
    return updateScenario(baseline.id, (current) => {
      if (JSON.stringify(current) !== expected) {
        throw new Error(
          'This scenario changed in another tab. Save as copy to keep your draft, or open the latest library entry.',
        );
      }
      return safe;
    });
  }
  const entry: SavedScenario = {
    id: crypto.randomUUID(),
    updatedAt: new Date().toISOString(),
    document: safe,
  };
  await transaction('readwrite', (store) => store.add(entry));
  return structuredClone(entry);
}

/**
 * Atomically reads the current stored record, updates only its name and modification timestamp,
 * and writes it back inside a single IndexedDB read-write transaction so stale tabs cannot
 * revert newer edits or resurrect deleted scenarios.
 */
export async function renameScenario(id: string, name: string): Promise<SavedScenario> {
  text(name, 'Scenario name', 100, true);
  return updateScenario(id, (document) => ({ ...document, name }));
}

async function updateScenario(
  id: string,
  change: (document: ScenarioDocument) => ScenarioDocument,
): Promise<SavedScenario> {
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
              'This saved scenario no longer exists (it may have been deleted in another tab). Use Save as copy to keep your draft.',
            ),
          );
          return;
        }
        const entry = record(raw, 'Saved scenario');
        text(entry.id, 'Saved scenario ID', 100, true);
        text(entry.updatedAt, 'Modification time', 100, true);
        const document = parseScenarioDocument(JSON.stringify(entry.document));
        const safe = parseScenarioDocument(JSON.stringify(change(document)));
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
      else reject(new Error('Scenario update completed without an updated record.'));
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
