// Officer Mode set-up, multi-squad orders and failures over the real Worker/WASM path: extra
// squads dropped on reset, scenario and side changes (#92), a plan sent to every selected squad
// with refusals named (#96), the scenario's All-seeing default (#97), the real reason Start is
// disabled (#104), and a fatal simulation error against a refused command (#80).
import { expect, test, type Page } from '@playwright/test';
import { describeRefusals } from '../../apps/web/src/lib/order-dispatch';
import type { OrderInput } from '../../apps/web/src/lib/types';
import { clickMap, observeWorkers } from './helpers';
import { fixture, importFile, openMaker } from './library-helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

const status = (page: Page) => page.getByTestId('officer-battle-status');

async function openOfficerMode(page: Page) {
  await page.goto('/');
  await page.getByTestId('open-officer-mode').click();
  await expect(status(page)).toHaveText('BRIEFING');
}

/** Starts the chosen scenario, pauses it and returns the squads in strip order. */
async function startPaused(page: Page): Promise<number[]> {
  await page.getByTestId('start-battle').click();
  await expect(status(page)).toHaveText('RUNNING');
  await page.getByTestId('pause-battle').click();
  await expect(page.locator('[data-testid^="squad-strip-state-"]').first()).toBeVisible();
  return page
    .locator('[data-testid^="squad-strip-order-"]')
    .evaluateAll((els) =>
      els.map((el) => Number(el.getAttribute('data-testid')!.split('-').at(-1))),
    );
}

async function selectTwo(page: Page, [first, second]: number[]) {
  await page.getByTestId(`squad-strip-${first}`).click();
  await page.getByTestId(`squad-strip-${second}`).click({ modifiers: ['Shift'] });
  await expect(page.getByTestId('officer-also-ordering')).toBeVisible();
}

/** Every order sent to the current Worker. */
function sentOrders(page: Page): Promise<OrderInput[]> {
  return page.evaluate(() =>
    window.observedWorkers.at(-1)!.sent.flatMap((m) => (m.type === 'issueOrder' ? [m.order] : [])),
  );
}

/** The squad's name, as the recipient list shows it. */
async function squadName(page: Page, id: number): Promise<string> {
  const option = page.getByTestId('officer-target-select').locator(`option[value="group:${id}"]`);
  return ((await option.textContent()) ?? '').replace(/^[—\s]+/, '').trim();
}

const groupOf = (order: OrderInput) =>
  order.target.kind === 'group' ? order.target.groupId : null;

for (const change of ['reset', 'faction', 'scenario'] as const) {
  test(`extra squads are dropped after a ${change === 'reset' ? 'plain reset' : `${change} change`}`, async ({
    page,
  }) => {
    test.setTimeout(90_000);
    await openOfficerMode(page);
    await selectTwo(page, await startPaused(page));
    await page.getByTestId('reset-battle').click();
    await expect(status(page)).toHaveText('BRIEFING');
    if (change === 'faction') {
      await page.getByTestId('officer-faction-select').selectOption('1');
    } else if (change === 'scenario') {
      await page.getByTestId('officer-scenario-select').selectOption('scenario:encounter-1914');
    }

    const squads = await startPaused(page);
    await expect(page.getByTestId('officer-also-ordering')).toHaveCount(0);
    const before = (await sentOrders(page)).length;
    await page.getByTestId('order-hold-here').click();
    await expect(page.getByTestId('officer-order-notice')).toContainText('dispatched');
    const sent = (await sentOrders(page)).slice(before);
    expect(sent).toHaveLength(1);
    expect(squads).toContain(groupOf(sent[0]));
    await expect(page.getByTestId('officer-order-error')).toHaveCount(0);
  });
}

test('a plan goes to every selected squad, and a squad that would refuse it is named', async ({
  page,
}) => {
  test.setTimeout(90_000);
  await openOfficerMode(page);
  const [first, second] = await startPaused(page);
  await page.getByTestId(`squad-strip-${first}`).click();
  await expect(page.getByTestId('plan-send')).toHaveText('Send plan');
  await selectTwo(page, [first, second]);
  const send = page.getByTestId('plan-send');
  await expect(send).toHaveText('Send plan to 2 squads');

  await page.getByTestId('plan-record-main').click();
  await page.getByTestId('order-move-advance').click();
  await clickMap(page, 140, 128);
  await expect(page.getByTestId('plan-step')).toHaveCount(1);
  await expect(send).toBeEnabled();

  // A step that waits on the second squad: neither can take it, each for its own reason.
  const [nameA, nameB] = await Promise.all([first, second].map((id) => squadName(page, id)));
  const completion = page.getByTestId('plan-step-completion');
  const was = await completion.inputValue();
  await completion.selectOption('onGroupStepCompleted');
  await page.getByTestId('plan-condition-group').selectOption(String(second));
  const issues = page.getByTestId('plan-issues').locator('li');
  await expect(issues).toHaveText([
    `${nameA}: '${nameB}' has no plan to wait on.`,
    `${nameB}: A squad cannot wait on a step of its own plan.`,
  ]);
  await expect(send).toBeDisabled();

  await completion.selectOption(was);
  await expect(send).toBeEnabled();
  const before = (await sentOrders(page)).length;
  await send.click();
  await expect(page.getByTestId('plan-step')).toHaveCount(0);
  const sent = (await sentOrders(page)).slice(before);
  expect(sent.map(groupOf)).toEqual([first, second]);
  expect(sent[0].plan?.steps).toHaveLength(1);
  // The same plan, but for a place of its own beside the other squad.
  const places = sent.map(({ plan }) => {
    const [{ payload }] = plan!.steps;
    return payload.kind === 'moveAdvance' ? payload.destination : { x: NaN, y: NaN };
  });
  expect(Math.hypot(places[0].x - places[1].x, places[0].y - places[1].y)).toBeGreaterThan(5);
  const elsewhere = structuredClone(sent[0].plan!);
  Object.assign(elsewhere.steps[0].payload, { destination: places[1] });
  expect(sent[1].plan).toEqual(elsewhere);
  await expect(page.getByTestId('officer-order-error')).toHaveCount(0);
});

test("a squad's refusal stays on screen when the next squad accepts the order", async ({
  page,
}) => {
  await openOfficerMode(page);
  const [first, second] = await startPaused(page);
  await selectTwo(page, [first, second]);
  // Point the first squad's order at an enemy group, so that the real battle refuses it.
  await page.evaluate((id) => {
    const { worker, sent } = window.observedWorkers.at(-1)!;
    const start = sent.findLast((m) => m.type === 'start');
    if (start?.type !== 'start') throw new Error('No battle start was sent.');
    const { groups, officerMode } = start.scenario;
    const enemy = groups.find((g) => g.faction !== officerMode?.playerFaction)!;
    const post = worker.postMessage.bind(worker);
    worker.postMessage = (message) => {
      const target = message.type === 'issueOrder' ? message.order.target : null;
      if (target?.kind === 'group' && target.groupId === id) target.groupId = enemy.id;
      post(message);
    };
  }, first);
  await page.getByTestId('order-hold-here').click();
  await expect(page.getByTestId('officer-order-notice')).toContainText('dispatched');
  await expect(page.getByTestId('officer-order-error')).toHaveText(
    `${await squadName(page, first)}: Group order must target a friendly group.`,
  );
});

test('refusals name their squads unless every squad gives the same reason', () => {
  const a = { squad: 'A', reason: 'No room.' };
  const b = { squad: 'B', reason: 'No room.' };
  expect(describeRefusals([], 2)).toEqual([]);
  expect(describeRefusals([a], 2)).toEqual(['A: No room.']);
  expect(describeRefusals([a, b], 2)).toEqual(['No room.']);
  expect(describeRefusals([a, b], 3)).toEqual(['A: No room.', 'B: No room.']);
  expect(describeRefusals([a, { squad: 'B', reason: 'Dead.' }], 2)).toEqual([
    'A: No room.',
    'B: Dead.',
  ]);
  // Two squads may share a name; the panel keys its list by line.
  expect(describeRefusals([a, a], 3)).toEqual(['A: No room.']);
  expect(describeRefusals([{ reason: 'Dead.' }], 1)).toEqual(['Dead.']);
});

/** Imports a scenario with this Officer Mode block and opens it in Officer Mode. */
async function openSaved(page: Page, name: string, officerMode: object) {
  const document = fixture(name);
  await openMaker(page);
  await importFile(page, { ...document, scenario: { ...document.scenario, officerMode } });
  await openOfficerMode(page);
  await page.getByTestId('officer-scenario-select').selectOption({ label: name });
}

test("the All-seeing checkbox starts from the scenario's setting and stays the player's", async ({
  page,
}) => {
  await openSaved(page, 'Open book', { playerFaction: 0, allowAllSeeingViewer: true });
  const checkbox = page.getByTestId('officer-allow-all-seeing');
  await expect(checkbox).toBeChecked();
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('officer-viewer-select')).toBeVisible();

  await page.getByTestId('reset-battle').click();
  await checkbox.uncheck();
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('officer-viewer-locked')).toBeVisible();

  // A scenario without the setting starts unchecked, whatever was chosen before.
  await page.getByTestId('reset-battle').click();
  await checkbox.check();
  await page.getByTestId('officer-scenario-select').selectOption('scenario:bois-le-comte-1914');
  await expect(checkbox).not.toBeChecked();
});

test('Start names the error that blocks it', async ({ page }) => {
  await openSaved(page, 'Wrong commander', {
    playerFaction: 0,
    commanderUnitId: 2,
    allowAllSeeingViewer: false,
  });
  await expect(page.getByTestId('start-battle')).toBeDisabled();
  await expect(
    page.getByText('Officer Mode starting commander must belong to the player faction.'),
  ).toBeVisible();
  await expect(page.getByText('Place at least one soldier on each side.')).toHaveCount(0);
});

test('a refused command stays inline and the battle carries on', async ({ page }) => {
  await openOfficerMode(page);
  await page.getByTestId('start-battle').click();
  await expect(status(page)).toHaveText('RUNNING');
  await page.evaluate(() => {
    const { worker, sent } = window.observedWorkers.at(-1)!;
    const start = sent.findLast((m) => m.type === 'start');
    if (start?.type !== 'start') throw new Error('No battle start was sent.');
    const enemy = start.scenario.units.find(
      (u) => u.faction !== start.scenario.officerMode?.playerFaction,
    )!;
    worker.postMessage({
      type: 'setViewer',
      battleId: start.battleId,
      viewer: { kind: 'commander', unitId: enemy.id },
    });
  });
  await expect(page.getByTestId('officer-order-error')).toContainText('point of view');
  await expect(status(page)).toHaveText('RUNNING');
  await page.getByTestId('order-hold-here').click();
  await expect(page.getByTestId('officer-order-notice')).toContainText('dispatched');
  await expect(page.getByTestId('officer-order-error')).toHaveCount(0);
});

for (const failure of ['a simulation step throws', 'the Worker crashes'] as const) {
  test(`Officer Mode shows the error when ${failure}, and Retry recovers`, async ({ page }) => {
    await openOfficerMode(page);
    await page.getByTestId('start-battle').click();
    await expect(status(page)).toHaveText('RUNNING');
    await expect(page.locator('[data-testid^="squad-strip-state-"]').first()).toBeVisible();
    // The page receives exactly what the Worker's pump, or the browser, reports.
    await page.evaluate((crash) => {
      const { worker, sent } = window.observedWorkers.at(-1)!;
      const start = sent.findLast((m) => m.type === 'start');
      if (start?.type !== 'start') throw new Error('No battle start was sent.');
      worker.dispatchEvent(
        crash
          ? new ErrorEvent('error', { message: 'unreachable executed', cancelable: true })
          : new MessageEvent('message', {
              data: { type: 'error', battleId: start.battleId, message: 'unreachable executed' },
            }),
      );
    }, failure === 'the Worker crashes');

    await expect(status(page)).toHaveText('ERROR');
    await expect(page.getByRole('heading', { name: 'The battle stopped' })).toBeVisible();
    await expect(page.getByRole('alert').filter({ visible: true })).toHaveText(
      'unreachable executed',
    );
    await expect(page.getByTestId('start-battle')).toBeHidden();

    await page.getByRole('button', { name: 'Retry' }).click();
    await expect(status(page)).toHaveText('BRIEFING');
    await expect(page.getByTestId('officer-order-error')).toHaveCount(0);
    await page.getByTestId('start-battle').click();
    await expect(status(page)).toHaveText('RUNNING');
  });
}
