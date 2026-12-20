// Shared steps for the scenario library specs: a v8 fixture, opening Map Maker, importing a file,
// and exporting the current document.
import { expect, type Page } from '@playwright/test';
import { readFile } from 'node:fs/promises';

/** A small current-version (v10) document: two soldiers with partial doctrine overrides. */
export function fixture(name = 'Library round trip') {
  return {
    format: '2nd-hand-combat-scenario',
    schemaVersion: 10,
    name,
    description: 'Portable custom setup',
    scenario: {
      seed: 42,
      timeLimit: 90,
      factions: [
        { id: 0, name: 'North', color: 0x315f62, patrolDirection: 'forward', doctrine: {} },
        { id: 1, name: 'South', color: 0xa24f32, patrolDirection: 'reverse', doctrine: {} },
      ],
      groups: [],
      loadouts: [],
      objectiveZones: [],
      map: {
        width: 8,
        height: 8,
        surfaces: Array(64).fill('open'),
        elevations: Array(81).fill(0),
        obstacles: [{ x: 3, y: 3, width: 2, height: 1, heightMetres: 0.9 }],
        patrol: [
          { x: 2.5, y: 2.5 },
          { x: 5.5, y: 5.5 },
        ],
      },
      units: [0, 1].map((faction) => ({
        id: faction + 1,
        faction,
        definitionId: 'infantry',
        position: { x: faction ? 6.5 : 1.5, y: faction ? 6.5 : 1.5 },
        doctrine: {
          engagementDistance: 6,
          fallbackHp: 35,
          positionPreference: 'cover',
          routePreference: 'protected',
        } as Record<string, unknown>,
      })),
    },
  };
}
/** The game's default doctrine from the Worker catalog, for filling whole nested settings. */
export function defaultDoctrine(page: Page) {
  return page.evaluate(() => {
    const ready = window.observedWorkers
      .at(-1)!
      .received.find((message) => message.type === 'ready');
    if (!ready || ready.type !== 'ready') throw new Error('Catalog unavailable');
    return ready.catalog.defaultDoctrine;
  });
}
export async function openMaker(page: Page) {
  await page.goto('/');
  await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
  await expect(page.getByLabel('Name', { exact: true })).toBeVisible();
  await expect(page.getByText(/Draft can be saved|Ready to test/)).toBeVisible();
}
export async function importFile(page: Page, value: unknown) {
  // A finished import saves the document as a new library record. Wait for that rather than
  // the name field, which already matches when a same-named document is re-imported while the
  // unsaved-changes guard has not opened yet.
  const records = page.locator('.library-item');
  const before = await records.count();
  await page.locator('input[type=file]').setInputFiles({
    name: 'scenario.json',
    mimeType: 'application/json',
    buffer: Buffer.from(JSON.stringify(value)),
  });
  await expect(async () => {
    const guard = page.getByRole('dialog', { name: 'Unsaved changes' });
    if (await guard.isVisible())
      await guard.getByRole('button', { name: 'Discard', exact: true }).click();
    await expect(records).toHaveCount(before + 1, { timeout: 500 });
  }).toPass({ timeout: 10_000 });
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue(
    (value as { name: string }).name,
  );
  await expect(page.getByText(/Ready to test|Draft can be saved/)).toBeVisible();
}
export async function exported(page: Page, path: string) {
  const downloaded = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Export', exact: true }).click();
  await (await downloaded).saveAs(path);
  return JSON.parse(await readFile(path, 'utf8'));
}

export async function applyAt(page: Page, column: number, row: number) {
  await page.getByLabel('Edit column', { exact: true }).fill(String(column));
  await page.getByLabel('Edit row', { exact: true }).fill(String(row));
  await page.getByRole('button', { name: 'Apply at coordinates', exact: true }).click();
}

/** Opens one of the Map Maker inspector's tabs: Selected, Forces, Scenario or Library. */
export async function makerTab(page: Page, name: 'Selected' | 'Forces' | 'Scenario' | 'Library') {
  await page.getByRole('tab', { name, exact: true }).click();
}

export async function openFromLibrary(page: Page, name: string) {
  await makerTab(page, 'Library');
  await page
    .locator('.library-item')
    .filter({ hasText: name })
    .getByRole('button', { name: 'Open', exact: true })
    .click();
  const guard = page.getByRole('dialog', { name: 'Unsaved changes' });
  await expect(async () => {
    if (await guard.isVisible())
      await guard.getByRole('button', { name: 'Discard', exact: true }).click();
    await expect(page.getByLabel('Name', { exact: true })).toHaveValue(name);
  }).toPass({ timeout: 10_000 });
}

/** Reads the stored IndexedDB record's schema version without going through the app. */
export function storedSchemaVersion(page: Page, id: string) {
  return page.evaluate(
    (recordId) =>
      new Promise<number>((resolve, reject) => {
        const request = indexedDB.open('2nd-hand-combat', 1);
        request.onerror = () => reject(request.error);
        request.onsuccess = () => {
          const db = request.result;
          const tx = db.transaction('scenarios', 'readonly');
          const entry = tx.objectStore('scenarios').get(recordId);
          tx.oncomplete = () => {
            db.close();
            resolve(entry.result.document.schemaVersion);
          };
          tx.onerror = () => {
            db.close();
            reject(tx.error);
          };
        };
      }),
    id,
  );
}

/** Writes a raw library record straight into IndexedDB, bypassing the app (for example an older-version save). */
export function storeRecord(page: Page, id: string, document: unknown, updatedAt: string) {
  return page.evaluate(
    ({ id, document, updatedAt }) =>
      new Promise<void>((resolve, reject) => {
        const request = indexedDB.open('2nd-hand-combat', 1);
        request.onerror = () => reject(request.error);
        request.onsuccess = () => {
          const db = request.result;
          const tx = db.transaction('scenarios', 'readwrite');
          tx.objectStore('scenarios').put({ id, updatedAt, document });
          tx.oncomplete = () => {
            db.close();
            resolve();
          };
          tx.onerror = () => {
            db.close();
            reject(tx.error);
          };
        };
      }),
    { id, document, updatedAt },
  );
}
