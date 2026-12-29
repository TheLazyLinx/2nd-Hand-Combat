// Reversible local edits over the real Worker. Undo must never dispatch orders or cross battles.
import { expect, test, type Page } from '@playwright/test';
import {
  analyzed,
  clickMap,
  dragOnMap,
  mapPosition,
  observeWorkers,
  openSkirmish,
} from './helpers';
import { offerOperation, withChoices, OUTPOST, reachBreak } from './operation-fixture';

test.use({ viewport: { width: 1280, height: 720 } });
test.beforeEach(async ({ page }) => observeWorkers(page));

const undo = (page: Page) => page.getByRole('button', { name: 'Undo', exact: true });
const redo = (page: Page) => page.getByRole('button', { name: 'Redo', exact: true });
const issued = (page: Page) =>
  page.evaluate(() => window.observedWorkers.at(-1)!.sent.filter((m) => m.type === 'issueOrder'));

async function paused(page: Page) {
  await page.goto('/');
  await page.getByTestId('featured-officer').click();
  await page.getByTestId('start-battle').click();
  await page.getByTestId('pause-battle').click();
  await page.getByTestId('squad-strip-2').click();
}

test('undo placement and choices, branch on new edits and clear history on start', async ({
  page,
}) => {
  await page.goto('/');
  const el = (id: string) => page.getByTestId(id);
  await el('featured-officer').click();
  const names = async () => (await analyzed(page))?.groups.map((g) => g.name).join();
  await expect.poll(names).toBeTruthy();
  const shown = await names();
  await el('officer-scenario-select').selectOption('scenario:hamlet-1914');
  await expect.poll(names).not.toBe(shown);
  await expect(el('start-battle')).toBeEnabled();
  const before = (await analyzed(page))!;
  const squad = before.groups
    .filter(
      (g) =>
        g.faction === before.officerMode!.playerFaction &&
        before.units.some((u) => u.group === g.id),
    )
    .at(-1)!;
  const men = before.units.filter((u) => u.group === squad.id);
  const man = men.sort((a, b) => b.position.x - a.position.x)[0];
  const { x, y } = man.position;
  const position = async () => (await analyzed(page))!.units.find((u) => u.id === man.id)!.position;
  await dragOnMap(page, [x, y], [x + 12, y]);
  await expect.poll(async () => (await position()).x).toBeGreaterThan(x + 10);
  const after = await position();
  const experience = el('officer-experience-select');
  await experience.selectOption('veteran');
  await experience.focus();
  await page.keyboard.press('Control+z');
  await expect(experience).toHaveValue('');
  await expect(undo(page)).toHaveAttribute('title', /squad placement/);
  await page.keyboard.press('Control+z');
  await expect.poll(position).toEqual({ x, y });
  await page.keyboard.press('Control+Shift+z');
  await expect.poll(position).toEqual(after);
  await redo(page).click();
  await expect(experience).toHaveValue('veteran');
  await undo(page).click();
  await experience.selectOption('green');
  await expect(redo(page)).toBeDisabled();
  await el('start-battle').click();
  await expect(el('squad-strip-' + squad.id)).toBeVisible();
  await expect(undo(page)).toBeDisabled();
});

test('plan undo follows the recipient, honours modal focus and expires on send', async ({
  page,
}) => {
  await paused(page);
  const el = (id: string) => page.getByTestId(id);
  await el('plan-record-main').click();
  await page.keyboard.press('3');
  await clickMap(page, 140, 128);
  await page.keyboard.press('4');
  await clickMap(page, 160, 128);
  const steps = el('plan-step');
  await expect(steps).toHaveCount(2);
  await page.keyboard.press('Shift+Slash');
  await page.keyboard.press('Control+z');
  await page.keyboard.press('Escape');
  await expect(steps).toHaveCount(2);
  await page.keyboard.press('Control+z');
  await expect(steps).toHaveCount(1);
  await expect(steps).toContainText('Move / Advance');
  await el('squad-strip-3').click();
  await expect(undo(page)).toBeDisabled();
  await expect(redo(page)).toBeDisabled();
  await el('squad-strip-2').click();
  await page.keyboard.press('Control+y');
  await expect(steps).toHaveCount(2);
  await el('plan-clear').click();
  await expect(steps).toHaveCount(0);
  await page.keyboard.press('Control+z');
  await expect(steps).toHaveCount(2);
  expect(await issued(page)).toHaveLength(0);
  await el('plan-send').click();
  await expect(steps).toHaveCount(0);
  await expect(undo(page)).toBeDisabled();
  await expect(redo(page)).toBeDisabled();
  await page.keyboard.press('Control+z');
  expect(await issued(page)).toHaveLength(1);
});

test('undo group changes and remove the last queued waypoint before releasing Ctrl', async ({
  page,
}) => {
  await paused(page);
  const el = (id: string) => page.getByTestId(id);
  await el('squad-strip-3').click({ modifiers: ['Shift'] });
  await page.keyboard.press('g');
  await el('squad-ungroup-1').click();
  await page.keyboard.press('Control+z');
  await expect(el('squad-group-1')).toBeVisible();
  await page.keyboard.press('Control+z');
  await expect(el('squad-group-1')).toHaveCount(0);
  await page.keyboard.press('Control+y');
  await expect(el('squad-group-1')).toBeVisible();
  await el('squad-strip-2').click();
  await page.keyboard.down('Control');
  for (const x of [140, 160]) {
    const { page: point } = await mapPosition(page, x, 128);
    await page.mouse.click(point.x, point.y, { button: 'right' });
  }
  await expect(undo(page)).toHaveAttribute('title', /queued order/);
  await page.keyboard.press('z');
  expect(await issued(page)).toHaveLength(0);
  await page.keyboard.up('Control');
  await expect.poll(async () => (await issued(page)).length).toBe(1);
  expect((await issued(page))[0].order.plan?.steps).toHaveLength(1);
  await expect(redo(page)).toBeDisabled();
});

for (const officer of [true, false]) {
  test(`linked ${officer ? 'Officer' : 'Skirmish'} setup and regroup have independent undo histories`, async ({
    page,
  }) => {
    const { setup, plans } = withChoices([]);
    setup.first.units.find((u) => u.id === OUTPOST)!.position = { x: 110.5, y: 5.5 };
    await offerOperation(page, setup, plans);
    const el = (id: string) => page.getByTestId(id);
    if (officer) {
      await page.goto('/');
      await el('open-officer-mode').click();
      await el('officer-scenario-select').selectOption('operation:fixture');
      const experience = el('officer-experience-select');
      await experience.selectOption('veteran');
      await page.keyboard.press('Control+z');
      await expect(experience).toHaveValue('');
      await page.keyboard.press('Control+y');
      await expect(experience).toHaveValue('veteran');
    } else {
      await openSkirmish(page);
      await el('map-preset').selectOption('operation:fixture');
      await el('plan-1').check();
      await page.keyboard.press('Control+z');
      await expect(el('plan-0')).toBeChecked();
    }
    await el('begin-operation').click();
    await reachBreak(page);
    await expect(undo(page)).toBeDisabled();
    const post = el('post-2');
    const initial = await post.inputValue();
    await post.selectOption({ label: 'Rear' });
    await el('doctrine-2').click();
    const charge = el('operation-charge-distance');
    const value = await charge.inputValue();
    await charge.fill('25');
    await charge.blur();
    await page.keyboard.press('Control+z');
    await expect(charge).toHaveValue(value);
    await expect(post.locator('option:checked')).toHaveText('Rear');
    await page.keyboard.press('Control+z');
    await expect(post).toHaveValue(initial);
    await page.keyboard.press('Control+Shift+z');
    await expect(post.locator('option:checked')).toHaveText('Rear');
    await page.keyboard.press('Control+y');
    await expect(charge).toHaveValue('25');
    if (officer) {
      await dragOnMap(page, [8.5, 5.5], [8.5, 25.5]);
      await expect(post.locator('option:checked')).toHaveText('Where you put it');
      await page.keyboard.press('Control+z');
      await expect(post.locator('option:checked')).toHaveText('Rear');
      await page.keyboard.press('Control+y');
      await expect(post.locator('option:checked')).toHaveText('Where you put it');
    }
  });
}
