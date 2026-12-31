// Officer Mode's mouse and keyboard on the map over the real Worker: squads picked by a click, a box
// or Shift (#274), sent by a right click (#275), given several orders with Shift (#276), sent side by
// side (#277), grouped (#278) and dragged into place before a battle (#279).
import { expect, test, type Page } from '@playwright/test';
import type { OrderInput, Point, WorkerCommand } from '../../apps/web/src/lib/types';
import { analyzed, clickMap, dragOnMap, latestFrame, mapPosition, observeWorkers } from './helpers';
import { offerOperation, OUTPOST, pauseBattle, reachBreak, withChoices } from './operation-fixture';

/** In the small battle squad 1 (men 1–4, led by the officer) stands just north of squad 2 (5–8). */
const X = 20.5;
const yOf = (man: number) => 20.5 + 3 * man;

test.beforeEach(async ({ page }) => observeWorkers(page));

const sent = <T extends WorkerCommand['type']>(page: Page, type: T) =>
  page.evaluate(
    (wanted) => window.observedWorkers.at(-1)!.sent.filter((c) => c.type === wanted),
    type,
  ) as Promise<Extract<WorkerCommand, { type: T }>[]>;
const orders = async (page: Page): Promise<OrderInput[]> =>
  (await sent(page, 'issueOrder')).map((c) => c.order);

const recipient = (page: Page) => page.getByTestId('officer-target-select');
const also = (page: Page) => page.getByTestId('officer-also-ordering');
const status = (page: Page) => page.getByTestId('officer-battle-status');

async function rightClick(page: Page, x: number, y: number) {
  const canvas = page.getByTestId('battlefield').locator('canvas');
  const { position } = await mapPosition(page, x, y, canvas);
  await canvas.click({ position, button: 'right' });
}

/** Whether `point` is where the pointer was, to the nearest screen pixel or so. */
function expectAt(point: Point | null | undefined, x: number, y: number) {
  expect(point).toBeTruthy();
  expect(Math.hypot(point!.x - x, point!.y - y)).toBeLessThan(0.5);
}

/** Opens the briefing of two small linked battles, with the enemy far off in the first. */
async function openBriefing(page: Page) {
  const { setup } = withChoices([]);
  setup.first.units.find((u) => u.id === OUTPOST)!.position = { x: 110.5, y: 5.5 };
  await offerOperation(page, setup);
  await page.goto('/');
  await page.getByTestId('open-officer-mode').click();
  await page.getByTestId('officer-scenario-select').selectOption('operation:fixture');
  await expect(page.getByTestId('operation-briefing')).toBeVisible();
}

async function beginPaused(page: Page) {
  await page.getByTestId('begin-operation').click();
  await pauseBattle(page);
  await expect
    .poll(async () => (await latestFrame(page))?.officer?.activeCommanderId ?? null)
    .toBe(1);
}

test('a click, a box and Shift pick squads on the map', async ({ page }) => {
  await openBriefing(page);
  await beginPaused(page);
  await clickMap(page, X, yOf(6));
  await expect(recipient(page)).toHaveValue('group:2');
  await expect(page.getByTestId('squad-strip-2')).toHaveAttribute('aria-pressed', 'true');
  await clickMap(page, X, yOf(3), ['Shift']);
  await expect(also(page)).toContainText('1re section');
  // The officer is picked by himself, and his squad by its other men.
  await clickMap(page, X, yOf(1));
  await expect(recipient(page)).toHaveValue('officer');
  await expect(also(page)).toHaveCount(0);

  await dragOnMap(page, [14, yOf(5) - 1], [27, yOf(8) + 1]);
  await expect(recipient(page)).toHaveValue('group:2');
  await expect(also(page)).toHaveCount(0);
  await dragOnMap(page, [27, yOf(8) + 1], [14, yOf(1) - 1]);
  await expect(recipient(page)).toHaveValue('group:1');
  await expect(also(page)).toContainText('2e section, your officer');
  // Nobody in the box: the choice stays. And picking never orders anyone about.
  await dragOnMap(page, [50, 10], [70, 30]);
  await expect(also(page)).toContainText('2e section, your officer');
  expect(await orders(page)).toEqual([]);
});

test('a right click sends whoever is selected, or puts an armed order away', async ({ page }) => {
  await openBriefing(page);
  await beginPaused(page);
  await clickMap(page, X, yOf(6));
  await rightClick(page, 40, 30);
  await expect.poll(async () => (await orders(page)).length).toBe(1);
  const [move] = await orders(page);
  expect(move.target).toEqual({ kind: 'group', groupId: 2 });
  expect(move.payload.kind).toBe('moveAdvance');
  expectAt(move.payload.kind === 'moveAdvance' ? move.payload.destination : null, 40, 30);

  await page.keyboard.press('Digit5');
  await expect(page.getByTestId('order-assault-charge')).toHaveClass(/active-tool/);
  await rightClick(page, 60, 30);
  await expect(page.getByTestId('order-assault-charge')).not.toHaveClass(/active-tool/);

  await clickMap(page, X, yOf(1));
  await rightClick(page, 30, 20);
  await expect.poll(async () => (await orders(page)).length).toBe(2);
  const own = (await orders(page))[1];
  expect(own.target).toEqual({ kind: 'commanderSelf' });
  expectAt(own.payload.kind === 'commanderMove' ? own.payload.destination : null, 30, 20);
});

test('Shift lines up orders and sends them as one when it is let go', async ({ page }) => {
  await openBriefing(page);
  await page.getByTestId('officer-experience-select').selectOption('veteran');
  await beginPaused(page);
  await clickMap(page, X, yOf(6));
  await page.keyboard.down('Shift');
  await rightClick(page, 40, 30);
  await rightClick(page, 50, 20);
  expect(await orders(page)).toEqual([]);
  await page.keyboard.up('Shift');
  await expect.poll(async () => (await orders(page)).length).toBe(1);
  const kinds = (order: OrderInput) => order.plan?.steps.map((s) => s.payload.kind);
  expect(kinds((await orders(page))[0])).toEqual(['moveAdvance', 'moveAdvance']);

  // More is added to what the squad already has to do, with any order that has a place.
  await page.keyboard.press('Digit4');
  await page.keyboard.down('Shift');
  await clickMap(page, 60, 20, ['Shift']);
  await page.keyboard.up('Shift');
  await expect.poll(async () => (await orders(page)).length).toBe(2);
  expect(kinds((await orders(page))[1])).toEqual(['moveAdvance', 'moveAdvance', 'hold']);

  // His experience is the limit, and Esc drops what is lined up.
  await page.keyboard.press('Escape');
  await page.keyboard.down('Shift');
  await rightClick(page, 70, 20);
  await expect(page.getByTestId('officer-order-error')).toContainText('3 orders at a time');
  await page.keyboard.up('Shift');
  await rightClick(page, 45, 25);
  await expect.poll(async () => (await orders(page)).length).toBe(3);
  await page.keyboard.down('Shift');
  await rightClick(page, 55, 25);
  await page.keyboard.press('Escape');
  await page.keyboard.up('Shift');
  expect(await orders(page)).toHaveLength(3);
});

test('squads made a group in the briefing go side by side in battle', async ({ page }) => {
  await openBriefing(page);
  await expect(page.getByTestId('squad-group-make')).toBeDisabled();
  await clickMap(page, X, yOf(6));
  await clickMap(page, X, yOf(3), ['Shift']);
  await page.keyboard.press('KeyG');
  await expect(page.getByTestId('squad-group-1')).toContainText('2e section, 1re section');
  await beginPaused(page);
  await clickMap(page, X, yOf(1));
  await page.keyboard.press('Alt+Digit1');
  await expect(page.getByTestId('squad-group-1')).toHaveAttribute('aria-pressed', 'true');
  await expect(also(page)).toContainText('1re section');

  await rightClick(page, 60, 30);
  await expect.poll(async () => (await orders(page)).length).toBe(2);
  const place = new Map(
    (await orders(page)).map(({ target, payload }) => [
      target.kind === 'group' ? target.groupId : null,
      payload.kind === 'moveAdvance' ? payload.destination : null,
    ]),
  );
  // They stand north and south of one another now, and keep that order, clear of each other.
  const [north, south] = [place.get(1)!, place.get(2)!];
  expect(south.y - north.y).toBeGreaterThan(8);
  expectAt({ x: (north.x + south.x) / 2, y: (north.y + south.y) / 2 }, 60, 30);

  await page.getByTestId('squad-ungroup-1').click();
  await expect(page.getByTestId('squad-group-1')).toHaveCount(0);
});

test('squads are dragged into place before both linked battles', async ({ page }) => {
  test.setTimeout(80_000);
  await openBriefing(page);
  await expect(page.getByTestId('battlefield')).toHaveAttribute(
    'data-posting-areas',
    'The line;North start',
  );
  const refusal = page.getByRole('alert');
  const map = page.getByTestId('battlefield').locator('canvas');
  const size = await map.boundingBox();
  await dragOnMap(page, [X, yOf(6)], [X + 30, yOf(6)]);
  await expect(refusal).toContainText('no room');
  // The refusal lies over the map, which keeps its size, so the next drag lands where it is aimed.
  expect(await map.boundingBox()).toEqual(size);
  // On top of the other squad: Rust refuses it.
  await dragOnMap(page, [X, yOf(6)], [X, yOf(2)]);
  await expect(refusal).toContainText('no room');
  await dragOnMap(page, [X, yOf(6)], [X + 6, yOf(6)]);
  await expect(refusal).toHaveCount(0);
  // Choices about the officer do not put them back.
  await page.getByTestId('officer-experience-select').selectOption('veteran');
  await beginPaused(page);
  const [begun] = await sent(page, 'startOperation');
  const { units } = begun.operation.first;
  const men = (ids: number[]) => units.filter((u) => ids.includes(u.id));
  for (const u of men([1, 2, 3, 4])) expect(u.position).toEqual({ x: X, y: yOf(u.id) });
  for (const u of men([5, 6, 7, 8])) expectAt(u.position, X + 6, yOf(u.id));
  expect(men([1])[0].officerExperience).toBe('veteran');

  await reachBreak(page);
  const at = (await page.getByTestId('battlefield').getAttribute('data-posting-areas'))!;
  expect(at).toBe('Post;North side;Rear');
  await page.getByTestId('post-2').selectOption({ label: 'Rear' });
  // The first of the rear's places, up to where the squad fits.
  await dragOnMap(page, [8.5, 5.5], [8.5, 25.5]);
  await expect(page.getByTestId('post-2').locator('option:checked')).toHaveText('Where you put it');
  await page.getByTestId('start-second').click();
  await expect(status(page)).toHaveText('RUNNING');
  const [second] = await sent(page, 'startSecondBattle');
  const squad = second.deployment.units.filter((u) => u.group === 2);
  expect(squad.length).toBeGreaterThan(0);
  squad
    .map((u) => u.position)
    .sort((a, b) => a.y - b.y)
    .forEach((p, i) => expectAt(p, 8.5, 25.5 + 2 * i));
});

test('in an ordinary battle too: place squads, pick one by its plate and send it @smoke', async ({
  page,
}) => {
  test.setTimeout(60_000);
  await page.goto('/');
  await page.getByTestId('open-officer-mode').click();
  const names = async () => (await analyzed(page))?.groups.map((g) => g.name).join() ?? '';
  await expect.poll(names).not.toBe('');
  const shown = await names();
  await page.getByTestId('officer-scenario-select').selectOption('scenario:hamlet-1914');
  await expect.poll(names).not.toBe(shown);
  const before = (await analyzed(page))!;
  const faction = before.officerMode!.playerFaction;
  const squads = before.groups.filter(
    (g) => g.faction === faction && before.units.some((u) => u.group === g.id),
  );
  const squad = squads.at(-1)!;
  // The man furthest east.
  const [man] = before.units
    .filter((u) => u.group === squad.id)
    .sort((a, b) => b.position.x - a.position.x);
  const { x, y } = man.position;
  await dragOnMap(page, [x, y], [x + 12, y]);
  const moved = async () =>
    (await analyzed(page))!.units.find((u) => u.id === man.id)!.position.x - x;
  await expect.poll(moved).toBeGreaterThan(10);
  const placed = await moved();
  // The others would be off the map, so nobody moves.
  await dragOnMap(page, [x + 12, y], [1, y]);
  await expect(page.getByRole('alert')).toContainText('no room');
  expect(await moved()).toBe(placed);

  await page.getByTestId('start-battle').click();
  await pauseBattle(page);
  await expect(page.locator('[data-testid^="squad-strip-state-"]').first()).toBeVisible();
  await page.getByTestId(`squad-strip-${squads[0].id}`).click();
  // The plate is drawn over the middle of the squad.
  await expect(page.getByTestId('battlefield')).toHaveAttribute('data-squad-markers', /=/);
  const own = new Set(before.units.filter((u) => u.group === squad.id).map((u) => u.id));
  const men = (await latestFrame(page))!.units.filter((u) => own.has(u.id));
  const mean = (values: number[]) => values.reduce((a, b) => a + b, 0) / values.length;
  await clickMap(page, mean(men.map((u) => u.position.x)), mean(men.map((u) => u.position.y)));
  await expect(recipient(page)).toHaveValue(`group:${squad.id}`);
  await rightClick(page, x, y);
  await expect.poll(async () => (await orders(page)).length).toBe(1);
  expect((await orders(page))[0].target).toEqual({ kind: 'group', groupId: squad.id });

  // The plan its author gave a squad does not use up what the officer can order.
  const planned = squads.find((g) => (g.standingPlan?.steps.length ?? 0) > 1)!;
  await page.getByTestId(`squad-strip-${planned.id}`).click();
  await page.keyboard.down('Shift');
  await rightClick(page, x, y);
  await page.keyboard.up('Shift');
  await expect.poll(async () => (await orders(page)).length).toBe(2);
  expect((await orders(page))[1].plan?.steps).toHaveLength(1);
});
