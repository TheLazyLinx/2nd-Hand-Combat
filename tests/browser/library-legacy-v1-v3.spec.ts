// Legacy v1 to v3 scenarios open and import upgraded in memory, never rewriting stored records.
import { test, expect } from '@playwright/test';
import { observeWorkers } from './helpers';
import {
  exported,
  fixture,
  importFile,
  openMaker,
  upgraded,
  upgradedV2,
  upgradedV3,
} from './library-helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

test(
  'opening a legacy library record upgrades in memory without writing or becoming dirty',
  { tag: '@smoke' },
  async ({ page }, info) => {
    await openMaker(page);
    const legacy = fixture('Legacy stored inventory scenario');
    await page.evaluate(
      (document) =>
        new Promise<void>((resolve, reject) => {
          const request = indexedDB.open('2nd-hand-combat', 1);
          request.onerror = () => reject(request.error);
          request.onsuccess = () => {
            const db = request.result,
              tx = db.transaction('scenarios', 'readwrite');
            tx.objectStore('scenarios').put({
              id: 'legacy-inventory',
              updatedAt: '2026-01-01T00:00:00.000Z',
              document,
            });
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
      legacy,
    );
    await page.reload();
    await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
    await page
      .locator('.library-item')
      .filter({ hasText: legacy.name })
      .getByRole('button', { name: 'Open', exact: true })
      .click();
    await page
      .getByRole('dialog', { name: 'Unsaved changes' })
      .getByRole('button', { name: 'Discard', exact: true })
      .click();
    await expect(page.getByLabel('Name', { exact: true })).toHaveValue(legacy.name);
    await expect(page.getByText('Unsaved changes', { exact: true })).toHaveCount(0);
    expect(await exported(page, info.outputPath('legacy-upgraded-v3.json'))).toEqual(
      await upgraded(page, legacy),
    );
    const stored = await page.evaluate(
      () =>
        new Promise<{ document: unknown; updatedAt: string }>((resolve, reject) => {
          const request = indexedDB.open('2nd-hand-combat', 1);
          request.onerror = () => reject(request.error);
          request.onsuccess = () => {
            const db = request.result,
              tx = db.transaction('scenarios', 'readonly');
            const entry = tx.objectStore('scenarios').get('legacy-inventory');
            tx.oncomplete = () => {
              db.close();
              resolve(entry.result);
            };
            tx.onerror = () => {
              db.close();
              reject(tx.error);
            };
          };
        }),
    );
    expect(stored.document).toEqual(legacy);
    expect(stored.updatedAt).toBe('2026-01-01T00:00:00.000Z');
    await page.getByRole('button', { name: 'Save', exact: true }).first().click();
    await expect
      .poll(() =>
        page.evaluate(
          () =>
            new Promise<number>((resolve, reject) => {
              const request = indexedDB.open('2nd-hand-combat', 1);
              request.onerror = () => reject(request.error);
              request.onsuccess = () => {
                const db = request.result,
                  tx = db.transaction('scenarios', 'readonly');
                const entry = tx.objectStore('scenarios').get('legacy-inventory');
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
        ),
      )
      .toBe(8);
  },
);

test('opening and importing v2 scenarios upgrades in memory to v5 without mutating stored records', async ({
  page,
}, info) => {
  await openMaker(page);
  const v1 = fixture('Legacy v2 scenario');
  const v2 = await upgradedV2(page, v1);
  v2.scenario.units[0].doctrine.grenades = {
    policy: 'anySafeTarget',
    maxDistance: 5,
    minEnemies: 2,
    safetyMargin: 0.5,
  };
  await page.evaluate(
    (document) =>
      new Promise<void>((resolve, reject) => {
        const request = indexedDB.open('2nd-hand-combat', 1);
        request.onerror = () => reject(request.error);
        request.onsuccess = () => {
          const db = request.result,
            tx = db.transaction('scenarios', 'readwrite');
          tx.objectStore('scenarios').put({
            id: 'legacy-v2-record',
            updatedAt: '2026-02-01T00:00:00.000Z',
            document,
          });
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
    v2,
  );
  await page.reload();
  await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
  await page
    .locator('.library-item')
    .filter({ hasText: v2.name })
    .getByRole('button', { name: 'Open', exact: true })
    .click();
  await page
    .getByRole('dialog', { name: 'Unsaved changes' })
    .getByRole('button', { name: 'Discard', exact: true })
    .click();
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue(v2.name);
  await expect(page.getByText('Unsaved changes', { exact: true })).toHaveCount(0);
  const exportedDoc = await exported(page, info.outputPath('legacy-v2-upgraded-v4.json'));
  expect(exportedDoc.schemaVersion).toBe(8);
  expect(exportedDoc.scenario.factions).toHaveLength(2);
  expect(exportedDoc.scenario.factions[0]).toMatchObject({ id: 0, name: 'North', doctrine: {} });
  expect(exportedDoc.scenario.groups).toEqual([]);
  expect(exportedDoc.scenario.loadouts).toEqual([]);
  expect(exportedDoc.scenario.units[0].doctrine.grenades).toEqual(
    v2.scenario.units[0].doctrine.grenades,
  );
  expect(exportedDoc.scenario.units[0].doctrine.fireWhileMoving).toBe(false);
  // Stored IndexedDB record remains untouched v2 until an explicit save.
  const stored = await page.evaluate(
    () =>
      new Promise<{ document: unknown; updatedAt: string }>((resolve, reject) => {
        const request = indexedDB.open('2nd-hand-combat', 1);
        request.onerror = () => reject(request.error);
        request.onsuccess = () => {
          const db = request.result,
            tx = db.transaction('scenarios', 'readonly');
          const entry = tx.objectStore('scenarios').get('legacy-v2-record');
          tx.oncomplete = () => {
            db.close();
            resolve(entry.result);
          };
          tx.onerror = () => {
            db.close();
            reject(tx.error);
          };
        };
      }),
  );
  expect(stored.document).toEqual(v2);
  expect(stored.updatedAt).toBe('2026-02-01T00:00:00.000Z');
  // JSON import of v2 document also upgrades cleanly to v5.
  const importedV2 = structuredClone(v2);
  importedV2.name = 'Imported v2 JSON';
  await importFile(page, importedV2);
  const importedExport = await exported(page, info.outputPath('imported-v2-upgraded-v4.json'));
  expect(importedExport.schemaVersion).toBe(8);
  expect(importedExport.scenario.groups).toEqual([]);
  expect(importedExport.scenario.units[0].doctrine.grenades).toEqual(
    v2.scenario.units[0].doctrine.grenades,
  );
  expect(importedExport.scenario.units[0].doctrine.fireWhileMoving).toBe(false);
});

test('opening and importing v3 scenarios upgrades in memory to v5 without mutating stored records', async ({
  page,
}, info) => {
  await openMaker(page);
  const v3 = await upgradedV3(page, fixture('Legacy v3 scenario'));
  v3.scenario.factions[0].name = 'Vanguard';
  v3.scenario.units[0].doctrine.fireWhileMoving = true;
  v3.scenario.units[0].doctrine.engagementDistance = 10;
  await page.evaluate(
    (document) =>
      new Promise<void>((resolve, reject) => {
        const request = indexedDB.open('2nd-hand-combat', 1);
        request.onerror = () => reject(request.error);
        request.onsuccess = () => {
          const db = request.result,
            tx = db.transaction('scenarios', 'readwrite');
          tx.objectStore('scenarios').put({
            id: 'legacy-v3-record',
            updatedAt: '2026-03-01T00:00:00.000Z',
            document,
          });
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
    v3,
  );
  await page.reload();
  await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
  await page
    .locator('.library-item')
    .filter({ hasText: v3.name })
    .getByRole('button', { name: 'Open', exact: true })
    .click();
  await page
    .getByRole('dialog', { name: 'Unsaved changes' })
    .getByRole('button', { name: 'Discard', exact: true })
    .click();
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue(v3.name);
  await expect(page.getByText('Unsaved changes', { exact: true })).toHaveCount(0);
  const exportedDoc = await exported(page, info.outputPath('legacy-v3-upgraded-v4.json'));
  expect(exportedDoc.schemaVersion).toBe(8);
  expect(exportedDoc.scenario.groups).toEqual([]);
  expect(exportedDoc.scenario.factions[0]).toMatchObject({
    id: 0,
    name: 'Vanguard',
    doctrine: {},
  });
  expect(exportedDoc.scenario.units[0].doctrine).toEqual(v3.scenario.units[0].doctrine);
  // Stored IndexedDB record remains untouched v3 until an explicit save.
  const stored = await page.evaluate(
    () =>
      new Promise<{ document: unknown; updatedAt: string }>((resolve, reject) => {
        const request = indexedDB.open('2nd-hand-combat', 1);
        request.onerror = () => reject(request.error);
        request.onsuccess = () => {
          const db = request.result,
            tx = db.transaction('scenarios', 'readonly');
          const entry = tx.objectStore('scenarios').get('legacy-v3-record');
          tx.oncomplete = () => {
            db.close();
            resolve(entry.result);
          };
          tx.onerror = () => {
            db.close();
            reject(tx.error);
          };
        };
      }),
  );
  expect(stored.document).toEqual(v3);
  expect(stored.updatedAt).toBe('2026-03-01T00:00:00.000Z');
  // JSON import of v3 document also upgrades cleanly to v5.
  const importedV3 = structuredClone(v3);
  importedV3.name = 'Imported v3 JSON';
  await importFile(page, importedV3);
  const importedExport = await exported(page, info.outputPath('imported-v3-upgraded-v4.json'));
  expect(importedExport.schemaVersion).toBe(8);
  expect(importedExport.scenario.groups).toEqual([]);
  expect(importedExport.scenario.units[0].doctrine).toEqual(v3.scenario.units[0].doctrine);
});

test('legacy upgrades preserve supplied valid inventory doctrine and fill only absent settings', async ({
  page,
}, info) => {
  await openMaker(page);
  const legacy = fixture('Partly extended legacy doctrine');
  const grenades = { policy: 'anySafeTarget', maxDistance: 4.5, minEnemies: 4, safetyMargin: 0.5 };
  Object.assign(legacy.scenario.units[0].doctrine, { grenades });
  await importFile(page, legacy);
  const document = await exported(page, info.outputPath('partly-extended-legacy.json'));
  const defaults = await upgraded(page, fixture());
  expect(document.schemaVersion).toBe(8);
  expect(document.scenario.units[0].doctrine.grenades).toEqual(grenades);
  expect(document.scenario.units[0].doctrine.medical).toEqual(
    defaults.scenario.units[0].doctrine.medical,
  );
  expect(document.scenario.units[0].doctrine.outOfAmmoBehavior).toBe(
    defaults.scenario.units[0].doctrine.outOfAmmoBehavior,
  );
  expect(document.scenario.units[0].doctrine.fireWhileMoving).toBe(false);
  expect(document.scenario.units[0].doctrine.engagementDistance).toBe(6);
});
