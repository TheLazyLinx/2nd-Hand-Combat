// The built-in linked battles in the other order, *The counterattack* (#272): hold, then attack.
import { expect, test, type Page } from '@playwright/test';
import type { WorkerCommand } from '../../apps/web/src/lib/types';
import { clickMap, latestFrame, observeWorkers, openSkirmish } from './helpers';

const OPERATION = 'operation:counterattack-1914';
const AREAS = 'Left;Centre;Right';

type Sent<T extends WorkerCommand['type']> = Extract<WorkerCommand, { type: T }>;

/** The first command of `type` the page sent. */
const sent = <T extends WorkerCommand['type']>(page: Page, type: T) =>
  page.evaluate(
    (wanted) => window.observedWorkers.at(-1)!.sent.find((c) => c.type === wanted),
    type,
  ) as Promise<Sent<T>>;

/** The break after the cottages were held: what comes next is his own attack. */
async function expectBreakBeforeAttack(page: Page) {
  await expect(page.getByTestId('battlefield')).toHaveAttribute('data-posting-areas', AREAS);
  await expect(page.getByTestId('break-length')).toContainText('your squads form up to attack');
  await expect(page.getByTestId('next-to-take')).toContainText('The wood behind the ridge');
  await expect(page.getByTestId('men-fit')).toContainText('15 fresh men joining them');
}

test('the men of Officer Mode wait for orders in both battles', async ({ page }) => {
  await observeWorkers(page);
  await page.goto('/');
  await page.getByTestId('open-officer-mode').click();
  await page.getByTestId('officer-scenario-select').selectOption(OPERATION);
  await expect(page.getByTestId('operation-briefing')).toContainText('take the wood');
  await page.getByTestId('begin-operation').click();
  await expect(page.getByTestId('officer-battle-status')).toHaveText('RUNNING');
  const { operation } = await sent(page, 'startOperation');
  for (const battle of [operation.first, operation.second]) {
    expect(battle.groups.filter((g) => g.faction === 0 && g.standingPlan)).toEqual([]);
    expect(battle.factions.find((f) => f.id === 0)!.doctrine.mission).toBe('hold');
  }
  // The enemy keeps his plan.
  expect(operation.first.groups.some((g) => g.faction === 1 && g.standingPlan)).toBe(true);
});

test('the cottages are held and the wood attacked in Skirmish @stress', async ({ page }) => {
  test.setTimeout(400_000);
  const status = page.getByTestId('battle-status');
  await openSkirmish(page);
  await page.getByTestId('map-preset').selectOption(OPERATION);
  await expect(status).toHaveText('BRIEFING');
  await page.getByTestId('begin-operation').click();
  await page.getByTestId('speed-4').click();
  await expect(status).toHaveText('REGROUP', { timeout: 180_000 });
  await expectBreakBeforeAttack(page);
  await page.getByTestId('plan-1').check();
  await page.getByTestId('start-second').click();
  await expect(status).toHaveText('RUNNING');
  await expect(page.getByTestId('aar-modal')).toBeVisible({ timeout: 200_000 });
  await expect(page.getByTestId('summary-second')).toBeVisible();
});

test('the player orders the attack himself in Officer Mode @stress', async ({ page }) => {
  test.setTimeout(300_000);
  const status = page.getByTestId('officer-battle-status');
  await observeWorkers(page);
  await page.goto('/');
  await page.getByTestId('open-officer-mode').click();
  await page.getByTestId('officer-scenario-select').selectOption(OPERATION);
  await page.getByTestId('begin-operation').click();
  await expect(status).toHaveText('RUNNING');
  await page.keyboard.press('Shift+Digit4');
  await expect(status).toHaveText('REGROUP', { timeout: 180_000 });
  await expectBreakBeforeAttack(page);
  await expect(page.getByTestId('operation-plans')).toHaveCount(0);
  await page.getByTestId('start-second').click();
  await expect(status).toHaveText('RUNNING');
  await expect.poll(async () => (await latestFrame(page))?.officer?.activeCommanderId).toBeTruthy();
  await page.keyboard.press('Digit4');
  await clickMap(page, 140, 118);
  await expect(page.getByTestId('officer-order-notice')).toContainText('dispatched');
  await page.getByTestId('end-battle').click();
  await expect(page.getByTestId('summary-second')).toBeVisible();
});
