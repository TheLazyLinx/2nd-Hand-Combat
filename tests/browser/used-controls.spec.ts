// Shortcuts after a control that takes no text (#218), and unsaved Map Maker work (#219): Space
// pauses after a click on a tick box, a slider keeps its arrows but no other key, typing fires no
// shortcut; a scenario renamed with unsaved edits still saves, closing the tab during a test battle
// asks first, and one drag of a slider is one undo step.
import { expect, test, type Page } from '@playwright/test';
import { observeWorkers } from './helpers';
import { fixture, importFile, makerTab, openMaker } from './library-helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

const status = (page: Page) => page.getByTestId('officer-battle-status');

async function startOfficerBattle(page: Page) {
  await page.goto('/');
  await page.getByTestId('open-officer-mode').click();
  await page.getByTestId('start-battle').click();
  await expect(status(page)).toHaveText('RUNNING');
}

/** True when closing the tab now would ask the player first. */
const asksBeforeClosing = (page: Page) =>
  page.evaluate(() => !window.dispatchEvent(new Event('beforeunload', { cancelable: true })));

test('Space pauses the battle after a click on a tick box, and still ticks it from the keyboard', async ({
  page,
}) => {
  await startOfficerBattle(page);
  const box = page.getByRole('checkbox', { name: /pause on (first )?contact/i });
  const was = await box.isChecked();
  await box.click();
  await expect(box).toBeChecked({ checked: !was });
  await page.keyboard.press('Space');
  await expect(status(page)).toHaveText('PAUSED');
  await expect(box).toBeChecked({ checked: !was });

  // Reached with the keyboard, Space is the tick box's own key.
  await box.focus();
  await page.keyboard.press('Space');
  await expect(box).toBeChecked({ checked: was });
  await expect(box).toBeFocused();
  await expect(status(page)).toHaveText('PAUSED');
});

test('a dropdown or slider used with the pointer leaves the shortcuts working', async ({
  page,
}) => {
  await startOfficerBattle(page);
  const move = page.getByTestId('order-move-advance');
  const zone = page.getByTestId('order-beaten-zone');
  await zone.click();
  const slider = page.getByRole('slider').first();
  await slider.click();
  const at = Number(await slider.inputValue());
  await page.keyboard.press('ArrowLeft');
  expect(Number(await slider.inputValue())).toBeLessThan(at);
  await page.keyboard.press('Digit3');
  await expect(move).toHaveClass(/active-tool/);

  // A choice made with the pointer: the browser reports it with `change`.
  const recipient = page.getByTestId('officer-target-select');
  await recipient.dispatchEvent('pointerdown');
  await recipient.focus();
  await recipient.selectOption({ index: 1 });
  await expect(recipient).not.toBeFocused();
  await page.keyboard.press('Space');
  await expect(status(page)).toHaveText('PAUSED');
});

test('no shortcut fires while the player types', async ({ page }) => {
  await openMaker(page);
  const name = page.getByLabel('Name', { exact: true });
  await name.fill('');
  await name.pressSequentially('a big ? map 0');
  await expect(name).toHaveValue('a big ? map 0');
  await expect(page.getByRole('dialog')).toHaveCount(0);
});

test('a scenario renamed while it has unsaved edits can still be saved', async ({ page }) => {
  await openMaker(page);
  await importFile(page, fixture('Before the rename'));
  const description = page.getByLabel('Description', { exact: true });
  await description.fill('Edited and not saved');
  await description.blur();
  const unsaved = page.getByText('Unsaved changes', { exact: true });
  await expect(unsaved).toBeVisible();

  await makerTab(page, 'Library');
  await page
    .locator('.library-item')
    .filter({ hasText: 'Before the rename' })
    .getByRole('button', { name: 'Rename', exact: true })
    .click();
  const dialog = page.getByRole('dialog', { name: 'Rename scenario', exact: true });
  await dialog.getByRole('textbox', { name: 'Name', exact: true }).fill('After the rename');
  await dialog.getByRole('button', { name: 'Rename', exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(unsaved).toBeVisible();

  const save = page.getByRole('button', { name: 'Save', exact: true });
  await expect(save).toBeEnabled();
  await save.click();
  await expect(unsaved).toHaveCount(0);
  await expect(page.getByRole('alert')).toHaveCount(0);
  await makerTab(page, 'Scenario');
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue('After the rename');
  await expect(description).toHaveValue('Edited and not saved');
  await makerTab(page, 'Library');
  await expect(page.locator('.library-item')).toHaveCount(1);
  await expect(page.locator('.library-item')).toContainText('After the rename');
});

test('closing the tab during a test battle asks first while the draft is unsaved', async ({
  page,
}) => {
  await openMaker(page);
  await importFile(page, fixture('Tested before saving'));
  expect(await asksBeforeClosing(page)).toBe(false);
  const description = page.getByLabel('Description', { exact: true });
  await description.fill('Not saved yet');
  await description.blur();
  expect(await asksBeforeClosing(page)).toBe(true);
  await page.getByRole('button', { name: /test battle/i }).click();
  await expect(page.getByTestId('start-battle')).toBeEnabled();
  expect(await asksBeforeClosing(page)).toBe(true);
});

test('one drag of a doctrine slider is one undo step', async ({ page }) => {
  await openMaker(page);
  await importFile(page, fixture('Slider drag'));
  await makerTab(page, 'Forces');
  await page.getByRole('button', { name: /#1\b/ }).first().click();
  const slider = page.getByRole('slider', { name: /fall back/i });
  const before = await slider.inputValue();
  const drag = async (from: number, to: number) => {
    await slider.scrollIntoViewIfNeeded();
    const box = (await slider.boundingBox())!;
    const y = box.y + box.height / 2;
    await page.mouse.move(box.x + box.width * from, y);
    await page.mouse.down();
    await page.mouse.move(box.x + box.width * to, y, { steps: 12 });
    await page.mouse.up();
  };
  await drag(0.35, 0.7);
  const first = await slider.inputValue();
  expect(first).not.toBe(before);
  await drag(0.7, 0.9);
  expect(await slider.inputValue()).not.toBe(first);

  // Undo clears the selection, so choose him again to read the slider.
  const undone = async () => {
    await page.getByRole('button', { name: 'Undo', exact: true }).click();
    await page.getByRole('button', { name: /#1\b/ }).first().click();
    return slider.inputValue();
  };
  expect(await undone()).toBe(first);
  expect(await undone()).toBe(before);

  // Some browsers send no `change` when a slider is let go; the next drag is still its own step.
  await slider.evaluate((el: HTMLInputElement) => {
    el.stepUp();
    el.dispatchEvent(new Event('input', { bubbles: true }));
  });
  const moved = await slider.inputValue();
  expect(moved).not.toBe(before);
  await drag(0.35, 0.9);
  expect(await slider.inputValue()).not.toBe(moved);
  expect(await undone()).toBe(moved);
});
