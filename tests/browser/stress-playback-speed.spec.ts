// @stress: the speed each built-in 1914 battle reaches with 4× selected, in real Chromium WASM.
// 4× is an upper limit, not a promise (ADR 0001), so the spec reports the speed and fails only
// when a battle cannot keep up with real time.
import { test, expect } from '@playwright/test';
import { observeWorkers, openSkirmish } from './helpers';

const STEP_SECONDS = 0.05;
const WATCH_SECONDS = 15;
const WINDOW_SECONDS = 3;

const BATTLES = [
  'bois-le-comte-1914',
  'encounter-1914',
  'la-ferte-1914',
  'chateau-bois-1914',
  'hamlet-1914',
];

test.beforeEach(async ({ page }) => observeWorkers(page));

for (const id of BATTLES) {
  test(`${id} reports the speed it reaches at 4×`, { tag: '@stress' }, async ({ page }, info) => {
    test.setTimeout(90_000);
    await page.setViewportSize({ width: 1440, height: 1000 });
    await openSkirmish(page);
    await page.getByTestId('map-preset').selectOption(`scenario:${id}`);
    await page.getByTestId('speed-4').click();
    await page.getByTestId('start-battle').click();
    await expect(page.getByTestId('battle-status')).toHaveText('RUNNING');
    // eslint-disable-next-line no-restricted-properties -- wall-clock throughput sample (ticks per real second)
    await page.waitForTimeout(WATCH_SECONDS * 1000);

    const { frames, errors } = await page.evaluate(() => {
      const worker = window.observedWorkers.at(-1)!;
      const start = worker.sent.findLast((m) => m.type === 'start');
      const battleId = start && start.type === 'start' ? start.battleId : -1;
      return {
        frames: worker.received.flatMap((m, i) =>
          m.type === 'compactSnapshot' && m.battleId === battleId
            ? [{ tick: m.tick, seconds: worker.times[i] / 1000 }]
            : [],
        ),
        errors: worker.received.filter((m) => m.type === 'error'),
      };
    });
    expect(errors, 'worker errors').toEqual([]);
    expect(frames.length, 'published frames').toBeGreaterThan(10);

    /** Simulated seconds per real second between two published frames. */
    const speed = (from: (typeof frames)[number], to: (typeof frames)[number]) =>
      ((to.tick - from.tick) * STEP_SECONDS) / (to.seconds - from.seconds);
    const windows: number[] = [];
    let from = frames[0];
    for (const frame of frames) {
      if (frame.seconds - from.seconds < WINDOW_SECONDS) continue;
      windows.push(speed(from, frame));
      from = frame;
    }
    const mean = speed(frames[0], frames.at(-1)!);
    const lowest = Math.min(mean, ...windows);
    await info.attach(`${id}-speed-at-4x`, {
      body: JSON.stringify({ mean, lowest, windows }, null, 2),
      contentType: 'application/json',
    });
    console.log(
      `${id} at 4×: mean ${mean.toFixed(2)}×, lowest ${WINDOW_SECONDS} s ${lowest.toFixed(2)}×, windows ${windows.map((w) => w.toFixed(1)).join(' ')}`,
    );
    expect(mean, 'keeps up with real time at least').toBeGreaterThan(1);
  });
}
