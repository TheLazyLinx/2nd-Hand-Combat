// Skirmish setup tools: undo and redo of the deployment, the palette's nation filter, placing a
// rifle squad in a drill formation, the selected squad's doctrine on the map, the battle roster's
// squad status, the hover card, and the shortcut sheet.
import { expect, test, type Page } from '@playwright/test';
import {
  analyzed,
  clickMap,
  mapPosition,
  observeWorkers,
  openSkirmish,
  squadNamed,
} from './helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

const ESCOUADE = 'deploy-squad-fr-escouade-1914';
const GRUPPE = 'deploy-squad-de-gruppe-1914';

async function soldiers(page: Page) {
  return (await analyzed(page))?.units.length ?? 0;
}

/** Deploys a French escouade at (12.5, 40) facing east, as "Escouade 1". */
async function escouade(page: Page) {
  await page.getByTestId(ESCOUADE).click();
  await clickMap(page, 12.5, 40);
  await expect.poll(() => soldiers(page)).toBe(15);
  return squadNamed(await analyzed(page), 'Escouade 1')!;
}

async function hoverMap(page: Page, x: number, y: number) {
  const at = (await mapPosition(page, x, y)).page;
  await page.mouse.move(at.x, at.y);
}

test('undo and redo step through the deployment by button and keyboard', async ({ page }) => {
  await openSkirmish(page);
  await expect(page.getByTestId('undo-setup')).toBeDisabled();
  await escouade(page);
  await page.keyboard.press('Escape');

  await page.getByTestId('undo-setup').click();
  await expect.poll(() => soldiers(page)).toBe(0);
  await expect(page.getByTestId('undo-setup')).toBeDisabled();
  await page.getByTestId('redo-setup').click();
  await expect.poll(() => soldiers(page)).toBe(15);

  await page.keyboard.press('Control+z');
  await expect.poll(() => soldiers(page)).toBe(0);
  await page.keyboard.press('Control+y');
  await expect.poll(() => soldiers(page)).toBe(15);
  await expect(page.getByTestId('redo-setup')).toBeDisabled();
});

test('the palette shows the deploying side’s nation and can show another or all', async ({
  page,
}) => {
  await openSkirmish(page);
  await expect(page.getByTestId('nation-France')).toHaveAttribute('aria-checked', 'true');
  await expect(page.getByTestId(ESCOUADE)).toBeVisible();
  await expect(page.getByTestId(GRUPPE)).toHaveCount(0);
  await expect(page.getByTestId('choose-infantry')).toBeVisible();

  await page.getByTestId('nation-Germany').click();
  await expect(page.getByTestId(GRUPPE)).toBeVisible();
  await expect(page.getByTestId(ESCOUADE)).toHaveCount(0);
  await page.getByTestId('nation-all').click();
  await expect(page.getByTestId(GRUPPE)).toBeVisible();
  await expect(page.getByTestId(ESCOUADE)).toBeVisible();

  await page.getByTestId('add-soldier-1').click();
  await expect(page.getByTestId('nation-Germany')).toHaveAttribute('aria-checked', 'true');
  await expect(page.getByTestId(ESCOUADE)).toHaveCount(0);
});

test('a rifle squad placed in line stands in its line slots with the line formation', async ({
  page,
}) => {
  await openSkirmish(page);
  await page.getByTestId(ESCOUADE).click();
  await expect(page.getByTestId('formation-open')).toHaveAttribute('aria-checked', 'true');
  await page.keyboard.press('f');
  await expect(page.getByTestId('formation-line')).toHaveAttribute('aria-checked', 'true');
  await clickMap(page, 12.5, 40);
  await expect.poll(() => soldiers(page)).toBe(15);

  const squad = squadNamed(await analyzed(page), 'Escouade 1')!;
  expect(squad.group.doctrine.formation).toBe('line');
  // Facing east, the line runs north-south: one rank, 1.5 m between neighbours.
  const followers = squad.units.filter((u) => u.id !== squad.group.leader);
  const xs = followers.map((u) => u.position.x);
  expect(Math.max(...xs) - Math.min(...xs)).toBeLessThan(0.05);
  const ys = followers.map((u) => u.position.y).sort((a, b) => a - b);
  for (let i = 1; i < ys.length; i++) expect(ys[i] - ys[i - 1]).toBeCloseTo(1.5, 1);
});

test('selecting a squad shows its doctrine on the map hint', async ({ page }) => {
  await openSkirmish(page);
  const squad = await escouade(page);
  await page.keyboard.press('Escape');
  await page.getByTestId(`roster-squad-${squad.group.id}`).click();
  await expect(page.locator('.map-hint')).toContainText(
    /ESCOUADE 1 · APPROACH \d+ M \(FIRE DEPENDS ON WEAPON\)/,
  );
  await expect(page.locator('.map-hint')).toContainText(/FALLS BACK|NEVER FALLS BACK/);
});

test('the hover card names the soldier under the pointer and his squad role', async ({ page }) => {
  await openSkirmish(page);
  const squad = await escouade(page);
  await page.keyboard.press('Escape');
  const leader = squad.units.find((u) => u.id === squad.group.leader)!;
  await hoverMap(page, leader.position.x, leader.position.y);
  const card = page.getByTestId('hover-card');
  await expect(card).toBeVisible();
  await expect(card).toContainText('Escouade 1 · squad leader');

  await hoverMap(page, 60.5, 70.5);
  await expect(card).toHaveCount(0);
});

test('in battle each squad header shows its fit soldiers and state', async ({ page }) => {
  await openSkirmish(page);
  const squad = await escouade(page);
  await page.getByTestId('add-soldier-1').click();
  await page.getByTestId(GRUPPE).click();
  await clickMap(page, 110.5, 40);
  await expect.poll(() => soldiers(page)).toBe(24);
  await expect(page.getByTestId(`roster-squad-${squad.group.id}`)).toContainText('15');

  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId(`squad-status-${squad.group.id}`)).toHaveText(
    /^\d+\/15 · (Steady|Shaken|Pinned|Broken|Out of action)$/,
  );
});

test('the shortcut sheet opens with ? or its button and closes with Esc', async ({ page }) => {
  await openSkirmish(page);
  const sheet = page.getByTestId('shortcut-sheet');
  await page.keyboard.press('?');
  await expect(sheet).toBeVisible();
  await expect(sheet).toContainText('Undo');
  await page.keyboard.press('Escape');
  await expect(sheet).toHaveCount(0);

  await page.getByTestId('open-shortcuts').click();
  await expect(sheet).toBeVisible();
  await page.getByRole('button', { name: 'Close' }).click();
  await expect(sheet).toHaveCount(0);
});
