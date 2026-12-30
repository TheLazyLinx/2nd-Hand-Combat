// What the player may change in Skirmish's linked battles over the real Worker (#242 part 1): the
// plan, the starting posts and the doctrine of his men, and whom he watches. Nothing else.
import { expect, test, type Page } from '@playwright/test';
import type { OperationPlan, OperationSetup, WorkerCommand } from '../../apps/web/src/lib/types';
import { observeWorkers, openSkirmish } from './helpers';
import {
  lostSquad,
  offerOperation,
  pauseBattle,
  reachBreak,
  withChoices,
} from './operation-fixture';

type Sent<T extends WorkerCommand['type']> = Extract<WorkerCommand, { type: T }>;

/** The last command of `type` the page sent. */
const lastSent = <T extends WorkerCommand['type']>(page: Page, type: T) =>
  page.evaluate(
    (wanted) =>
      window.observedWorkers
        .at(-1)!
        .sent.filter((c) => c.type === wanted)
        .at(-1),
    type,
  ) as Promise<Sent<T>>;

async function openBriefing(
  page: Page,
  setup: OperationSetup,
  plans: OperationPlan[] = [],
  secondPlans: OperationPlan[] = [],
) {
  await observeWorkers(page);
  await offerOperation(page, setup, plans, secondPlans);
  await openSkirmish(page);
  await page.getByTestId('map-preset').selectOption('operation:fixture');
  await expect(page.getByTestId('battle-status')).toHaveText('BRIEFING');
}

async function fightFirst(page: Page) {
  await page.getByTestId('begin-operation').click();
  await reachBreak(page);
}

const status = (page: Page) => page.getByTestId('battle-status');

test('plan, posts and doctrine are the player’s to set, each for its battle @smoke', async ({
  page,
}) => {
  const { setup, plans } = withChoices([]);
  await openBriefing(page, setup, plans);

  // The author's first plan is the default. The other one can be tried and taken back.
  await expect(page.getByTestId('plan-0')).toBeChecked();
  await page.getByTestId('plan-1').check();
  await page.getByTestId('plan-0').check();
  await page.getByTestId('plan-1').check();
  // One squad starts further north under a doctrine of its own, and the side gets one too.
  await page.getByTestId('roster-squad-1').click();
  await page.getByTestId('post-1').selectOption({ label: 'North start' });
  await page.getByTestId('operation-charge-distance').fill('12');
  await page.getByTestId('faction-doctrine-button-0').click();
  await page.getByTestId('operation-engagement-distance').fill('80');
  await fightFirst(page);

  const begun = (await lastSent(page, 'startOperation')).operation;
  const squad = (id: number) => begun.first.groups.find((g) => g.id === id)!;
  expect(squad(1).standingPlan).toEqual(plans[1].squads[0].plan);
  expect(squad(2).standingPlan).toBeUndefined();
  expect(squad(1).doctrine).toEqual({ chargeDistance: 12 });
  expect(begun.first.factions[0].doctrine.engagementDistance).toBe(80);
  const north = begun.first.units.filter((u) => u.group === 1).map((u) => u.position.y);
  expect(north).toEqual([3.5, 5.5, 7.5, 9.5]);
  expect(begun.second).toEqual({ ...setup.second, factions: begun.second.factions });

  // The break starts from the doctrine they fought under, but for the defence's own task.
  await page.getByTestId('doctrine-side').click();
  await expect(page.getByTestId('operation-engagement-distance')).toHaveValue('80');
  await page.getByTestId('operation-mission').selectOption('hold');
  await expect(page.getByTestId('task-side')).toContainText('hold their position');
  await page.getByTestId('doctrine-2').click();
  await page.getByTestId('operation-charge-distance').fill('25');
  await expect(page.getByTestId('task-2')).toContainText('charge within 25 m');
  await page.getByTestId('post-2').selectOption({ label: 'Rear' });
  await page.getByTestId('start-second').click();
  await expect(status(page)).toHaveText('RUNNING');
  // Back to 1×, so that the next attempt is not over before the page is looked at.
  await page.keyboard.press('Shift+Digit2');
  const { deployment } = await lastSent(page, 'startSecondBattle');
  expect(deployment.doctrine).toMatchObject({ engagementDistance: 80, mission: 'hold' });
  expect(deployment.groups.find((g) => g.id === 2)!.doctrine).toMatchObject({ chargeDistance: 25 });

  // None of that reaches the assault when he tries again. What he chose for it is still there.
  await expect(page.getByTestId('aar-modal')).toBeVisible({ timeout: 20_000 });
  await page.getByTestId('reset-battle').click();
  await expect(status(page)).toHaveText('BRIEFING');
  await expect(page.getByTestId('plan-1')).toBeChecked();
  await page.getByTestId('begin-operation').click();
  await expect(status(page)).toHaveText('RUNNING');
  expect((await lastSent(page, 'startOperation')).operation).toEqual(begun);
});

test('the plan for the second battle is chosen in the break', async ({ page }) => {
  const { setup, plans } = withChoices([]);
  // The author has orders for 2e section in the second battle, which neither plan mentions.
  const authored = plans[1].squads[0].plan;
  setup.second.groups.find((g) => g.id === 2)!.standingPlan = authored;
  await openBriefing(page, setup, [], plans);
  await expect(page.getByTestId('operation-plans')).toHaveCount(0);
  await fightFirst(page);
  await expect(page.getByTestId('operation-plans')).toContainText('Plan for the second battle');
  await expect(page.getByTestId('plan-0')).toBeChecked();
  await page.getByTestId('plan-1').check();
  await page.getByTestId('start-second').click();
  await expect(status(page)).toHaveText('RUNNING');
  await page.keyboard.press('Shift+Digit2');
  const { deployment } = await lastSent(page, 'startSecondBattle');
  const orders = (id: number) => deployment.groups.find((g) => g.id === id)!.standingPlan;
  expect(orders(1)).toEqual(plans[1].squads[0].plan);
  expect(orders(2)).toEqual(authored);
  expect(orders(3)).toBeFalsy();

  // The next attempt starts from the author's choice.
  await expect(page.getByTestId('aar-modal')).toBeVisible({ timeout: 20_000 });
  await page.getByTestId('reset-battle').click();
  await fightFirst(page);
  await expect(page.getByTestId('plan-0')).toBeChecked();
});

test('a watched squad with nobody left gives way to its side', async ({ page }) => {
  await openBriefing(page, lostSquad([]));
  const viewer = page.getByTestId('viewer-select');
  // His own squads are offered, and none of the enemy's.
  await expect(viewer.locator('optgroup option')).toHaveText(['1re section', '2e section']);
  await viewer.selectOption({ label: '2e section' });
  await fightFirst(page);
  await expect(page.getByTestId('spent-2')).toBeVisible();
  await expect(page.getByTestId('lost-view')).toContainText('2e section has nobody left');
  await expect(viewer).toHaveValue('0');
  await expect(viewer.locator('optgroup option')).toHaveText(['1re section']);
  await page.getByTestId('start-second').click();
  await expect(status(page)).toHaveText('RUNNING');
  const { viewer: watched } = await lastSent(page, 'startSecondBattle');
  expect(watched).toEqual({ kind: 'faction', factionId: 0 });
  // The reinforcements can be watched from now on.
  await expect(viewer.locator('optgroup option')).toHaveText(['1re section', 'Renfort']);
});

test('leaving in the break ends the attempt, and the briefing opens afresh', async ({ page }) => {
  const { setup, plans } = withChoices([]);
  await openBriefing(page, setup, plans);
  await page.getByTestId('plan-1').check();
  await fightFirst(page);
  await page.getByRole('button', { name: /Main menu/ }).click();
  await page.getByRole('button', { name: /01 Skirmish/ }).click();
  await page.getByTestId('map-preset').selectOption('operation:fixture');
  await expect(status(page)).toHaveText('BRIEFING');
  await expect(page.getByTestId('plan-0')).toBeChecked();
  await expect(page.getByTestId('faction-0').locator('.roster-unit')).toHaveCount(8);
});

test('the player gives no orders and changes nobody’s kit', async ({ page }) => {
  const { setup, plans } = withChoices([]);
  await openBriefing(page, setup, plans);
  const workshop = page
    .locator('main')
    .getByRole('button', { name: /remove|delete|disband|clear|form squad|join|order/i });
  // His own choices can be undone while he prepares, but not once the battle is under way.
  const history = page.locator('main').getByRole('button', { name: /undo|redo/i });
  await page.getByTestId('roster-squad-1').click();
  await expect(page.getByTestId('prepare-pane')).toBeVisible();
  await expect(workshop.or(page.getByTestId('time-limit-minutes'))).toHaveCount(0);
  await page.getByTestId('viewer-select').selectOption({ label: '1re section' });
  await page.getByTestId('begin-operation').click();
  await pauseBattle(page);
  // Under way, the squads can be looked at and no more.
  await page.getByTestId('roster-squad-1').click();
  await expect(page.getByTestId('prepare-pane')).toHaveCount(0);
  await expect(page.getByTestId('operation-plans')).toHaveCount(0);
  await expect(workshop.or(history)).toHaveCount(0);
  await reachBreak(page);
  await expect(page.getByTestId('lost-view')).toHaveCount(0);
  await page.getByTestId('doctrine-1').click();
  await expect(workshop.or(page.getByTestId('time-limit-minutes'))).toHaveCount(0);
  await page.getByTestId('start-second').click();
  await expect(status(page)).toHaveText('RUNNING');
  await expect(page.getByTestId('viewer-select')).toHaveValue('squad:1');
  await expect(page.getByTestId('prepare-pane')).toHaveCount(0);
  const kinds = await page.evaluate(() => window.observedWorkers.at(-1)!.sent.map((c) => c.type));
  expect(kinds).not.toContain('issueOrder');
});
