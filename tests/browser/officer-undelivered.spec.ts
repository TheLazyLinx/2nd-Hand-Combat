// Orders nobody can receive (#83): a shout with nobody in earshot is refused inline over the real
// Worker/WASM path, and word that a squad had nobody left to take an order reads as a report line.
import { expect, test } from '@playwright/test';
import { officerLogLines } from '../../apps/web/src/lib/officer-events';
import type { Catalog, OfficerSnapshot, Scenario } from '../../apps/web/src/lib/types';
import { observeWorkers } from './helpers';
import { fixture, importFile, openMaker } from './library-helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

test('an order called out with nobody in earshot is refused', async ({ page }) => {
  const document = fixture('Lone officer');
  const officerMode = { playerFaction: 0, commanderUnitId: 1, allowAllSeeingViewer: false };
  await openMaker(page);
  await importFile(page, { ...document, scenario: { ...document.scenario, officerMode } });
  await page.goto('/');
  await page.getByTestId('open-officer-mode').click();
  await page.getByTestId('officer-scenario-select').selectOption({ label: 'Lone officer' });
  await page.getByTestId('start-battle').click();
  await page.getByTestId('pause-battle').click();
  await expect(page.getByTestId('officer-battle-status')).toHaveText('PAUSED');

  await page.getByTestId('squad-strip-nearby').click();
  await page.getByTestId('order-hold-here').click();
  await expect(page.getByTestId('officer-order-error')).toContainText(
    'Nobody is close enough to hear this order.',
  );
  await expect(page.getByTestId('officer-order-notice')).toHaveCount(0);
});

test('a refused order does not leave the last order’s "dispatched" on screen', async ({ page }) => {
  await page.goto('/');
  await page.getByTestId('open-officer-mode').click();
  await page.getByTestId('start-battle').click();
  await page.getByTestId('pause-battle').click();
  await expect(page.getByTestId('officer-battle-status')).toHaveText('PAUSED');
  const notice = page.getByTestId('officer-order-notice');
  await page.getByTestId('order-hold-here').click();
  await expect(notice).toContainText('dispatched');

  // Point the next order at an enemy group, so that the real battle refuses it.
  await page.evaluate(() => {
    const { worker, sent } = window.observedWorkers.at(-1)!;
    const start = sent.findLast((m) => m.type === 'start');
    if (start?.type !== 'start') throw new Error('No battle start was sent.');
    const { groups, officerMode } = start.scenario;
    const enemy = groups.find((g) => g.faction !== officerMode?.playerFaction)!;
    const post = worker.postMessage.bind(worker);
    worker.postMessage = (message) => {
      const target = message.type === 'issueOrder' ? message.order.target : null;
      if (target?.kind === 'group') target.groupId = enemy.id;
      post(message);
    };
  });
  await page.getByTestId('order-hold-here').click();
  await expect(page.getByTestId('officer-order-error')).toContainText('friendly group');
  await expect(notice).toHaveCount(0);
});

test('undelivered orders are listed with the other reports, newest first', () => {
  const officer = {
    recentCompliance: [],
    recentContingencies: [{ tick: 100, groupId: 10, label: 'Plan B' }],
    recentUndelivered: [
      { tick: 40, seq: 3, groupId: null },
      { tick: 1200, seq: 4, groupId: 10 },
    ],
  } as unknown as OfficerSnapshot;
  const scenario = { groups: [{ id: 10, name: '1st Squad' }], units: [] } as unknown as Scenario;
  const lines = officerLogLines(officer, {} as Catalog, scenario);
  expect(lines.map((l) => l.text)).toEqual([
    'Order #4 not delivered: nobody fit to take it in 1st Squad',
    '1st Squad switched to Plan B',
    'Nobody answered order #3',
  ]);
});
