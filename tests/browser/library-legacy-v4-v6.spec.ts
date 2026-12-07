// Legacy v4 to v6 scenarios open upgraded in memory, never rewriting stored records; v6 objectives and Officer Mode round trip.
import { test, expect } from '@playwright/test';
import { observeWorkers } from './helpers';
import { exported, fixture, importFile, openMaker, upgraded } from './library-helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

test('v4 documents open as v5 with inherited mission defaults and v5 doctrine round trips', async ({
  page,
}, info) => {
  await openMaker(page);
  const v4 = { ...(await upgraded(page, fixture('Mission doctrine document'))), schemaVersion: 4 };
  await importFile(page, v4);
  const opened = await exported(page, info.outputPath('mission-v4-opened.json'));
  expect(opened).toEqual({ ...v4, schemaVersion: 8 });
  expect(opened.scenario.units[0].doctrine).not.toHaveProperty('mission');

  await page.getByRole('button', { name: '#1 North', exact: true }).click();
  await expect(page.getByTestId('mission')).toHaveValue('patrol');
  await expect(page.getByTestId('charge-distance')).toHaveValue('0');
  await expect(page.getByTestId('bayonet')).toHaveValue('onCharge');
  await expect(page.getByTestId('source-mission')).toHaveText('Game default');
  await page.getByTestId('mission').selectOption('hold');
  await page.getByTestId('bayonet').selectOption('fixed');
  await page.getByTestId('charge-distance').fill('60');
  await expect(page.getByTestId('source-mission')).toHaveText('Soldier override');
  await expect(page.getByText('Ready to test', { exact: true })).toBeVisible();
  const document = await exported(page, info.outputPath('mission-v5.json'));
  expect(document.schemaVersion).toBe(8);
  expect(document.scenario.units[0].doctrine).toMatchObject({
    mission: 'hold',
    chargeDistance: 60,
    bayonet: 'fixed',
  });
  expect(document.scenario.units[1].doctrine).not.toHaveProperty('mission');
  await importFile(page, document);
  expect(await exported(page, info.outputPath('mission-v5-imported.json'))).toEqual(document);
});

test('opening a stored v4 library record upgrades in memory to v5 without mutating IndexedDB', async ({
  page,
}, info) => {
  await openMaker(page);
  const v5 = await upgraded(page, fixture('Legacy v4 scenario'));
  const v4 = {
    ...v5,
    schemaVersion: 4,
    scenario: {
      ...v5.scenario,
      factions: v5.scenario.factions.map((f: Record<string, unknown>, i: number) =>
        i === 0 ? { ...f, doctrine: { engagementDistance: 7 } } : f,
      ),
      groups: [
        {
          id: 1,
          name: 'Alpha Squad',
          faction: 0,
          leader: 1,
          doctrine: { fallbackHp: 25 },
        },
      ],
      units: v5.scenario.units.map((u: Record<string, unknown>, i: number) =>
        i === 0 ? { ...u, group: 1, doctrine: { fireWhileMoving: true } } : u,
      ),
    },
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
            id: 'legacy-v4-record',
            updatedAt: '2026-04-01T00:00:00.000Z',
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
    v4,
  );
  await page.reload();
  await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
  await page
    .locator('.library-item')
    .filter({ hasText: v4.name })
    .getByRole('button', { name: 'Open', exact: true })
    .click();
  await page
    .getByRole('dialog', { name: 'Unsaved changes' })
    .getByRole('button', { name: 'Discard', exact: true })
    .click();
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue(v4.name);
  await expect(page.getByText('Unsaved changes', { exact: true })).toHaveCount(0);

  const exportedDoc = await exported(page, info.outputPath('legacy-v4-upgraded-v5.json'));
  expect(exportedDoc).toEqual({ ...v4, schemaVersion: 8 });

  const stored = await page.evaluate(
    () =>
      new Promise<{ document: unknown; updatedAt: string }>((resolve, reject) => {
        const request = indexedDB.open('2nd-hand-combat', 1);
        request.onerror = () => reject(request.error);
        request.onsuccess = () => {
          const db = request.result,
            tx = db.transaction('scenarios', 'readonly');
          const entry = tx.objectStore('scenarios').get('legacy-v4-record');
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
  expect(stored.document).toEqual(v4);
  expect(stored.updatedAt).toBe('2026-04-01T00:00:00.000Z');
});

test('v5 library record upgrades in memory to v6 without mutating IndexedDB, and v6 objectives/officerMode round trip', async ({
  page,
}, info) => {
  await openMaker(page);
  const baseV6 = await upgraded(page, fixture('Legacy v5 scenario'));
  const rawScenario = structuredClone(baseV6.scenario) as Record<string, unknown>;
  delete rawScenario.objectiveZones;
  const v5Record = {
    format: baseV6.format,
    schemaVersion: 5,
    name: baseV6.name,
    description: baseV6.description,
    scenario: rawScenario,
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
            id: 'legacy-v5-record',
            updatedAt: '2026-12-01T00:00:00.000Z',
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
    v5Record,
  );
  await page.reload();
  await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
  await page
    .locator('.library-item')
    .filter({ hasText: 'Legacy v5 scenario' })
    .getByRole('button', { name: 'Open', exact: true })
    .click();
  await page
    .getByRole('dialog', { name: 'Unsaved changes' })
    .getByRole('button', { name: 'Discard', exact: true })
    .click();
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue('Legacy v5 scenario');
  await expect(page.getByText('Unsaved changes', { exact: true })).toHaveCount(0);

  // In-memory upgraded document is schema v6 with objectiveZones: [] and no officerMode injected.
  const upgradedExport = await exported(page, info.outputPath('legacy-v5-upgraded-v6.json'));
  expect(upgradedExport.schemaVersion).toBe(8);
  expect(upgradedExport.scenario.objectiveZones).toEqual([]);
  expect(upgradedExport.scenario).not.toHaveProperty('officerMode');

  // Stored IndexedDB record must stay untouched at schemaVersion 5.
  const storedVersion = await page.evaluate(
    () =>
      new Promise<number>((resolve, reject) => {
        const request = indexedDB.open('2nd-hand-combat', 1);
        request.onerror = () => reject(request.error);
        request.onsuccess = () => {
          const db = request.result,
            tx = db.transaction('scenarios', 'readonly');
          const entry = tx.objectStore('scenarios').get('legacy-v5-record');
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
  );
  expect(storedVersion).toBe(5);

  // Import a full v6 document carrying 1914 squad doctrine, objectiveZones, and officerMode.
  const fullV6 = structuredClone(baseV6) as Record<string, unknown>;
  const sc = fullV6.scenario as Record<string, unknown>;
  fullV6.name = 'Full v6 round trip';
  sc.objectiveZones = [
    {
      id: 1,
      name: 'Village Square',
      shape: { kind: 'circle', center: { x: 4.5, y: 4.5 }, radius: 2 },
      holdSeconds: 15,
      initialOwner: 1,
    },
  ];
  sc.officerMode = {
    playerFaction: 0,
    commanderUnitId: 1,
    allowAllSeeingViewer: false,
  };
  await importFile(page, fullV6);
  await expect(page.getByText('Ready to test', { exact: true })).toBeVisible();
  const rt = await exported(page, info.outputPath('full-v6-roundtrip.json'));
  expect(rt).toEqual(fullV6);
});
