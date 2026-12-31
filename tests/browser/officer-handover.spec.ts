// The notice that command has passed to another soldier: it names both men, clears after a few
// seconds of battle and stays in the event log, which keeps every change of commander and the
// squads that broke, rallied or surrendered (#318). The events themselves are Rust's
// (orders/tests.rs, orders/squad_nerve_tests.rs); here they are written into a real frame.
import { expect, test, type Page } from '@playwright/test';
import { officerLogLines } from '../../apps/web/src/lib/officer-events';
import type { Catalog, OfficerSnapshot, Scenario } from '../../apps/web/src/lib/types';
import { latestFrame, observeWorkers } from './helpers';
import { commandAndMen, handover, showEvents } from './officer-log-fixture';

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

test('every change of commander stays in the log, the banner names the newest', async ({
  page,
}) => {
  await page.goto('/');
  await page.getByTestId('open-officer-mode').click();
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('officer-battle-status')).toHaveText('RUNNING');
  await expect.poll(async () => (await latestFrame(page))?.officer?.activeCommanderId).toBeTruthy();
  await page.getByTestId('pause-battle').click();
  await expect(page.getByTestId('officer-battle-status')).toHaveText('PAUSED');

  const { commander, men } = await commandAndMen(page);
  const [a, b, c] = men;
  const squad = await page.evaluate(() => {
    const start = window.observedWorkers.at(-1)!.sent.findLast((m) => m.type === 'start');
    if (start?.type !== 'start') throw new Error('No battle was started.');
    const side = start.scenario.officerMode!.playerFaction;
    return start.scenario.groups.find((g) => g.faction === side)!;
  });
  await showEvents(
    page,
    340,
    [handover(200, commander, a), handover(260, a, b), handover(320, b, c)],
    [
      { tick: 240, groupId: squad.id, kind: 'broke' },
      { tick: 300, groupId: squad.id, kind: 'rallied' },
    ],
  );
  await expect(page.getByTestId('officer-handover-banner')).toHaveText(
    new RegExp(`^Command passed from \\p{L}.* #${b} to \\p{L}.* #${c}$`, 'u'),
  );
  await page.getByTestId('dock-tab-events').click();
  const passed = (from: number, to: number) =>
    new RegExp(`Command passed from \\p{L}.* #${from} to \\p{L}.* #${to}$`, 'u');
  await expect(page.getByTestId('officer-event-line')).toHaveText([
    passed(b, c),
    `00:15 ${squad.name} rallied`,
    passed(a, b),
    `00:12 ${squad.name} broke`,
    passed(commander, a),
  ]);
});

test('the log keeps its newest lines within its limit', () => {
  const handovers = Array.from({ length: 14 }, (_, i) => handover(100 * (i + 1), i + 1, i + 2));
  const officer = { recentHandovers: handovers, lastHandover: handovers.at(-1) } as OfficerSnapshot;
  const nobody = { groups: [], units: [] } as unknown as Scenario;
  const lines = officerLogLines(
    { ...officer, recentCompliance: [], recentContingencies: [], recentUndelivered: [] },
    {} as Catalog,
    nobody,
  );
  expect(lines).toHaveLength(12);
  expect(lines[0].text).toBe('Command passed from Soldier #14 to Soldier #15');
  expect(lines[11].text).toBe('Command passed from Soldier #3 to Soldier #4');
  // A frame that lists the newest only once still shows it once.
  expect(new Set(lines.map((l) => l.key)).size).toBe(12);
});
