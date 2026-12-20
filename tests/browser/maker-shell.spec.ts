// Map Maker on the battle screens' shell, over the real Worker/WASM path: the collapsible docks,
// the grouped tool palette, the inspector tablist (keyboard movement, a map selection opening
// Selected and its clearing going back), the validation strip's jump to an issue, the hover card
// under the Select tool, the placement label of a placing tool, and the "?" shortcut sheet.
import { expect, test, type Page } from '@playwright/test';
import { mapPosition, observeWorkers } from './helpers';
import { fixture, importFile, openMaker } from './library-helpers';

const MAP = { width: 8, height: 8 };

test.beforeEach(async ({ page }) => {
  await observeWorkers(page);
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await openMaker(page);
});

/** Imports the 8 × 8 library fixture, optionally changed by `edit`, and waits for it to open. */
async function openFixture(page: Page, edit?: (doc: ReturnType<typeof fixture>) => void) {
  const doc = fixture('Shell fixture');
  edit?.(doc);
  await page.getByRole('tab', { name: 'Library' }).click();
  await importFile(page, doc);
  await page.getByRole('tab', { name: 'Scenario' }).click();
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue('Shell fixture');
}

/** The page position of map point (`x`, `y`) on Map Maker's fitted canvas. */
async function onMap(page: Page, x: number, y: number) {
  const canvas = page.locator('.maker canvas');
  return (await mapPosition(page, x, y, canvas, MAP)).page;
}

async function camera(page: Page) {
  const value = await page.getByLabel('Map editor').getAttribute('data-camera');
  const [x, y, zoom] = (value ?? '').split(',').map(Number);
  return { x, y, zoom };
}

test('both docks collapse and expand, leaving the map', async ({ page }) => {
  const palette = page.getByRole('button', { name: 'Surface', exact: true });
  const tabs = page.getByRole('tablist', { name: 'Map Maker inspector' });
  await expect(palette).toBeVisible();
  await expect(tabs).toBeVisible();

  await page.getByRole('button', { name: 'Hide left panel' }).click();
  await expect(palette).toBeHidden();
  await page.getByRole('button', { name: 'Hide right panel' }).click();
  await expect(tabs).toBeHidden();
  await expect(page.getByLabel('Map editor')).toBeVisible();

  await page.getByRole('button', { name: 'Show left panel' }).click();
  await page.getByRole('button', { name: 'Show right panel' }).click();
  await expect(palette).toBeVisible();
  await expect(tabs).toBeVisible();
});

test('the palette groups the tools and presses the armed one', async ({ page }) => {
  const terrain = page.getByRole('group', { name: 'Terrain tools' });
  const entities = page.getByRole('group', { name: 'Entity tools' });
  for (const name of ['Surface', 'Raise', 'Lower', 'Set height', 'Smooth', 'Obstacle'])
    await expect(terrain.getByRole('button', { name, exact: true })).toBeVisible();
  for (const name of ['Select', 'Soldier', 'Squad', 'Crewed gun', 'Objective', 'Patrol'])
    await expect(entities.getByRole('button', { name, exact: true })).toBeVisible();

  await entities.getByRole('button', { name: 'Crewed gun', exact: true }).click();
  await expect(entities.getByRole('button', { name: 'Crewed gun', exact: true })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  await expect(page.getByLabel('Crewed gun type')).toBeVisible();
  await expect(page.getByText('Crewed gun tool', { exact: true })).toBeVisible();
});

test('the inspector is a keyboard tablist; a map selection opens Selected and Esc goes back', async ({
  page,
}) => {
  await openFixture(page);
  const tab = (name: string) => page.getByRole('tab', { name, exact: true });
  await expect(tab('Scenario')).toHaveAttribute('aria-selected', 'true');

  await tab('Scenario').focus();
  await page.keyboard.press('ArrowRight');
  await expect(tab('Library')).toHaveAttribute('aria-selected', 'true');
  await expect(tab('Library')).toBeFocused();
  await page.keyboard.press('Home');
  await expect(tab('Selected')).toHaveAttribute('aria-selected', 'true');
  await expect(page.getByText(/Nothing selected/)).toBeVisible();
  await page.keyboard.press('End');
  await expect(tab('Library')).toHaveAttribute('aria-selected', 'true');
  await tab('Forces').click();

  // Soldier #2 (South) stands at 6.5, 6.5: picking him on the map opens Selected.
  await page.getByRole('button', { name: 'Select', exact: true }).click();
  const at = await onMap(page, 6.5, 6.5);
  await page.mouse.click(at.x, at.y);
  await expect(tab('Selected')).toHaveAttribute('aria-selected', 'true');
  await expect(page.getByTestId('selected-unit')).toBeVisible();

  // Clearing the selection returns to the tab it opened from.
  await page.locator('body').press('Escape');
  await expect(tab('Forces')).toHaveAttribute('aria-selected', 'true');
});

test('a located validation issue centres the map on it', async ({ page }) => {
  // Soldier #1 stands inside the fixture's wall (3–5, 3–4): an error that names him.
  await openFixture(page, (doc) => {
    doc.scenario.units[0].position = { x: 3.5, y: 3.5 };
  });
  const strip = page.getByTestId('maker-validation');
  await expect(strip).toContainText('error');
  const toggle = page.getByTestId('validation-toggle');
  await expect(toggle).toHaveAttribute('aria-expanded', 'false');
  await toggle.click();
  await expect(toggle).toHaveAttribute('aria-expanded', 'true');
  const issue = page
    .getByTestId('validation-issue')
    .filter({ has: page.getByTestId('validation-locate') });
  await expect(issue.first()).toBeVisible();

  expect((await camera(page)).zoom).toBe(1);
  await issue.first().getByTestId('validation-locate').click();
  await expect.poll(async () => (await camera(page)).zoom).toBeGreaterThanOrEqual(2);
  const centred = await camera(page);
  expect(Math.abs(centred.x - 3.5)).toBeLessThan(0.6);
  expect(Math.abs(centred.y - 3.5)).toBeLessThan(0.6);
});

test('the Select tool shows a hover card; a placing tool labels what a click puts down', async ({
  page,
}) => {
  await openFixture(page);
  await page.getByRole('button', { name: 'Select', exact: true }).click();
  const soldier = await onMap(page, 1.5, 1.5);
  await page.mouse.move(soldier.x, soldier.y);
  const card = page.getByTestId('hover-card');
  await expect(card).toBeVisible();
  await expect(card).toContainText('North');
  await expect(page.getByTestId('placement-hint')).toHaveCount(0);

  const open = await onMap(page, 5.5, 1.5);
  await page.mouse.move(open.x, open.y);
  await expect(card).toHaveCount(0);

  await page.getByRole('button', { name: 'Objective', exact: true }).click();
  await page.mouse.move(open.x, open.y);
  await expect(page.getByTestId('placement-hint')).toContainText('Click to place');
  await expect(page.getByTestId('hover-card')).toHaveCount(0);
});

test('"?" opens the Map Maker shortcut sheet and Esc closes it', async ({ page }) => {
  await page.locator('body').press('?');
  const sheet = page.getByRole('dialog', { name: 'Shortcuts' });
  await expect(sheet).toBeVisible();
  await expect(sheet).toContainText('Form the selected soldiers into a squad');
  await page.locator('body').press('Escape');
  await expect(sheet).toHaveCount(0);
  await page.getByTestId('open-shortcuts').click();
  await expect(sheet).toBeVisible();
  await sheet.getByRole('button', { name: 'Close', exact: true }).click();
  await expect(sheet).toHaveCount(0);
});
