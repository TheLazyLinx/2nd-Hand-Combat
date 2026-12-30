// Desktop control regressions from the controls review (#281–295), through the real Worker.
import { expect, test, type Page } from '@playwright/test';
import {
  analyzed,
  clickMap,
  dragOnMap,
  mapPosition,
  observeWorkers,
  openSkirmish,
  place,
} from './helpers';

test.use({ viewport: { width: 1280, height: 720 } });
test.beforeEach(async ({ page }) => observeWorkers(page));

const sent = (page: Page) =>
  page.evaluate(() =>
    window.observedWorkers
      .at(-1)!
      .sent.flatMap((m) => (m.type === 'issueOrder' ? [m.order.payload.kind] : [])),
  );
async function officer(page: Page) {
  await page.goto('/');
  await page.getByTestId('featured-officer').click();
  await page.getByTestId('start-battle').click();
  await page.getByTestId('pause-battle').click();
  await expect(page.getByTestId('squad-strip-2')).toBeVisible();
}
async function rightClick(page: Page) {
  const { position } = await mapPosition(page, 145, 112);
  await page.getByTestId('battlefield').locator('canvas').click({ position, button: 'right' });
}

test('revoke and cancel targeting leave the next click safe, even after a drag', async ({
  page,
}) => {
  await officer(page);
  const el = (id: string) => page.getByTestId(id);
  await expect(el('order-move-advance')).toBeInViewport({ ratio: 1 });
  await expect(el('order-cancel')).toBeInViewport({ ratio: 1 });
  await el('squad-strip-2').click();
  const at = (await mapPosition(page, 145, 112)).page;
  await page.mouse.move(at.x, at.y);
  await page.mouse.down({ button: 'right' });
  await page.mouse.move(at.x + 120, at.y);
  await page.mouse.move(at.x + 1, at.y);
  await page.mouse.up({ button: 'right' });
  await page.keyboard.press('5');
  await dragOnMap(page, [150, 120], [220, 146]);
  await el('cancel-targeting').click();
  expect(await sent(page)).toEqual([]);
  await page.keyboard.press('5');
  await el('order-cancel').click();
  await expect(el('officer-order-notice')).toContainText('1re escouade · Cancel Orders');
  await expect(el('tool-inspect-unit')).toHaveClass(/active-tool/);
  await clickMap(page, 145, 112);
  await expect(el('officer-target-select')).toHaveValue('none');
  await rightClick(page);
  expect(await sent(page)).toEqual(['cancelOrder']);
  await el('officer-target-select').selectOption('officer');
  await expect(el('order-assault-charge')).toBeDisabled();
  await page.locator('body').press('5');
  await expect(el('tool-inspect-unit')).toHaveClass(/active-tool/);
  await el('squad-strip-2').click();
  await page.keyboard.press('Escape');
  await expect(el('officer-target-select')).toHaveValue('none');
  await expect(el('order-hold-here')).toBeDisabled();
});

test('recorded orders stay unsent and follow their primary recipient until reset', async ({
  page,
}) => {
  await officer(page);
  const el = (id: string) => page.getByTestId(id);
  await el('squad-strip-2').click();
  await el('plan-record-main').click();
  await expect(page.locator('.map-hint')).toContainText('RIGHT CLICK ADDS A MOVE');
  await rightClick(page);
  await expect(el('draft-status')).toContainText('1/2');
  await page.keyboard.press('5');
  await el('plan-record-main').click();
  await expect(el('tool-inspect-unit')).toHaveClass(/active-tool/);
  await el('squad-strip-3').click();
  await expect(el('plan-step')).toHaveCount(0);
  await el('squad-strip-2').click();
  await expect(el('plan-step')).toHaveCount(1);
  expect(await sent(page)).toEqual([]);
  await el('reset-battle').click();
  await el('start-battle').click();
  await el('squad-strip-2').click();
  await expect(el('plan-step')).toHaveCount(0);
});

test('the first screen exposes the mission and a section order marks its squads', async ({
  page,
}) => {
  await page.goto('/');
  const el = (id: string) => page.getByTestId(id);
  for (const id of ['featured-skirmish', 'featured-officer'])
    await expect(el(id)).toBeInViewport({ ratio: 1 });
  await el('featured-officer').click();
  await expect(el('mission-brief')).toContainText('Take Bois-le-Comte Village Wall');
  await expect(page.getByText('Ready to start.')).toBeVisible();
  const field = el('battlefield');
  const camera = await field.getAttribute('data-camera');
  await el('mission-brief').getByRole('button').click();
  await expect(field).not.toHaveAttribute('data-camera', camera!);
  await page.keyboard.press('Home');
  await el('start-battle').click();
  await expect(el('squad-strip-1')).toContainText('HQ + 4 subordinate groups');
  await expect(page.locator('.strip-row.included')).toHaveCount(4);
  await rightClick(page);
  await expect(el('squad-strip-order-2')).toContainText('Via 1re section');
});

test('Shortcuts owns focus, pauses playback and respects manual pause', async ({ page }) => {
  await page.goto('/');
  const el = (id: string) => page.getByTestId(id);
  await el('featured-skirmish').click();
  await el('start-battle').click();
  await el('pause-battle').focus();
  await page.keyboard.press('Shift+Slash');
  const close = el('shortcut-sheet').getByRole('button', { name: 'Close' });
  await expect(close).toBeFocused();
  await expect(close).toBeInViewport({ ratio: 1 });
  await expect(el('battle-status')).toHaveText('PAUSED');
  await page.keyboard.press('Tab');
  await expect(close).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(el('battle-status')).toHaveText('RUNNING');
  await el('pause-battle').click();
  await el('open-shortcuts').click();
  await page.keyboard.press('Escape');
  await expect(el('open-shortcuts')).toBeFocused();
  await expect(el('battle-status')).toHaveText('PAUSED');
});

test('number-key preference and stable group slots survive deleting an earlier group', async ({
  page,
}) => {
  await page.goto('/');
  await page.getByRole('button', { name: /Options/ }).click();
  await page.getByLabel('Officer Mode number keys').selectOption('groups');
  await officer(page);
  const el = (id: string) => page.getByTestId(id);
  for (const id of [2, 4]) {
    await el('squad-strip-' + id).click();
    await el('squad-strip-' + (id + 1)).click({ modifiers: ['Shift'] });
    await page.keyboard.press('g');
  }
  await el('squad-ungroup-1').click();
  await expect(el('squad-group-2')).toContainText('3e escouade');
  await el('squad-strip-2').click();
  await page.keyboard.press('2');
  await expect(el('officer-target-select')).toHaveValue('group:4');
  await page.keyboard.press('Alt+5');
  await expect(el('order-assault-charge')).toHaveClass(/active-tool/);
  await page.keyboard.press('Shift+Slash');
  await expect(el('shortcut-sheet')).toContainText('Alt + 5');
});

test('map undo restores the deployment, plates select whole squads and capacity includes subordinates', async ({
  page,
}) => {
  await openSkirmish(page);
  const el = (id: string) => page.getByTestId(id);
  await place(page, 0, 10.5, 20.5);
  await el('map-preset').selectOption('scenario:bois-le-comte-1914');
  const section = el('deploy-squad-fr-section-1914');
  await expect(section).toContainText('61 soldiers');
  await expect(section).toBeDisabled();
  await expect(section).toHaveAttribute('draggable', 'false');
  await el('nation-all').click();
  await expect(el('deploy-squad-de-zug-1914')).toContainText('73 soldiers');
  await expect(el('battlefield')).toHaveAttribute('data-squad-markers', /=15/);
  const squad = (await analyzed(page))!.units.filter((u) => u.group === 2);
  const mean = (key: 'x' | 'y') =>
    squad.reduce((sum, u) => sum + u.position[key], 0) / squad.length;
  await clickMap(page, mean('x'), mean('y'));
  await expect(el('squad-name')).toBeVisible();
  await rightClick(page);
  await expect(el('squad-name')).toHaveCount(0);
  await el('undo-setup').click();
  await expect(el('map-preset')).toHaveValue('training');
  await expect(el('selected-unit')).toBeVisible();
  await el('redo-setup').click();
  await expect(el('map-preset')).toHaveValue('scenario:bois-le-comte-1914');
  page.once('dialog', (dialog) => dialog.dismiss());
  await el('map-preset').selectOption({ label: 'The cottages, September 1914' });
  await expect(el('map-preset')).toHaveValue('scenario:bois-le-comte-1914');
  await expect(section).toBeDisabled();
});

test('Map Maker names the unit of time and Escape stops placement', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('button', { name: /MapMaker/ }).click();
  await expect(page.getByText('(seconds)', { exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Soldier', exact: true }).click();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('button', { name: 'Select', exact: true })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
});
