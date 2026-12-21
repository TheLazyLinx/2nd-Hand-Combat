// A running battle pauses when its browser tab is hidden and stays paused until the player resumes
// it, in Skirmish and in Officer Mode, over the real Worker/WASM path.
import { expect, test, type Page } from '@playwright/test';
import { expectNoFramesWhilePaused, observeWorkers, openSkirmish } from './helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

async function openOfficerMode(page: Page) {
  await page.goto('/');
  await page.getByTestId('open-officer-mode').click();
}

async function openSkirmishBattle(page: Page) {
  await openSkirmish(page);
  await page.getByTestId('map-preset').selectOption('scenario:bois-le-comte-1914');
}

/** Playwright keeps every page visible, so the browser's report is replaced. */
function setHidden(page: Page, hidden: boolean) {
  return page.evaluate((value) => {
    Object.defineProperty(document, 'hidden', { configurable: true, get: () => value });
    document.dispatchEvent(new Event('visibilitychange'));
  }, hidden);
}

/** The Worker itself has paused (it sends a last frame first) and sends nothing more. */
async function expectStopped(page: Page) {
  const lastState = () =>
    page.evaluate(() => {
      const last = window.observedWorkers.at(-1)!.received.findLast((m) => m.type === 'state');
      return last?.type === 'state' ? last.state : null;
    });
  await expect.poll(lastState).toBe('paused');
  await expectNoFramesWhilePaused(page);
}

for (const [mode, open, status] of [
  ['Officer Mode', openOfficerMode, 'officer-battle-status'],
  ['Skirmish', openSkirmishBattle, 'battle-status'],
] as const) {
  test(`${mode} pauses while its tab is hidden, until resumed`, async ({ page }) => {
    await open(page);
    await page.getByTestId('start-battle').click();
    await expect(page.getByTestId(status)).toHaveText('RUNNING');

    await setHidden(page, true);
    await expect(page.getByTestId(status)).toHaveText('PAUSED');
    await expectStopped(page);

    await setHidden(page, false);
    await expect(page.getByTestId(status)).toHaveText('PAUSED');
    await page.getByTestId('resume-battle').click();
    await expect(page.getByTestId(status)).toHaveText('RUNNING');
  });

  test(`${mode} holds a battle started in a hidden tab`, async ({ page }) => {
    await open(page);
    await expect(page.getByTestId('start-battle')).toBeEnabled();
    await setHidden(page, true);
    await page.getByTestId('start-battle').click();
    await expect(page.getByTestId(status)).toHaveText('PAUSED');
    await expectStopped(page);
  });
}
