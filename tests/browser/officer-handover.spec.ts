// The notice that command has passed to another soldier: it names both men, clears after a few
// seconds of battle and stays in the event log. The handover itself is Rust's (orders/tests.rs);
// here one is written into a real frame.
import { expect, test, type Page } from '@playwright/test';
import { latestFrame, observeWorkers } from './helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

/** Shows the last frame again as `seconds` after the officer fell and a soldier took over. */
async function showHandover(page: Page, seconds: number) {
  return page.evaluate((seconds) => {
    const { worker, received, sent } = window.observedWorkers.at(-1)!;
    const frame = received.findLast((m) => m.type === 'compactSnapshot');
    const start = sent.findLast((m) => m.type === 'start');
    if (frame?.type !== 'compactSnapshot' || !frame.officer || start?.type !== 'start') {
      throw new Error('No Officer Mode battle is running.');
    }
    const previous = frame.officer.activeCommanderId!;
    const next = start.scenario.units.find(
      (u) => u.faction === frame.officer!.playerFaction && u.id !== previous,
    )!.id;
    const at = 200;
    const data = {
      ...frame,
      tick: at + seconds * 20,
      officer: {
        ...frame.officer,
        activeCommanderId: next,
        lastHandover: {
          tick: at,
          previousCommanderId: previous,
          newCommanderId: next,
          disruptionUntilTick: at + 80,
        },
      },
    };
    worker.dispatchEvent(new MessageEvent('message', { data }));
    return { previous, next };
  }, seconds);
}

test('the change of commander names both men, clears and stays in the event log', async ({
  page,
}) => {
  await page.goto('/');
  await page.getByTestId('open-officer-mode').click();
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('officer-battle-status')).toHaveText('RUNNING');
  await expect.poll(async () => (await latestFrame(page))?.officer?.activeCommanderId).toBeTruthy();
  await page.getByTestId('pause-battle').click();
  await expect(page.getByTestId('officer-battle-status')).toHaveText('PAUSED');
  await expect(page.getByTestId('resume-battle')).toBeVisible();

  const { previous, next } = await showHandover(page, 1);
  const banner = page.getByTestId('officer-handover-banner');
  await expect(banner).toHaveText(
    new RegExp(`^Command passed from \\p{L}.* #${previous} to \\p{L}.* #${next}$`, 'u'),
  );
  const text = await banner.textContent();

  await showHandover(page, 14);
  await expect(banner).toBeVisible();
  await showHandover(page, 15);
  await expect(banner).toHaveCount(0);

  await page.getByTestId('dock-tab-events').click();
  await expect(page.getByTestId('officer-event-line')).toHaveText([`00:10 ${text!.trim()}`]);
});
