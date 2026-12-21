// Damaged and accented scenario data in the Map Maker library: a malformed record is listed with
// the reason and can be deleted without hiding valid saves, and accented names of the longest
// length pass both the client and the engine.
import { expect, test } from '@playwright/test';
import {
  fixture,
  importFile,
  makerTab,
  openFromLibrary,
  openMaker,
  storeRecord,
} from './library-helpers';

test('a malformed saved record is listed as damaged and can be deleted, without hiding valid saves', async ({
  page,
}) => {
  await openMaker(page);
  await importFile(page, fixture('Good scenario'));
  const broken = fixture('Broken scenario');
  await storeRecord(
    page,
    'broken-factions',
    { ...broken, scenario: { ...broken.scenario, factions: 'none' } },
    '2026-12-12T00:00:00.000Z',
  );
  await storeRecord(page, 'no-document', null, '2026-12-11T00:00:00.000Z');
  await storeRecord(page, 'bad-date', fixture('Undated scenario'), '');

  await page.reload();
  await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
  await makerTab(page, 'Library');
  const damaged = page.getByTestId('unsupported-saved');
  await expect(damaged).toHaveCount(3);
  const item = damaged.filter({ hasText: 'Broken scenario' });
  await expect(item).toContainText(
    'This saved scenario is damaged and cannot be opened: Factions must be an array.',
  );
  await expect(item.getByRole('button')).toHaveText(['Delete']);
  await expect(damaged.filter({ hasText: 'Untitled scenario' })).toHaveCount(1);
  await expect(damaged.filter({ hasText: 'Undated scenario' })).toContainText('Modification time');
  await openFromLibrary(page, 'Good scenario');

  await makerTab(page, 'Library');
  for (const left of [2, 1, 0]) {
    await damaged.first().getByRole('button', { name: 'Delete', exact: true }).click();
    await page
      .getByRole('dialog', { name: 'Delete scenario', exact: true })
      .getByRole('button', { name: 'Delete', exact: true })
      .click();
    await expect(damaged).toHaveCount(left);
  }
  await page.reload();
  await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
  await makerTab(page, 'Library');
  await expect(page.locator('.library-item')).toHaveCount(1);
  await expect(page.locator('.library-item')).toContainText('Good scenario');
});

test('the longest accented names are accepted by the client and the engine', async ({ page }) => {
  const name = 'é'.repeat(64);
  const doc = fixture('Accents');
  const factions = doc.scenario.factions.map((f, i) => (i ? f : { ...f, name }));
  const groups = [{ id: 1, name: 'Escouade', faction: 0, doctrine: {} }];
  const units = doc.scenario.units.map((u, i) => (i ? u : { ...u, group: 1 }));
  await openMaker(page);
  await importFile(page, { ...doc, scenario: { ...doc.scenario, factions, groups, units } });
  await expect(page.getByText('Ready to test', { exact: true })).toBeVisible();

  await makerTab(page, 'Forces');
  await page.getByText('Escouade', { exact: false }).first().click();
  const field = page.getByTestId('group-name');
  await field.fill(name);
  await field.blur();
  await expect(page.getByText('Ready to test', { exact: true })).toBeVisible();
  await expect(field).toHaveValue(name);

  // The field takes no more than the engine allows.
  await field.fill(`${name}é`);
  await expect(field).toHaveValue(name);
});
