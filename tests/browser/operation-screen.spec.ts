// Two linked battles played through on their own screen over the real Worker (#241): briefing,
// first battle, the break in which whole squads are posted, second battle, report and restart.
import { expect, test, type Page } from '@playwright/test';
import type { Viewer, WorkerCommand } from '../../apps/web/src/lib/types';
import { expectNoFramesWhilePaused, latestFrame, observeWorkers, openSkirmish } from './helpers';
import { offerOnly, offerOperation, OUTPOST, RESERVE, twoSquads } from './operation-fixture';

type Second = Extract<WorkerCommand, { type: 'startSecondBattle' }>;

async function openBriefing(page: Page) {
  await observeWorkers(page);
  await offerOperation(page, twoSquads([]));
  await openSkirmish(page);
  await page.getByTestId('map-preset').selectOption('operation:fixture');
  await expect(page.getByTestId('battle-status')).toHaveText('BRIEFING');
}

const men = (page: Page) => page.getByTestId('faction-0').locator('.roster-unit');
const sentSeconds = (page: Page) =>
  page.evaluate(() =>
    window.observedWorkers.at(-1)!.sent.filter((c) => c.type === 'startSecondBattle'),
  ) as Promise<Second[]>;

/** Fights the first battle to its end at 4×, seen as `viewer`. */
async function reachBreak(page: Page, viewer: Viewer['kind'] = 'allSeeing') {
  await openBriefing(page);
  if (viewer === 'faction') await page.getByTestId('viewer-select').selectOption('0');
  await page.getByTestId('begin-operation').click();
  await page.getByTestId('speed-4').click();
  await expect(page.getByTestId('battle-status')).toHaveText('REGROUP');
  await expect(page.getByTestId('regroup-outcome')).toBeVisible();
}

test('two linked battles from the briefing to a restart @smoke', async ({ page }) => {
  await openBriefing(page);
  await expect(page.getByTestId('operation-briefing')).toContainText('hold it again');
  await expect(men(page)).toHaveCount(8);
  await page.getByTestId('begin-operation').click();
  await page.getByTestId('speed-4').click();
  await expect(page.getByTestId('battle-status')).toHaveText('REGROUP');

  // The break: focus on its headline, no after-action dialog, and what the player needs to decide.
  const outcome = page.getByTestId('regroup-outcome');
  await expect(outcome.getByRole('heading', { name: 'You can fight on' })).toBeFocused();
  await expect(page.getByTestId('aar-modal')).toHaveCount(0);
  await expect(page.getByTestId('men-fit')).toContainText('of 8 men fit to fight');
  await expect(page.getByTestId('men-fit')).toContainText('3 fresh men');
  await expect(page.getByTestId('first-result')).toContainText(/won\. .+ after 00:\d\d/);
  await expect(page.getByTestId('time-warning')).toBeVisible();
  await expect(page.getByTestId('map-shift')).toContainText('10 m east');
  await expect(page.getByTestId('battlefield')).toHaveAttribute(
    'data-posting-areas',
    'Post;North side;Rear',
  );
  // Reinforcements fought nothing, so nothing is said of their losses.
  await expect(page.getByTestId('squad-3')).toContainText('fresh');
  await expect(page.getByTestId('losses-3')).toHaveCount(0);
  await expect(page.getByTestId('losses-1')).toBeVisible();
  await page.getByTestId('roll-1').locator('summary').click();
  await expect(page.getByTestId('roll-1').getByRole('listitem')).toHaveCount(4);

  // One squad goes to the north side, which leaves no room for another there.
  await page.getByTestId('post-1').selectOption({ label: 'North side' });
  await expect(page.getByTestId('post-2').locator('option', { hasText: 'North' })).toBeDisabled();
  await page.getByTestId('start-second').click();
  await expect(page.getByTestId('battle-status')).toHaveText('RUNNING');
  const frame = await latestFrame(page);
  const north = frame!.units.filter((u) => u.id <= 4);
  expect(north.length).toBeGreaterThan(0);
  expect(north.every((u) => u.position.y < 17)).toBe(true);

  // Both battles are in the report, and a restart brings everybody back.
  await expect(page.getByTestId('aar-modal')).toBeVisible({ timeout: 20_000 });
  await expect(page.getByTestId('summary-first')).toContainText(/after 00:\d\d/);
  await expect(page.getByTestId('summary-second')).toContainText(/after 00:\d\d/);
  await expect(page.getByTestId('summary-carried')).toContainText('of 8, with');
  await expect(page.getByTestId('summary-leaders')).toContainText('First battle:');
  await page.getByTestId('reset-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('BRIEFING');
  await expect(page.getByTestId('battle-seed')).toHaveValue('42');
  await expect(men(page)).toHaveCount(8);
  await expect(page.getByTestId('begin-operation')).toBeEnabled();
});

test('the break is worked from the keyboard, inspection included', async ({ page }) => {
  await reachBreak(page);
  await page.getByTestId('post-2').focus();
  await page.keyboard.press('End');
  await expect(page.getByTestId('post-2')).toHaveValue('2');

  const inspect = page.getByTestId('inspect-first');
  await inspect.focus();
  await page.keyboard.press('Enter');
  await expect(inspect).toHaveText(/Back to the regroup/);
  await expect(inspect).toBeFocused();
  await expect(page.getByTestId('start-second')).toBeDisabled();
  await expect(page.getByTestId('battlefield')).toHaveAttribute('data-posting-areas', '');
  await men(page).first().click();
  await expect(page.getByTestId('unit-terrain-status')).toBeVisible();

  await inspect.focus();
  await page.keyboard.press('Enter');
  await expect(inspect).toBeFocused();
  await expect(page.getByTestId('post-2')).toHaveValue('2');
  await page.getByTestId('start-second').focus();
  await page.keyboard.press('Enter');
  await expect(page.getByTestId('battle-status')).toHaveText('RUNNING');
});

test('a refused deployment keeps the choices, and only one battle starts', async ({ page }) => {
  await reachBreak(page);
  await page.getByTestId('post-1').selectOption({ label: 'Rear' });
  // The first try reaches the Worker with a man off the map.
  await page.evaluate(() => {
    const { worker } = window.observedWorkers.at(-1)!;
    const send = worker.postMessage.bind(worker);
    let spoilt = false;
    worker.postMessage = (message: WorkerCommand) => {
      if (message.type !== 'startSecondBattle' || spoilt) return send(message);
      spoilt = true;
      // A copy: the screen's own deployment must come through the refusal as it was.
      const spoiltMessage = structuredClone(message);
      spoiltMessage.deployment.units[0].position = { x: -5, y: 5 };
      send(spoiltMessage);
    };
  });
  await page.getByTestId('start-second').click();
  await expect(page.getByRole('alert')).toContainText('Soldier #1 is outside the deployment area');
  await expect(page.getByTestId('battle-status')).toHaveText('REGROUP');
  await expect(page.getByTestId('post-1')).toHaveValue('2');

  await page.getByTestId('start-second').dblclick();
  await expect(page.getByTestId('battle-status')).toHaveText('RUNNING');
  await expect(page.getByRole('alert')).toHaveCount(0);
  expect(await sentSeconds(page)).toHaveLength(2);
});

test('a battle the player ends leaves a clear ending', async ({ page }) => {
  await openBriefing(page);
  await page.getByTestId('begin-operation').click();
  await page.getByTestId('end-battle').click();
  const outcome = page.getByTestId('regroup-outcome');
  await expect(outcome.getByRole('heading', { name: 'The operation is over' })).toBeFocused();
  await expect(page.getByTestId('regroup-reason')).toContainText('You ended the first battle');
  await expect(page.getByTestId('start-second')).toHaveCount(0);
  await expect(page.getByTestId('inspect-first')).toBeEnabled();
  await page.getByTestId('restart-operation').click();
  await expect(page.getByTestId('battle-status')).toHaveText('BRIEFING');
});

test('a side is told nothing of the enemy in the break', async ({ page }) => {
  await reachBreak(page, 'faction');
  const screen = page.locator('main');
  const silent = async () => {
    await expect(page.getByTestId('aar-modal')).toHaveCount(0);
    await expect(page.locator('[data-testid^="aar-"]')).toHaveCount(0);
    await expect(page.getByTestId('faction-1')).toHaveCount(0);
    for (const secret of [RESERVE.name, 'Outpost', `#${OUTPOST}`])
      await expect(screen).not.toContainText(secret);
  };
  await silent();
  await page.getByTestId('inspect-first').click();
  await silent();
  // Looking through other eyes and back does not lose the break or open a report.
  await page.getByTestId('viewer-select').selectOption('all');
  await page.getByTestId('viewer-select').selectOption('0');
  await silent();
  await page.getByTestId('inspect-first').click();
  await expect(page.getByTestId('men-fit')).toBeVisible();
  await page.getByTestId('start-second').click();
  await expect(page.getByTestId('battle-status')).toHaveText('RUNNING');
  const [sent] = await sentSeconds(page);
  expect(sent.viewer).toEqual({ kind: 'faction', factionId: 0 });
});

test('without linked battles the map list has none', async ({ page }) => {
  await offerOnly(page, []);
  await openSkirmish(page);
  await expect(page.getByTestId('map-preset').locator('optgroup')).not.toHaveCount(0);
  await expect(page.locator('optgroup[label="Linked battles"]')).toHaveCount(0);
});

test('the enemy is not shown while the first battle gets ready', async ({ page }) => {
  // The Worker never hears of the start, so the wait for its first frame does not end.
  await page.addInitScript(() => {
    const post = Worker.prototype.postMessage;
    Worker.prototype.postMessage = function (message, ...rest) {
      if (message.type !== 'startOperation') post.call(this, message, ...(rest as []));
    };
  });
  await openBriefing(page);
  const begin = async (viewer: string) => {
    await page.getByTestId('viewer-select').selectOption(viewer);
    await page.getByTestId('begin-operation').click();
    await expect(page.getByTestId('battle-status')).toHaveText('RUNNING');
    await expectNoFramesWhilePaused(page);
    return page.getByTestId('battlefield').locator('canvas').screenshot();
  };
  const everything = await begin('all');
  await page.getByTestId('reset-battle').click();
  // The same picture for his own side would show him the enemy.
  expect((await begin('0')).equals(everything)).toBe(false);
});
