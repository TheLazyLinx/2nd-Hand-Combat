// The Officer Mode viewer lock, checked in the real Worker and WASM battle.

import { expect, test } from '@playwright/test';
import { observeWorkers } from './helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

/**
 * An Officer Mode battle locked to Commander POV refuses, in the real Worker and WASM
 * battle, a Commander viewer naming any unit but the active commander. Before the policy moved
 * into `sim-core`, any `Commander` viewer passed, so an enemy soldier's eyes could be borrowed.
 */
test('the locked Commander POV cannot be pointed at an enemy soldier', async ({ page }) => {
  await page.goto('/');
  await page.getByTestId('open-officer-mode').click();
  await expect(page.getByTestId('officer-allow-all-seeing')).not.toBeChecked();
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('officer-battle-status')).toHaveText('RUNNING');

  const reply = await page.evaluate(async () => {
    const record = window.observedWorkers.at(-1)!;
    const start = record.sent.findLast((m) => m.type === 'start');
    if (!start || start.type !== 'start') throw new Error('No battle start was sent.');
    const player = start.scenario.officerMode?.playerFaction;
    const enemy = start.scenario.units.find((u) => u.faction !== player);
    if (player === undefined || !enemy) throw new Error('Officer Mode scenario has no enemy.');
    const before = record.received.length;
    record.worker.postMessage({
      type: 'setViewer',
      battleId: start.battleId,
      viewer: { kind: 'commander', unitId: enemy.id },
    });
    const deadline = performance.now() + 5000;
    while (performance.now() < deadline) {
      const error = record.received.slice(before).find((m) => m.type === 'error');
      if (error && error.type === 'error') return error.message;
      await new Promise((resolve) => setTimeout(resolve, 50));
    }
    return null;
  });
  expect(reply).toContain("only the active commander's point of view");
});
