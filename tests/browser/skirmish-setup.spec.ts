// Skirmish setup: splash, Rust-validated deployment, Worker lifecycle, time limits, built-in scenarios, doctrine editing, and the selection carried into the battle.
import { test, expect } from '@playwright/test';
import {
  clickMap,
  latestFrame,
  observeWorkers,
  openDoctrineSection,
  openSkirmish,
  place,
} from './helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

test('splash exposes the supported modes and session options', async ({ page }) => {
  await page.goto('/');
  // Future modes are roadmap text, not disabled buttons (UI_IMPROVEMENTS U1).
  await expect(page.getByTestId('roadmap-modes')).toHaveText(/Campaign.*Puzzles/);
  await expect(page.getByRole('button', { name: /Campaign|Puzzles/ })).toHaveCount(0);
  await page.getByRole('button', { name: /Options/ }).click();
  await page.getByRole('checkbox', { name: 'Show' }).uncheck();
  await page.getByRole('button', { name: /Back/ }).click();
  await page.getByRole('button', { name: /Options/ }).click();
  await expect(page.getByRole('checkbox', { name: 'Show' })).not.toBeChecked();
  await page.getByRole('button', { name: 'Enter fullscreen' }).click();
  await expect.poll(() => page.evaluate(() => !!document.fullscreenElement)).toBe(true);
  await page.getByRole('button', { name: 'Exit fullscreen' }).click();
  await expect.poll(() => page.evaluate(() => !!document.fullscreenElement)).toBe(false);
});

test('setup validates walls and overlap through Rust and keeps per-soldier doctrine', async ({
  page,
}) => {
  await openSkirmish(page);
  await expect(page.getByTestId('start-battle')).toBeDisabled();
  await page.getByTestId('add-soldier-0').click();
  await page.getByTestId('choose-infantry').click();
  await clickMap(page, 62.5, 20.5);
  await expect(page.getByRole('alert')).toContainText(/open ground/);
  await clickMap(page, 10.5, 20.5);
  await expect(page.getByTestId('selected-unit')).toBeVisible();
  await page.getByTestId('engagement-distance').fill('5');
  await page.getByTestId('fallback-hp').fill('65');
  await page.getByTestId('position-preference').selectOption('cover');
  await page.getByTestId('route-preference').selectOption('protected');
  await page.getByTestId('add-soldier-1').click();
  await page.getByTestId('choose-infantry').click();
  await clickMap(page, 10.5, 20.5);
  await expect(page.getByRole('alert')).toContainText(/overlap/);
  await clickMap(page, 30.5, 20.5);
  await expect(page.getByTestId('engagement-distance')).toHaveValue('100');
  await expect(page.getByTestId('start-battle')).toBeEnabled();
  await page
    .getByTestId('faction-0')
    .getByRole('button', { name: /Infantry #1/ })
    .click();
  await expect(page.getByTestId('engagement-distance')).toHaveValue('5');
  await expect(page.getByTestId('fallback-hp')).toHaveValue('65');
  await expect(page.getByTestId('position-preference')).toHaveValue('cover');
  await expect(page.getByTestId('route-preference')).toHaveValue('protected');
});

test('leaving and reopening terminates the old Worker and starts empty', async ({ page }) => {
  await openSkirmish(page);
  await place(page, 0, 2.5, 2.5);
  await page.getByRole('button', { name: /Main menu/ }).click();
  await page.getByRole('button', { name: /01 Skirmish/ }).click();
  await expect(page.getByTestId('battle-status')).toHaveText('SETUP');
  await expect(page.getByTestId('faction-0')).toContainText('0 / 100');
  expect(
    await page.evaluate(() => window.observedWorkers.map((worker) => worker.terminated)),
  ).toEqual([true, false]);
});

test('WASM initialization failure is visible and retry recovers', async ({ page }) => {
  await page.route('**/*.wasm', (route) => route.abort());
  await page.goto('/');
  await page.getByRole('button', { name: /01 Skirmish/ }).click();
  await expect(page.getByRole('alert')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Retry' })).toBeVisible();
  await page.unroute('**/*.wasm');
  await page.getByRole('button', { name: 'Retry' }).click();
  await expect(page.getByTestId('battle-status')).toHaveText('SETUP');
});

test('time limit defaults to 10 minutes, supports no time limit, and End battle reports stopped draw', async ({
  page,
}) => {
  await openSkirmish(page);
  await expect(page.getByTestId('time-limit-minutes')).toHaveValue('10');
  await expect(page.getByTestId('no-time-limit')).not.toBeChecked();
  await expect(page.getByTestId('battle-clock')).toContainText('10:00');

  await page.getByTestId('no-time-limit').check();
  await expect(page.getByTestId('time-limit-minutes')).toBeDisabled();
  await expect(page.getByTestId('battle-clock')).toContainText('NO LIMIT');

  // Place opposing soldiers at opposite corners of the 128 x 80 m map so Pause always lands before
  // any casualty on slower CI runners (at 31 m the duel can end in ~1.4 s of battle time).
  await place(page, 0, 2.5, 2.5);
  await place(page, 1, 125.5, 77.5);
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('RUNNING');
  const startScenario = await page.evaluate(() => {
    const msg = window.observedWorkers.at(-1)!.sent.find((m) => m.type === 'start');
    return msg?.type === 'start' ? msg.scenario : null;
  });
  expect(startScenario?.timeLimit).toBeNull();

  await expect.poll(async () => (await latestFrame(page))?.tick ?? 0).toBeGreaterThan(2);
  await page.getByTestId('pause-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('PAUSED');
  await page.getByTestId('end-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('FINISHED');
  await expect(page.getByText('AFTER ACTION REPORT')).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Draw', exact: true })).toBeVisible();
  await expect(page.getByText(/Battle ended early/)).toBeVisible();
  await expect(page.getByText(/1 survivors \/ 0 casualties/).first()).toBeVisible();
  await page.getByTestId('reset-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('SETUP');
  await expect(page.getByTestId('no-time-limit')).toBeChecked();
});

test(
  'the built-in 1914 scenario loads in Skirmish and opens as an unsaved Map Maker copy',
  { tag: '@smoke' },
  async ({ page }) => {
    await openSkirmish(page);
    await page.getByTestId('map-preset').selectOption('scenario:bois-le-comte-1914');
    await expect(page.getByTestId('faction-0')).toContainText('Republic of France');
    await expect(page.getByTestId('faction-1')).toContainText('German Empire');
    await expect(page.getByTestId('start-battle')).toBeEnabled();
    await page.getByTestId('open-in-maker').click();
    await expect(page.getByLabel('Name', { exact: true })).toHaveValue(
      'Bois-le-Comte, 22 August 1914',
    );
    await expect(page.getByLabel('Width', { exact: true })).toHaveValue('384');
    await expect(page.getByLabel('Faction 0 name')).toHaveValue('Republic of France');
    // An unsaved copy: nothing was written to the browser library.
    await expect(page.locator('.library-item strong', { hasText: 'Bois-le-Comte' })).toHaveCount(0);
  },
);

test('applying a catalog doctrine preset updates squad controls and starts in real WASM', async ({
  page,
}) => {
  await openSkirmish(page);
  await place(page, 0, 20.5, 40.5);
  await place(page, 1, 100.5, 40.5);
  await page.getByTestId('faction-0').locator('.roster-unit').first().click();
  await expect(page.getByTestId('doctrine-preset')).toBeVisible();
  await page.getByTestId('doctrine-preset').selectOption('1914-close-order');
  await page.getByTestId('apply-doctrine-preset').click();

  await openDoctrineSection(page, 'formation');
  await openDoctrineSection(page, 'fire');
  await expect(page.getByTestId('formation')).toHaveValue('line');
  await expect(page.getByTestId('formation-over-cover')).toBeChecked();
  await expect(page.getByTestId('fire-discipline')).toHaveValue('volley');
  await expect(page.getByTestId('initiative')).toHaveValue('low');
  await expect(page.getByTestId('charge-distance')).toHaveValue('70');

  await expect(page.getByTestId('start-battle')).toBeEnabled();
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('battle-clock')).toContainText('LIVE VIEW');
  await expect.poll(async () => (await latestFrame(page))?.elapsed ?? 0).toBeGreaterThan(0.5);
});

test('fire posture and fire between rushes doctrine edit, show provenance, and start in real WASM', async ({
  page,
}) => {
  await openSkirmish(page);
  await place(page, 0, 20.5, 40.5);
  await place(page, 1, 100.5, 40.5);
  await page.getByTestId('faction-0').locator('.roster-unit').first().click();
  await openDoctrineSection(page, 'fire');
  await expect(page.getByTestId('fire-posture')).toHaveValue('auto');
  await expect(page.getByTestId('fire-while-rushing')).toBeChecked();
  await expect(page.getByTestId('reset-fireWhileRushing')).toHaveCount(0);

  await page.getByTestId('fire-posture').selectOption('kneeling');
  await page.getByTestId('fire-while-rushing').uncheck();
  await expect(page.getByTestId('fire-posture')).toHaveValue('kneeling');
  await expect(page.getByTestId('fire-while-rushing')).not.toBeChecked();
  await expect(page.getByTestId('reset-fireWhileRushing')).toBeVisible();

  await page.getByTestId('reset-fireWhileRushing').click();
  await expect(page.getByTestId('fire-while-rushing')).toBeChecked();
  await page.getByTestId('fire-while-rushing').uncheck();

  await expect(page.getByTestId('start-battle')).toBeEnabled();
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('battle-clock')).toContainText('LIVE VIEW');
  await expect.poll(async () => (await latestFrame(page))?.elapsed ?? 0).toBeGreaterThan(0.5);
});

test('a soldier selected in setup stays selected and inspected when the battle starts', async ({
  page,
}) => {
  await openSkirmish(page);
  await place(page, 0, 3.5, 2.5);
  await place(page, 1, 43.5, 2.5);
  const first = page.getByTestId('faction-0').getByRole('button', { name: /Infantry #1/ });
  await first.click();
  await expect(page.getByTestId('engagement-distance')).toBeVisible();
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('RUNNING');
  await expect(first).toHaveClass(/\bactive\b/);
  // The setup editor gives way to his live status, built from the Worker's inspection replies.
  await expect(page.getByTestId('unit-behavior')).toContainText('Status:');
  await expect(page.getByTestId('unit-terrain-status')).toBeVisible();
  await expect(page.getByTestId('inventory-items')).toContainText('Rifle rounds:');
});
