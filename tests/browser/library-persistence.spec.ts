// Scenario library persistence: portable round trips, rejected imports, storage failures, duplicate, rename and delete, stale tabs, and save races.
import { test, expect } from '@playwright/test';
import { readFile } from 'node:fs/promises';
import { observeWorkers } from './helpers';
import { fixture, importFile, makerTab, openMaker } from './library-helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

test(
  'portable scenarios preserve their authored fields and survive a browser reload',
  { tag: '@smoke' },
  async ({ page }, info) => {
    await openMaker(page);
    const document = fixture();
    await importFile(page, document);
    await page.getByRole('button', { name: 'Save', exact: true }).first().click();
    await expect(page.getByText('Unsaved changes', { exact: true })).toHaveCount(0);
    const downloadEvent = page.waitForEvent('download');
    await page.getByRole('button', { name: 'Export', exact: true }).click();
    const download = await downloadEvent;
    const path = info.outputPath('scenario.json');
    await download.saveAs(path);
    expect(JSON.parse(await readFile(path, 'utf8'))).toEqual(document);
    await page.reload();
    await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
    await makerTab(page, 'Library');
    const entry = page.locator('.library-item').filter({ hasText: document.name });
    await entry.getByRole('button', { name: 'Open', exact: true }).click();
    const guard = page.getByRole('dialog', { name: 'Unsaved changes' });
    if (await guard.isVisible())
      await guard.getByRole('button', { name: 'Discard', exact: true }).click();
    await expect(page.getByLabel('Seed', { exact: true })).toHaveValue('42');
    await expect(page.getByLabel('Time limit', { exact: true })).toHaveValue('90');
    await expect(page.getByText('Ready to test', { exact: true })).toBeVisible();
  },
);

test('unsupported and malformed imports leave the current draft intact', async ({ page }) => {
  await openMaker(page);
  const originalName = await page.getByLabel('Name', { exact: true }).inputValue();
  const future = fixture();
  future.schemaVersion += 1;
  await page.locator('input[type=file]').setInputFiles({
    name: 'future.json',
    mimeType: 'application/json',
    buffer: Buffer.from(JSON.stringify(future)),
  });
  await expect(page.getByRole('alert')).toContainText(/version.*not supported/i);
  await expect(page.getByRole('alert')).toContainText('a newer version of the game');
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue(originalName);
  // Before beta, files from older versions are not upgraded.
  await page.locator('input[type=file]').setInputFiles({
    name: 'older.json',
    mimeType: 'application/json',
    buffer: Buffer.from(JSON.stringify({ ...fixture(), schemaVersion: 7 })),
  });
  await expect(page.getByRole('alert')).toContainText(
    'This scenario version (format 7) is not supported: it was made by an older version of the game.',
  );
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue(originalName);
  await page.locator('input[type=file]').setInputFiles({
    name: 'broken.json',
    mimeType: 'application/json',
    buffer: Buffer.from('{ broken'),
  });
  await expect(page.getByRole('alert')).toContainText(/not valid.*JSON/i);
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue(originalName);
  const malformed = fixture();
  malformed.scenario.map.elevations = [];
  await page.locator('input[type=file]').setInputFiles({
    name: 'bad-terrain.json',
    mimeType: 'application/json',
    buffer: Buffer.from(JSON.stringify(malformed)),
  });
  await expect(page.getByRole('alert')).toContainText(/Terrain arrays/);
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue(originalName);
});

test('storage transaction failure keeps the unsaved draft exportable', async ({ page }, info) => {
  await openMaker(page);
  await importFile(page, fixture('Export after storage failure'));
  await page.getByLabel('Description', { exact: true }).fill('Edits awaiting storage');
  await page.getByLabel('Name', { exact: true }).focus();
  await page.evaluate(() => {
    const original = IDBDatabase.prototype.transaction;
    IDBDatabase.prototype.transaction = function (...args: Parameters<IDBDatabase['transaction']>) {
      if (args[1] === 'readwrite')
        throw new DOMException('Simulated quota exceeded', 'QuotaExceededError');
      return original.apply(this, args);
    };
  });
  await page.getByRole('button', { name: 'Save', exact: true }).first().click();
  await expect(page.getByRole('alert')).toContainText(/quota/i);
  await expect(page.getByText('Unsaved changes', { exact: true })).toBeVisible();
  const downloaded = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Export', exact: true }).click();
  const path = info.outputPath('recovered.json');
  await (await downloaded).saveAs(path);
  expect(JSON.parse(await readFile(path, 'utf8')).name).toBe('Export after storage failure');
});

test('a saved full scenario loads through Skirmish and reset restores its detached starting copy', async ({
  page,
}) => {
  await openMaker(page);
  const document = fixture('Skirmish library setup');
  await importFile(page, document);
  await page.getByRole('button', { name: 'Main menu', exact: true }).click();
  await page.getByRole('button', { name: /01 Skirmish/ }).click();
  await page.getByTestId('map-preset').selectOption({ label: document.name });
  await expect(page.getByTestId('start-battle')).toBeEnabled();
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('RUNNING');
  await page.getByTestId('pause-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('PAUSED');
  await page.getByTestId('reset-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('SETUP');
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('RUNNING');
  const starts = await page.evaluate(() =>
    window.observedWorkers.at(-1)!.sent.filter((message) => message.type === 'start'),
  );
  expect(starts).toHaveLength(2);
  for (const start of starts)
    if (start.type === 'start') expect(start.scenario).toEqual(document.scenario);
});

test('library duplication, rename and confirmed deletion affect only the chosen record', async ({
  page,
}) => {
  await openMaker(page);
  await importFile(page, fixture('Original library record'));
  await makerTab(page, 'Library');
  const entries = page.locator('.library-item');
  await entries
    .filter({ hasText: 'Original library record' })
    .getByRole('button', { name: 'Duplicate', exact: true })
    .click();
  await expect(entries).toHaveCount(2);
  const duplicate = entries.filter({ hasText: 'Original library record copy' });
  await duplicate.getByRole('button', { name: 'Rename', exact: true }).click();
  const rename = page.getByRole('dialog', { name: 'Rename scenario', exact: true });
  await rename.getByRole('textbox', { name: 'Name', exact: true }).fill('Renamed copy');
  await rename.getByRole('button', { name: 'Rename', exact: true }).click();
  const renamed = entries.filter({ hasText: 'Renamed copy' });
  await renamed.getByRole('button', { name: 'Delete', exact: true }).click();
  const confirm = page.getByRole('dialog', { name: 'Delete scenario', exact: true });
  await confirm.getByRole('button', { name: 'Cancel', exact: true }).click();
  await expect(entries).toHaveCount(2);
  await renamed.getByRole('button', { name: 'Delete', exact: true }).click();
  await confirm.getByRole('button', { name: 'Delete', exact: true }).click();
  await expect(entries).toHaveCount(1);
  await expect(entries).toContainText('Original library record');
});

test('a delayed save cannot attach its library identity to a newly opened document', async ({
  page,
}) => {
  await openMaker(page);
  await page.getByLabel('Name', { exact: true }).fill('Delayed original');
  await page.getByLabel('Description', { exact: true }).focus();
  await expect(page.getByRole('button', { name: 'Export', exact: true })).toBeEnabled();
  await page.evaluate(() => {
    const original = IDBDatabase.prototype.transaction;
    IDBDatabase.prototype.transaction = function (...args: Parameters<IDBDatabase['transaction']>) {
      const tx = original.apply(this, args);
      if (args[1] === 'readwrite')
        Object.defineProperty(tx, 'oncomplete', {
          set(listener: (event: Event) => void) {
            tx.addEventListener('complete', (event) =>
              setTimeout(() => listener.call(tx, event), 1500),
            );
          },
        });
      return tx;
    };
  });
  await page.getByRole('button', { name: 'Save', exact: true }).first().click();
  await makerTab(page, 'Library');
  await page.getByRole('button', { name: 'New blank', exact: true }).click();
  await page
    .getByRole('dialog', { name: 'Unsaved changes', exact: true })
    .getByRole('button', { name: 'Discard', exact: true })
    .click();
  await makerTab(page, 'Scenario');
  await page.getByLabel('Name', { exact: true }).fill('Independent new draft');
  await page.getByLabel('Description', { exact: true }).focus();
  await expect(page.locator('.library-item')).toHaveCount(1);
  await page.getByRole('button', { name: 'Save', exact: true }).first().click();
  await expect(page.locator('.library-item')).toHaveCount(2);
  await makerTab(page, 'Library');
  await expect(page.locator('.library-item').filter({ hasText: 'Delayed original' })).toBeVisible();
  await expect(
    page.locator('.library-item').filter({ hasText: 'Independent new draft' }),
  ).toBeVisible();
});

test('renaming from a stale tab preserves newer saved edits and reports deleted records', async ({
  context,
  page,
}) => {
  await openMaker(page);
  await importFile(page, fixture('Shared tab scenario'));
  const tab1Item = page.locator('.library-item').filter({ hasText: 'Shared tab scenario' });
  await expect(tab1Item).toHaveCount(1);

  // Open a second tab so it caches the initial scenario record in memory.
  const tab2 = await context.newPage();
  await openMaker(tab2);
  const tab2Item = tab2.locator('.library-item').filter({ hasText: 'Shared tab scenario' });
  await expect(tab2Item).toHaveCount(1);

  // Tab 1 commits a newer description to IndexedDB.
  const desc = page.getByLabel('Description', { exact: true });
  await desc.fill('Newer edit committed by tab 1');
  await desc.blur();
  await expect(page.getByText('Unsaved changes', { exact: true })).toBeVisible();
  const saveButton = page.getByRole('button', { name: 'Save', exact: true });
  await expect(saveButton).toBeEnabled();
  await saveButton.click();
  await expect(page.getByText('Unsaved changes', { exact: true })).toHaveCount(0);

  // Tab 2 (still holding its stale cached list) renames the scenario.
  await makerTab(tab2, 'Library');
  await tab2Item.getByRole('button', { name: 'Rename', exact: true }).click();
  const renameDialog = tab2.getByRole('dialog', { name: 'Rename scenario', exact: true });
  await renameDialog.getByRole('textbox', { name: 'Name', exact: true }).fill('Renamed from tab 2');
  await renameDialog.getByRole('button', { name: 'Rename', exact: true }).click();
  await expect(tab2.locator('.library-item').filter({ hasText: 'Renamed from tab 2' })).toHaveCount(
    1,
  );

  // IndexedDB must hold the new name AND tab 1's newer description.
  const stored = await page.evaluate(
    () =>
      new Promise<{ id: string; document: { name: string; description: string } }[]>(
        (resolve, reject) => {
          const req = indexedDB.open('2nd-hand-combat', 1);
          req.onerror = () => reject(req.error);
          req.onsuccess = () => {
            const db = req.result;
            const tx = db.transaction('scenarios', 'readonly');
            const getAll = tx.objectStore('scenarios').getAll();
            tx.oncomplete = () => {
              db.close();
              resolve(getAll.result);
            };
            tx.onerror = () => {
              db.close();
              reject(tx.error);
            };
          };
        },
      ),
  );
  const record = stored.find((e) => e.document.name === 'Renamed from tab 2');
  expect(record).toBeDefined();
  expect(record!.document.description).toBe('Newer edit committed by tab 1');

  // Delete the record in tab 1 while tab 2 still lists it, then try renaming in tab 2.
  await page.reload();
  await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
  await makerTab(page, 'Library');
  await page
    .locator('.library-item')
    .filter({ hasText: 'Renamed from tab 2' })
    .getByRole('button', { name: 'Delete', exact: true })
    .click();
  await page
    .getByRole('dialog', { name: 'Delete scenario', exact: true })
    .getByRole('button', { name: 'Delete', exact: true })
    .click();
  await expect(page.locator('.library-item')).toHaveCount(0);

  await tab2
    .locator('.library-item')
    .filter({ hasText: 'Renamed from tab 2' })
    .getByRole('button', { name: 'Rename', exact: true })
    .click();
  const staleDialog = tab2.getByRole('dialog', { name: 'Rename scenario', exact: true });
  await staleDialog.getByRole('textbox', { name: 'Name', exact: true }).fill('Should fail');
  await staleDialog.getByRole('button', { name: 'Rename', exact: true }).click();
  await expect(tab2.getByRole('alert')).toContainText('no longer exists');
  await expect(tab2.locator('.library-item')).toHaveCount(0);
  await tab2.close();
});

test('opening a saved scenario does not overwrite edits or newer navigation made during validation', async ({
  page,
}) => {
  await page.addInitScript(() => {
    const win = window as unknown as {
      delayNextAnalyze?: boolean;
      releaseDelayedAnalyze?: (() => void) | null;
    };
    const RealWorker = window.Worker;
    window.Worker = class extends RealWorker {
      override postMessage(message: unknown) {
        const msg = message as { type?: string };
        if (win.delayNextAnalyze && msg?.type === 'analyze') {
          win.delayNextAnalyze = false;
          win.releaseDelayedAnalyze = () => {
            win.releaseDelayedAnalyze = null;
            super.postMessage(message);
          };
          return;
        }
        super.postMessage(message);
      }
    };
  });
  await openMaker(page);
  await importFile(page, fixture('First saved draft'));
  await expect(page.getByText('Unsaved changes', { exact: true })).toHaveCount(0);

  // Arm a single delayed Worker analyze for the next Open click while the current draft is clean.
  await page.evaluate(() => {
    (window as unknown as { delayNextAnalyze?: boolean }).delayNextAnalyze = true;
  });
  await makerTab(page, 'Library');
  await page
    .locator('.library-item')
    .filter({ hasText: 'First saved draft' })
    .getByRole('button', { name: 'Open', exact: true })
    .click();

  // Edit the draft while Open validation is still in flight.
  await makerTab(page, 'Scenario');
  const nameInput = page.getByLabel('Name', { exact: true });
  await nameInput.fill('Edited while Open pending');
  await nameInput.blur();
  await expect(page.getByText('Unsaved changes', { exact: true })).toBeVisible();

  // Release the delayed analyze reply; the unsaved-changes guard must appear instead of overwriting.
  await page.evaluate(() => {
    (
      window as unknown as { releaseDelayedAnalyze?: (() => void) | null }
    ).releaseDelayedAnalyze?.();
  });
  const guardDialog = page.getByRole('dialog', { name: 'Unsaved changes' });
  await expect(guardDialog).toBeVisible();
  await guardDialog.getByRole('button', { name: 'Cancel', exact: true }).click();
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue('Edited while Open pending');
});

test('importing a scenario with duplicate unit, group, or faction IDs preserves the active draft', async ({
  page,
}) => {
  await openMaker(page);
  await importFile(page, fixture('Keep this clean draft'));
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue('Keep this clean draft');

  const dupUnits = fixture('Duplicate unit IDs');
  dupUnits.scenario.units[1].id = dupUnits.scenario.units[0].id;
  await page.locator('input[type="file"]').setInputFiles({
    name: 'dup-units.json',
    mimeType: 'application/json',
    buffer: Buffer.from(JSON.stringify(dupUnits)),
  });
  await expect(page.getByRole('alert')).toContainText('Unit IDs must be unique');
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue('Keep this clean draft');
});
