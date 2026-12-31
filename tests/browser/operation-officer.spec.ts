// Two linked battles under the player's own command over the real Worker (#242 part 2): his officer
// is chosen in the briefing, gives orders in both battles, and may be succeeded in between.
import { expect, test, type Page } from '@playwright/test';
import type { OperationSetup, WorkerCommand } from '../../apps/web/src/lib/types';
import { clickMap, latestFrame, observeWorkers } from './helpers';
import {
  lostSquad,
  offerOperation,
  OUTPOST,
  pauseBattle,
  reachBreak,
  RESERVE,
  withChoices,
} from './operation-fixture';
import { commandAndMen, handover, showEvents } from './officer-log-fixture';

type Sent<T extends WorkerCommand['type']> = Extract<WorkerCommand, { type: T }>;

/** The commands of `type` the page sent, in order. */
const sent = <T extends WorkerCommand['type']>(page: Page, type: T) =>
  page.evaluate(
    (wanted) => window.observedWorkers.at(-1)!.sent.filter((c) => c.type === wanted),
    type,
  ) as Promise<Sent<T>[]>;

/** Whether the newest frame shows everything. */
const seesAll = (page: Page) =>
  page.evaluate(() => {
    const frame = window.observedWorkers
      .at(-1)!
      .received.findLast((m) => m.type === 'compactSnapshot');
    return frame?.type === 'compactSnapshot' && frame.viewerIsAllSeeing;
  });

/** Waits until `id` commands and can give orders. */
const commands = (page: Page, id: number) =>
  expect.poll(async () => (await latestFrame(page))?.officer?.activeCommanderId).toBe(id);

const status = (page: Page) => page.getByTestId('officer-battle-status');

/** A ridge hides the Germans, who stay behind it, so the second battle lasts until it is ended. */
function apart(setup: OperationSetup): OperationSetup {
  const { first, second, mapShift } = setup;
  for (const { groups, map } of [first, second]) {
    for (const group of groups) group.doctrine = { mission: 'hold' };
    // The second map shows the same ground, `mapShift` metres further west on it.
    const x = map === first.map ? 80 : 80 - mapShift;
    for (let y = 0; y <= map.height; y++) map.elevations[y * (map.width + 1) + x] = 20;
  }
  second.timeLimit = 600;
  second.objectiveZones[0].holdSeconds = 600;
  return setup;
}

/** `withChoices` in which the first battle too is quiet: it runs its ten seconds and is won by holding. */
function quiet(): OperationSetup {
  const { setup } = withChoices([]);
  setup.first.units.find((u) => u.id === OUTPOST)!.position = { x: 110.5, y: 5.5 };
  return apart(setup);
}

async function openBriefing(page: Page, setup: OperationSetup, plans = withChoices([]).plans) {
  await observeWorkers(page);
  await offerOperation(page, setup, plans);
  await page.goto('/');
  await page.getByTestId('open-officer-mode').click();
  await page.getByTestId('officer-scenario-select').selectOption('operation:fixture');
  await expect(page.getByTestId('operation-briefing')).toContainText('hold it again');
  await expect(status(page)).toHaveText('BRIEFING');
}

test('the player commands both battles, and a restart starts afresh @smoke', async ({ page }) => {
  test.setTimeout(80_000);
  await openBriefing(page, quiet());
  // There is no plan to choose: the men wait for his word.
  await expect(page.getByTestId('operation-plans')).toHaveCount(0);
  await page.getByTestId('officer-experience-select').selectOption('veteran');
  await page.getByTestId('begin-operation').click();
  await expect(status(page)).toHaveText('RUNNING');
  const [begun] = await sent(page, 'startOperation');
  const { first } = begun.operation;
  expect(first.officerMode).toEqual({
    playerFaction: 0,
    commanderUnitId: 1,
    allowAllSeeingViewer: false,
  });
  expect(first.units.find((u) => u.id === 1)!.officerExperience).toBe('veteran');
  expect(first.factions.map((f) => f.doctrine.mission === 'hold')[0]).toBe(true);
  expect(first.groups.filter((g) => g.faction === 0 && g.standingPlan)).toEqual([]);

  await pauseBattle(page);
  // An order goes out, and he has the next one in hand when the battle ends.
  await commands(page, 1);
  await page.keyboard.press('Digit4');
  await clickMap(page, 24, 30);
  await expect(page.getByTestId('officer-order-notice')).toContainText('dispatched');
  await page.keyboard.press('Digit3');
  await reachBreak(page);
  await expect(page.getByTestId('officer-order-notice')).toHaveCount(0);
  await expect(page.getByTestId('regroup-commander')).toContainText('still command as soldier #1');
  await expect(page.getByTestId('battlefield')).toHaveAttribute(
    'data-posting-areas',
    'Post;North side;Rear',
  );

  await page.getByTestId('post-2').selectOption({ label: 'Rear' });
  await page.getByTestId('doctrine-2').click();
  await page.getByTestId('operation-charge-distance').fill('25');
  await page.getByTestId('start-second').click();
  await expect(status(page)).toHaveText('RUNNING');
  const [second] = await sent(page, 'startSecondBattle');
  expect(second.viewer).toBeUndefined();
  expect(second.deployment.groups.find((g) => g.id === 2)!.doctrine).toMatchObject({
    chargeDistance: 25,
  });
  // The tool he held is put away, so a stray click orders nobody about; and he can order again.
  await commands(page, 1);
  await clickMap(page, 60, 50);
  expect(await sent(page, 'issueOrder')).toHaveLength(1);
  await expect(page.getByTestId('officer-target-select')).toHaveValue('none');
  await expect(page.getByTestId('order-hold-point')).toBeDisabled();
  await page.getByTestId('squad-strip-1').click();
  await page.keyboard.press('Digit4');
  await clickMap(page, 24, 30);
  await expect(page.getByTestId('officer-order-notice')).toContainText('dispatched');
  const dispatched = await sent(page, 'issueOrder');
  expect(dispatched).toHaveLength(2);
  expect(dispatched[1].order.target).toEqual({ kind: 'group', groupId: 1 });

  await page.getByTestId('end-battle').click();
  await expect(page.getByTestId('aar-modal')).toBeVisible();
  await expect(page.getByTestId('summary-second')).toBeVisible();
  await page.getByTestId('reset-battle').click();
  await expect(status(page)).toHaveText('BRIEFING');
  await expect(page.getByTestId('officer-experience-select')).toHaveValue('veteran');
  await page.getByTestId('begin-operation').click();
  await expect(status(page)).toHaveText('RUNNING');
  // What he changed in the break is not in the assault he tries again.
  expect((await sent(page, 'startOperation')).at(-1)!.operation).toEqual(begun.operation);
});

test('whoever took over commands the second battle', async ({ page }) => {
  await openBriefing(page, apart(lostSquad([])), []);
  // He stands alone among the Germans and does not come through.
  await page.getByTestId('officer-commander-select').selectOption('8');
  await page.getByTestId('begin-operation').click();
  await reachBreak(page);
  const words = page.getByTestId('regroup-commander');
  await expect(words).toContainText('Command has passed to soldier #1 of 1re section');
  await page.getByTestId('start-second').click();
  await expect(status(page)).toHaveText('RUNNING');
  await commands(page, 1);
  await page.keyboard.press('Digit4');
  await clickMap(page, 24, 30);
  await expect(page.getByTestId('officer-order-notice')).toContainText('dispatched');
});

test('he learns nothing of the enemy in the break unless he allowed it', async ({ page }) => {
  await openBriefing(page, quiet());
  await page.getByTestId('begin-operation').click();
  await reachBreak(page);
  await expect(page.getByTestId('officer-viewer-select')).toHaveCount(0);
  const told = await page.evaluate(() =>
    JSON.stringify(
      window.observedWorkers.at(-1)!.received.filter((m) => m.type === 'regroupReport'),
    ),
  );
  expect(told).toContain('"mapShift":10');
  for (const secret of [RESERVE.name, ...RESERVE.men, OUTPOST])
    expect(told).not.toContain(String(secret));
  await expect(page.locator('main')).not.toContainText(RESERVE.name);

  await page.getByTestId('restart-operation').click();
  await page.getByTestId('officer-allow-all-seeing').check();
  await page.getByTestId('begin-operation').click();
  await page.getByTestId('officer-viewer-select').selectOption('allSeeing');
  await expect.poll(() => seesAll(page)).toBe(true);
  await reachBreak(page);
  // Each battle opens on what his officer knows.
  await page.getByTestId('start-second').click();
  await expect(status(page)).toHaveText('RUNNING');
  await expect(page.getByTestId('officer-viewer-select')).toHaveValue('commander');
  await expect.poll(() => seesAll(page)).toBe(false);
});

test('a lost battle or a stop ends it, and leaving forgets it', async ({ page }) => {
  await openBriefing(page, quiet());
  await page.getByTestId('begin-operation').click();
  await pauseBattle(page);
  await page.getByTestId('end-battle').click();
  await expect(page.getByTestId('regroup-outcome')).toContainText('The operation is over');
  await expect(page.getByTestId('regroup-commander')).toHaveCount(0);
  await expect(page.getByTestId('start-second')).toHaveCount(0);
  // The field of the battle he ended can still be looked at.
  await page.getByTestId('inspect-first').click();
  await clickMap(page, 20.5, 26.5);
  await expect(page.getByTestId('dock-tab-inspect')).toHaveAttribute('aria-selected', 'true');
  await expect(page.getByTestId('inspect-empty')).toHaveCount(0);

  await page.getByRole('button', { name: /Main menu/ }).click();
  await page.getByTestId('open-officer-mode').click();
  // An ordinary scenario opens, and no operation starts by itself.
  await expect(page.getByTestId('officer-scenario-select')).toHaveValue(/^scenario:/, {
    timeout: 20_000,
  });
  expect(await sent(page, 'startOperation')).toHaveLength(0);
});

test('the log of the second battle keeps its changes of commander and squads that gave up', async ({
  page,
}) => {
  test.setTimeout(80_000);
  await openBriefing(page, quiet());
  await page.getByTestId('begin-operation').click();
  await reachBreak(page);
  await page.getByTestId('start-second').click();
  await expect(status(page)).toHaveText('RUNNING');
  await commands(page, 1);
  await page.keyboard.press('Space');
  await expect(status(page)).toHaveText('PAUSED');

  const { commander, men } = await commandAndMen(page);
  const [a, b] = men;
  await showEvents(
    page,
    400,
    [handover(200, commander, a), handover(300, a, b)],
    [{ tick: 250, groupId: 2, kind: 'surrendered' }],
  );
  await page.getByTestId('dock-tab-events').click();
  await expect(page.getByTestId('officer-event-line')).toHaveText([
    new RegExp(`^00:15 Command passed from .* #${a} to .* #${b}$`),
    '00:12 2e section surrendered',
    new RegExp(`^00:10 Command passed from .* #${commander} to .* #${a}$`),
  ]);
});
