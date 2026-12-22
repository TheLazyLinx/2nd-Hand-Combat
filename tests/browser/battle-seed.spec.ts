// The battle seed on the Skirmish and Officer Mode setup screens (#142): it starts as authored, is
// kept from battle to battle until the player changes it, and is what the battle runs on.
import { expect, test, type Page } from '@playwright/test';
import { MAX_SEED, newSeed, parseSeed } from '../../apps/web/src/lib/seed';
import { observeWorkers, openSkirmish } from './helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

/** The seed Bois-le-Comte is authored with. */
const AUTHORED = '22';

const seedField = (page: Page) => page.getByTestId('battle-seed');

/** The seed of the last battle sent to the Worker. */
const startedSeed = (page: Page) =>
  page.evaluate(() => {
    const start = window.observedWorkers.at(-1)!.sent.findLast((m) => m.type === 'start');
    return start?.type === 'start' ? start.scenario.seed : null;
  });

test('a seed is a whole number that fits, and a new one is never the same', () => {
  expect(['0', '1914', String(MAX_SEED)].map(parseSeed)).toEqual([0, 1914, MAX_SEED]);
  expect(['', ' ', '-1', '1.5', 'abc', String(MAX_SEED + 1)].map(parseSeed)).toEqual(
    Array(6).fill(null),
  );
  for (let i = 0; i < 50; i++) {
    const next = newSeed(1914);
    expect(next).not.toBe(1914);
    expect(parseSeed(String(next))).toBe(next);
  }
});

test('Skirmish runs on the chosen seed, names it in the report and keeps it after a reset', async ({
  page,
}) => {
  await openSkirmish(page);
  await page.getByTestId('map-preset').selectOption('scenario:bois-le-comte-1914');
  await expect(seedField(page)).toHaveValue(AUTHORED);
  await page.getByTestId('new-seed').click();
  await expect(seedField(page)).not.toHaveValue(AUTHORED);
  await page.getByTestId('undo-setup').click();
  await expect(seedField(page)).toHaveValue(AUTHORED);

  await seedField(page).fill('4711');
  await seedField(page).press('Enter');
  await seedField(page).fill('-3');
  await seedField(page).press('Enter');
  await expect(page.getByRole('alert')).toContainText('Seed must be a whole number');
  await expect(seedField(page)).toHaveValue('4711');

  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('RUNNING');
  await expect(seedField(page)).toBeDisabled();
  expect(await startedSeed(page)).toBe(4711);
  await page.getByRole('button', { name: 'End battle' }).click();
  await expect(page.getByTestId('result-seed')).toContainText('Seed 4711.');
  await page.getByTestId('reset-battle').first().click();
  await expect(seedField(page)).toHaveValue('4711');
  await expect(seedField(page)).toBeEnabled();
});

test('Officer Mode runs on the chosen seed and keeps it through a change of side', async ({
  page,
}) => {
  await page.goto('/');
  await page.getByTestId('open-officer-mode').click();
  await expect(seedField(page)).toHaveValue(AUTHORED);
  await seedField(page).fill('4711');
  await seedField(page).press('Enter');
  await page.getByTestId('officer-faction-select').selectOption('1');
  await expect(seedField(page)).toHaveValue('4711');
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('officer-battle-status')).toHaveText('RUNNING');
  expect(await startedSeed(page)).toBe(4711);
  await page.getByTestId('reset-battle').click();
  await expect(seedField(page)).toHaveValue('4711');
});
