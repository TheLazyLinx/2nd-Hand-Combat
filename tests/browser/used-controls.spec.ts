// Shortcuts after a control that takes no text (#218): Space pauses after a click on a tick box, a
// slider keeps its arrows but no other key, and typing fires no shortcut.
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
