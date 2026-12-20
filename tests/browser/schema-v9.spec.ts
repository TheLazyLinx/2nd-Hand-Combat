/**
 * Schema v9 (ADR 0032) browser coverage: doctrine `chargeTrigger` and `entrenchOnHold` authored in
 * Map Maker, through export, the IndexedDB library and the real Worker start command; and a
 * stored v8 save, which is listed as unsupported rather than upgraded (owner decision, pre-beta).
 */
import { expect, test, type Page } from '@playwright/test';
import { observeWorkers, openDoctrineSection } from './helpers';
import {
  applyAt,
  exported,
  makerTab,
  openFromLibrary,
  openMaker,
  storedSchemaVersion,
  storeRecord,
} from './library-helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

/** One soldier per side: #1 North at (10, 10), #2 South at (40, 10). */
async function placeOpposingSoldiers(page: Page) {
  await page.getByRole('button', { name: 'Soldier', exact: true }).click();
  await page.getByLabel('Faction', { exact: true }).selectOption('0');
  await applyAt(page, 10, 10);
  await page.getByLabel('Faction', { exact: true }).selectOption('1');
  await applyAt(page, 40, 10);
}

test('charge trigger and entrench on hold survive export and the library and reach the Worker', async ({
  page,
}, info) => {
  await openMaker(page);
  await page.getByLabel('Name', { exact: true }).fill('Fire superiority');
  await placeOpposingSoldiers(page);

  // North waits for fire superiority; soldier #1 inherits it and puts his spade away.
  await makerTab(page, 'Forces');
  await page.getByTestId('edit-faction-doctrine-0').click();
  await expect(page.getByTestId('faction-charge-trigger')).toHaveValue('distance');
  await page.getByTestId('faction-charge-trigger').selectOption('enemySuppressed');
  await makerTab(page, 'Forces');
  await page.getByRole('button', { name: '#1 North', exact: true }).click();
  await expect(page.getByTestId('charge-trigger')).toHaveValue('enemySuppressed');
  await expect(page.getByTestId('source-chargeTrigger')).toHaveText('Faction: North');
  await openDoctrineSection(page, 'supplies');
  await expect(page.getByTestId('entrench-on-hold')).toBeChecked();
  await expect(page.getByTestId('source-entrenchOnHold')).toHaveText('Game default');
  await page.getByTestId('entrench-on-hold').uncheck();
  await expect(page.getByTestId('source-entrenchOnHold')).toHaveText('Soldier override');
  await expect(page.getByText('Ready to test', { exact: true })).toBeVisible();

  const doc = await exported(page, info.outputPath('charge-entrench-v9.json'));
  expect(doc.schemaVersion).toBe(10);
  expect(doc.scenario.factions[0].doctrine.chargeTrigger).toBe('enemySuppressed');
  expect(doc.scenario.units[0].doctrine).toEqual({ entrenchOnHold: false });
  expect(doc.scenario.units[1].doctrine).toEqual({});

  // The library round trip keeps every v9 field.
  await page.getByRole('button', { name: 'Save', exact: true }).first().click();
  await expect(page.getByText('Unsaved changes', { exact: true })).toHaveCount(0);
  await page.reload();
  await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
  await openFromLibrary(page, 'Fire superiority');
  expect(await exported(page, info.outputPath('charge-entrench-reopened.json'))).toEqual(doc);

  // The Worker's start command carries them to the simulation.
  await page.getByRole('button', { name: 'Test battle', exact: true }).click();
  await page.getByTestId('start-battle').click();
  await expect
    .poll(() =>
      page.evaluate(() => {
        const start = (window.observedWorkers.at(-1)?.sent ?? []).findLast(
          (m) => m.type === 'start',
        );
        if (start?.type !== 'start') return null;
        return {
          chargeTrigger: start.scenario.factions[0].doctrine.chargeTrigger,
          entrenchOnHold: start.scenario.units[0].doctrine.entrenchOnHold,
        };
      }),
    )
    .toEqual({ chargeTrigger: 'enemySuppressed', entrenchOnHold: false });
});

test('a stored v8 save is listed as unsupported and can be deleted, without hiding current saves', async ({
  page,
}, info) => {
  await openMaker(page);
  await page.getByLabel('Name', { exact: true }).fill('Current scenario');
  await placeOpposingSoldiers(page);
  await expect(page.getByText('Ready to test', { exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Save', exact: true }).first().click();
  await expect(page.getByText('Unsaved changes', { exact: true })).toHaveCount(0);
  const current = await exported(page, info.outputPath('current.json'));

  // Before beta, saves from older versions are not upgraded.
  const v8 = { ...structuredClone(current), schemaVersion: 8, name: 'Old v8 scenario' };
  await storeRecord(page, 'legacy-v8-record', v8, '2026-12-12T00:00:00.000Z');
  await page.reload();
  await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
  const unsupported = page.getByTestId('unsupported-saved');
  await expect(unsupported).toHaveCount(1);
  await expect(unsupported).toContainText('Old v8 scenario');
  await expect(unsupported).toContainText(
    'This scenario version (format 8) is not supported: it was made by an older version of the game.',
  );
  await expect(unsupported.getByRole('button', { name: 'Open', exact: true })).toHaveCount(0);
  await openFromLibrary(page, 'Current scenario');
  expect(await storedSchemaVersion(page, 'legacy-v8-record')).toBe(8);

  // Skirmish offers only the save this version can open.
  await page.getByRole('button', { name: 'Main menu', exact: true }).click();
  await page.getByRole('button', { name: /01 Skirmish/ }).click();
  const presets = page.getByTestId('map-preset').locator('option');
  await expect(presets.filter({ hasText: 'Current scenario' })).toHaveCount(1);
  await expect(presets.filter({ hasText: 'Old v8 scenario' })).toHaveCount(0);

  // Deleting it removes the stored record and leaves the current save.
  await page.goto('/');
  await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
  await makerTab(page, 'Library');
  await unsupported.getByRole('button', { name: 'Delete', exact: true }).click();
  await page
    .getByRole('dialog', { name: 'Delete scenario', exact: true })
    .getByRole('button', { name: 'Delete', exact: true })
    .click();
  await expect(unsupported).toHaveCount(0);
  await expect(page.locator('.library-item').filter({ hasText: 'Current scenario' })).toHaveCount(
    1,
  );
});
