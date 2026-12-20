// Inventory and fire-distribution doctrine in portable scenarios: round trips, rejected and out-of-range imports, and provenance.
import { test, expect } from '@playwright/test';
import { observeWorkers, openDoctrineSection } from './helpers';
import {
  defaultDoctrine,
  exported,
  fixture,
  importFile,
  makerTab,
  openMaker,
} from './library-helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

test('inventory doctrines round trip through v5 export and the scenario library', async ({
  page,
}, info) => {
  await openMaker(page);
  await importFile(page, fixture('Inventory doctrine document'));
  await makerTab(page, 'Forces');
  await page.getByRole('button', { name: '#1 North', exact: true }).click();
  await expect(page.getByTestId('inventory-load')).toContainText('9.34 / 20.00 kg');
  await openDoctrineSection(page, 'supplies');
  await page.getByTestId('selected-unit').getByText('Grenades', { exact: true }).click();
  await page.getByTestId('grenade-distance').fill('5.5');
  await page.getByTestId('grenade-enemies').fill('3');
  await page.getByTestId('grenade-safety').fill('0.75');
  await page.getByTestId('grenade-policy').selectOption('never');
  await expect(page.getByTestId('grenade-distance')).toHaveCount(0);
  await page.getByTestId('grenade-policy').selectOption('clusters');
  await expect(page.getByTestId('grenade-enemies')).toHaveValue('3');
  await page.getByTestId('selected-unit').getByText('Medical supplies', { exact: true }).click();
  await page.getByTestId('medical-hp').fill('65');
  await page.getByTestId('medical-safe').fill('7');
  await page.getByTestId('medical-cooldown').fill('12');
  await page.getByTestId('medical-policy').selectOption('lowHealth');
  await expect(page.getByTestId('medical-safe')).toHaveCount(0);
  await page.getByTestId('medical-policy').selectOption('outOfContact');
  await expect(page.getByTestId('medical-safe')).toHaveValue('7');
  await page.getByTestId('ammo-behavior').selectOption('continueDoctrine');
  await openDoctrineSection(page, 'fire');
  await page.getByTestId('fire-while-moving').check();
  await makerTab(page, 'Scenario');
  await page.getByTestId('maker-no-time-limit').check();
  // Keep the last numeric input focused: exporting must not lose the click to blur validation.
  await makerTab(page, 'Selected');
  await page.getByTestId('medical-cooldown').fill('12');
  await expect(page.getByText('Ready to test', { exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Export', exact: true })).toBeEnabled();
  const document = await exported(page, info.outputPath('inventory-doctrine-v4.json'));
  expect(document.schemaVersion).toBe(10);
  expect(document.scenario.timeLimit).toBeNull();
  expect(document.scenario.units[0].doctrine).toMatchObject({
    grenades: { policy: 'clusters', maxDistance: 5.5, minEnemies: 3, safetyMargin: 0.75 },
    medical: { policy: 'outOfContact', hpThreshold: 65, safeSeconds: 7, cooldownSeconds: 12 },
    outOfAmmoBehavior: 'continueDoctrine',
    fireWhileMoving: true,
  });
  expect(document.scenario.units[0]).not.toHaveProperty('inventory');
  await page.getByRole('button', { name: 'Save', exact: true }).first().click();
  await expect(page.getByText('Unsaved changes', { exact: true })).toHaveCount(0);
  await page.reload();
  await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
  await makerTab(page, 'Library');
  await page
    .locator('.library-item')
    .filter({ hasText: document.name })
    .getByRole('button', { name: 'Open', exact: true })
    .click();
  await page
    .getByRole('dialog', { name: 'Unsaved changes' })
    .getByRole('button', { name: 'Discard', exact: true })
    .click();
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue(document.name);
  expect(await exported(page, info.outputPath('inventory-doctrine-reloaded.json'))).toEqual(
    document,
  );
  await importFile(page, document);
  expect(await exported(page, info.outputPath('inventory-doctrine-imported.json'))).toEqual(
    document,
  );
});

test('malformed supplied inventory doctrines are rejected without changing the draft', async ({
  page,
}) => {
  await openMaker(page);
  const originalName = await page.getByLabel('Name', { exact: true }).inputValue();
  const defaults = await defaultDoctrine(page);
  // Nested grenade and medical settings are replaced whole, so each must be complete.
  const unknownPolicy = fixture('Invalid doctrine');
  unknownPolicy.scenario.units[0].doctrine.grenades = { ...defaults.grenades, policy: 'invalid' };
  const partialMedical = fixture('Malformed medical override');
  partialMedical.scenario.units[0].doctrine.medical = { policy: 'never' };
  const partialGrenades = fixture('Malformed grenade override');
  partialGrenades.scenario.units[0].doctrine.grenades = { policy: 'never' };
  for (const [document, error] of [
    [unknownPolicy, /unknown variant|policy/i],
    [partialMedical, /Medical|hpThreshold|threshold/i],
    [partialGrenades, /maxDistance|Maximum throw distance/i],
  ] as const) {
    await page.locator('input[type=file]').setInputFiles({
      name: 'invalid.json',
      mimeType: 'application/json',
      buffer: Buffer.from(JSON.stringify(document)),
    });
    await expect(page.getByRole('alert')).toContainText(error);
    await expect(page.getByLabel('Name', { exact: true })).toHaveValue(originalName);
  }
});

test('out-of-range inventory doctrine imports as an editable draft with validation errors', async ({
  page,
}) => {
  await openMaker(page);
  const outOfRange = fixture('Out of range inventory doctrine');
  outOfRange.scenario.units[0].doctrine.grenades = {
    ...(await defaultDoctrine(page)).grenades,
    maxDistance: 2,
    safetyMargin: 1,
  };
  await importFile(page, outOfRange);
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue(outOfRange.name);
  await expect(page.getByText('Draft can be saved; resolve issues to test.')).toBeVisible();
  await page.getByTestId('validation-toggle').click();
  await expect(
    page.getByText(
      'error: Inventory doctrine values are outside supported ranges or inconsistent.',
    ),
  ).toBeVisible();
  await expect(page.getByRole('button', { name: 'Test battle', exact: true })).toBeDisabled();
  await makerTab(page, 'Forces');
  await page.getByRole('button', { name: '#1 North', exact: true }).click();
  await openDoctrineSection(page, 'supplies');
  await page.getByTestId('selected-unit').getByText('Grenades', { exact: true }).click();
  await page.getByTestId('grenade-distance').fill('5.5');
  await expect(page.getByText('Ready to test', { exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Test battle', exact: true })).toBeEnabled();
});

test('maxShootersPerTarget provenance, reset to inherit, and v5 round trip work', async ({
  page,
}, info) => {
  await openMaker(page);
  await importFile(page, fixture('Fire distribution document'));
  await makerTab(page, 'Forces');
  await page.getByRole('button', { name: '#1 North', exact: true }).click();
  await openDoctrineSection(page, 'fire');
  await expect(page.getByTestId('max-shooters')).toHaveValue('0');
  await expect(page.getByTestId('source-maxShootersPerTarget')).toHaveText('Game default');
  await page.getByTestId('max-shooters').fill('3');
  await expect(page.getByTestId('source-maxShootersPerTarget')).toHaveText('Soldier override');
  await expect(page.getByText('Ready to test', { exact: true })).toBeVisible();

  const savedDoc = await exported(page, info.outputPath('max-shooters-v5.json'));
  expect(savedDoc.schemaVersion).toBe(10);
  expect(savedDoc.scenario.units[0].doctrine.maxShootersPerTarget).toBe(3);

  await page.getByTestId('reset-maxShootersPerTarget').click();
  await expect(page.getByTestId('max-shooters')).toHaveValue('0');
  await expect(page.getByTestId('source-maxShootersPerTarget')).toHaveText('Game default');
  const resetDoc = await exported(page, info.outputPath('max-shooters-reset-v5.json'));
  expect(resetDoc.scenario.units[0].doctrine).not.toHaveProperty('maxShootersPerTarget');
});
