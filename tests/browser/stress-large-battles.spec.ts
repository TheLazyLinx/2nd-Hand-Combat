// @stress: a 128 x 128 protected-route map and the Bois-le-Comte and La Ferté 1914 battles in real Chromium WASM.
import { test, expect } from '@playwright/test';
import { observeWorkers, openSkirmish } from './helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

test(
  '128 by 128 mixed-terrain protected routes remain responsive through the real Worker',
  { tag: '@stress' },
  async ({ page }, info) => {
    test.setTimeout(90_000);
    await page.goto('/');
    await page.getByRole('button', { name: /MapMaker/ }).click();
    await expect(page.locator('.maker canvas')).toBeVisible();
    await expect
      .poll(() =>
        page.evaluate(() =>
          window.observedWorkers[0]?.received.some((message) => message.type === 'ready'),
        ),
      )
      .toBe(true);
    const document = await page.evaluate(() => {
      const ready = window.observedWorkers[0].received.find((message) => message.type === 'ready');
      if (!ready || ready.type !== 'ready') throw new Error('Catalog unavailable');
      const catalog = ready.catalog,
        width = 128,
        height = 128;
      const surfaces = Array.from({ length: width * height }, (_, i) => {
        const x = i % width,
          y = Math.floor(i / width);
        return y % 17 === 0
          ? 'road'
          : (x + y) % 11 === 0
            ? 'mud'
            : (x + y) % 13 === 0
              ? 'brush'
              : 'open';
      });
      const units = Array.from({ length: 16 }, (_, i) => ({
        id: i + 1,
        faction: i < 8 ? 0 : 1,
        definitionId: catalog.units[0].id,
        position: { x: i < 8 ? 57.5 : 69.5, y: 55.5 + (i % 8) * 2 },
        doctrine: { ...catalog.defaultDoctrine, routePreference: i % 2 ? 'protected' : 'fastest' },
      }));
      return {
        format: '2nd-hand-combat-scenario',
        schemaVersion: 1,
        name: 'Large mixed field',
        description: 'Performance scenario',
        scenario: {
          map: {
            width,
            height,
            surfaces,
            elevations: Array((width + 1) * (height + 1)).fill(0),
            obstacles: [],
            patrol: [],
          },
          seed: catalog.defaultSeed,
          factions: [0, 1],
          units,
          timeLimit: catalog.defaultTimeLimit,
        },
      };
    });
    await page.locator('input[type=file]').setInputFiles({
      name: 'large.json',
      mimeType: 'application/json',
      buffer: Buffer.from(JSON.stringify(document)),
    });
    await expect(async () => {
      const guard = page.getByRole('dialog', { name: 'Unsaved changes' });
      if (await guard.isVisible())
        await guard.getByRole('button', { name: 'Discard', exact: true }).click();
      await expect(page.getByLabel('Name', { exact: true })).toHaveValue('Large mixed field');
    }).toPass({ timeout: 30_000 });
    await info.attach('editor-fit', { body: await page.screenshot(), contentType: 'image/png' });
    await page.getByRole('button', { name: 'Zoom in' }).click();
    await info.attach('editor-zoom', { body: await page.screenshot(), contentType: 'image/png' });
    await page.getByRole('button', { name: 'Fit map' }).click();
    await expect(page.getByRole('button', { name: 'Test battle' })).toBeEnabled({
      timeout: 30_000,
    });
    await page.getByRole('button', { name: 'Test battle' }).click();
    await expect(page.getByTestId('battle-status')).toHaveText('SETUP');
    await expect(page.locator('.field-meta')).toContainText(/128\s*\D\s*128/);
    await info.attach('battle-fit', { body: await page.screenshot(), contentType: 'image/png' });
    await page.getByRole('button', { name: 'Zoom in' }).click();
    await info.attach('battle-zoom', { body: await page.screenshot(), contentType: 'image/png' });
    await page.getByRole('button', { name: 'Fit map' }).click();
    await page.getByTestId('start-battle').click();
    await expect(page.getByTestId('battle-status')).toHaveText('RUNNING');
    const frameGaps = await page.evaluate(
      () =>
        new Promise<number[]>((resolve) => {
          const gaps: number[] = [];
          let previous = 0;
          const start = performance.now();
          function frame(now: number) {
            if (previous) gaps.push(now - previous);
            previous = now;
            if (now - start < 10_000) requestAnimationFrame(frame);
            else resolve(gaps);
          }
          requestAnimationFrame(frame);
        }),
    );
    frameGaps.sort((a, b) => a - b);
    // CI main-thread responsiveness guards (headless Chromium software compositing; NOT 60 fps
    // reference-machine acceptance). Real WASM Worker step latencies are asserted separately below.
    const frameP95Ms = frameGaps[Math.floor(frameGaps.length * 0.95)];
    const frameMaxMs = Math.max(...frameGaps);
    expect(frameP95Ms, 'CI main-thread frame p95 responsiveness guard').toBeLessThan(100);
    expect(frameMaxMs, 'CI main-thread frame max stall guard').toBeLessThan(750);
    const { timing, stepStats } = await page.evaluate(() => {
      const worker = window.observedWorkers.at(-1)!;
      const timing = worker.received.flatMap((message, i) =>
        message.type === 'snapshot' ? [{ tick: message.snapshot.tick, time: worker.times[i] }] : [],
      );
      let totalSteps = 0;
      let totalMs = 0;
      let worstBatchMs = 0;
      const batchMeans: number[] = [];
      for (const message of worker.received) {
        if (
          (message.type === 'snapshot' || message.type === 'compactSnapshot') &&
          message.stepTiming &&
          message.stepTiming.steps > 0
        ) {
          totalSteps += message.stepTiming.steps;
          totalMs += message.stepTiming.totalMs;
          if (message.stepTiming.worstBatchMs > worstBatchMs) {
            worstBatchMs = message.stepTiming.worstBatchMs;
          }
          batchMeans.push(message.stepTiming.totalMs / message.stepTiming.steps);
        }
      }
      batchMeans.sort((a, b) => a - b);
      return {
        timing,
        stepStats: {
          samples: batchMeans.length,
          totalSteps,
          meanStepMs: totalSteps > 0 ? totalMs / totalSteps : 0,
          p95BatchStepMs: batchMeans[Math.floor(batchMeans.length * 0.95)] ?? 0,
          worstBatchMs,
        },
      };
    });
    await info.attach('128x128-mixed-performance', {
      body: JSON.stringify(
        {
          ciMainThreadGuards: { frameP95Ms, frameMaxMs },
          workerStepLatency: stepStats,
        },
        null,
        2,
      ),
      contentType: 'application/json',
    });
    expect(stepStats.samples, 'real Worker step timing samples').toBeGreaterThan(10);
    // ADR 0001 hard stall ceiling (<250 ms) + real-time Worker step mean (<50 ms budget).
    expect(stepStats.worstBatchMs, 'ADR 0001 hard worker stall ceiling (<250 ms)').toBeLessThan(
      250,
    );
    expect(
      stepStats.meanStepMs,
      'Worker mean step must stay below 50 ms real-time budget',
    ).toBeLessThan(50);
    expect(timing.length).toBeGreaterThan(10);
    const first = timing[0],
      last = timing.at(-1)!;
    expect((last.tick - first.tick) / ((last.time - first.time) / 1000)).toBeGreaterThanOrEqual(16);
    const perTick = timing
      .slice(1)
      .map(
        (sample, i) => (sample.time - timing[i].time) / Math.max(1, sample.tick - timing[i].tick),
      )
      .sort((a, b) => a - b);
    expect(perTick[Math.floor(perTick.length * 0.95)]).toBeLessThan(100);
    const gaps = timing.slice(1).map((sample, i) => sample.time - timing[i].time);
    expect(Math.max(...gaps)).toBeLessThan(750);
  },
);

// The two largest built-in 1914 battles: *Bois-le-Comte* (82 soldiers) and *La Ferté*
// (63 soldiers and three crewed heavy MGs, Sprint G Phase 43).
const WASM_BATTLES = [
  { id: 'bois-le-comte-1914', name: 'Bois-le-Comte' },
  { id: 'la-ferte-1914', name: 'La Ferté' },
];

for (const { id, name } of WASM_BATTLES) {
  test(
    `${name} 1914 runs in real Chromium WASM with measurable step latency and responsive frames`,
    { tag: '@stress' },
    async ({ page }, testInfo) => {
      test.setTimeout(120_000);
      await page.setViewportSize({ width: 1440, height: 900 });
      await openSkirmish(page);
      await page.getByTestId('map-preset').selectOption(`scenario:${id}`);
      await expect(page.getByTestId('start-battle')).toBeEnabled();

      await page.evaluate(() => {
        const state = { previous: performance.now(), gaps: [] as number[], active: true };
        (window as unknown as { frameProbe: typeof state }).frameProbe = state;
        const frame = (now: number) => {
          state.gaps.push(now - state.previous);
          state.previous = now;
          if (state.active) requestAnimationFrame(frame);
        };
        requestAnimationFrame(frame);
      });

      await page.getByTestId('start-battle').click();
      const samples: { wallMs: number; tick: number }[] = [];
      const started = Date.now();
      for (let second = 0; second < 12; second++) {
        // Wall-clock throughput sampling (ticks per real second), not a wait for a condition.
        await page.waitForTimeout(1000);
        const progress = await page.evaluate(() => {
          const worker = window.observedWorkers.at(-1)!;
          const start = worker.sent.findLast((m) => m.type === 'start');
          const activeBattleId = start && start.type === 'start' ? start.battleId : -1;
          const snaps = worker.received.filter(
            (m) =>
              (m.type === 'compactSnapshot' || m.type === 'snapshot') &&
              m.battleId === activeBattleId,
          );
          const last = snaps.at(-1);
          if (!last) return { tick: 0, finished: false };
          return last.type === 'compactSnapshot'
            ? { tick: last.tick, finished: last.result !== null }
            : { tick: last.snapshot.tick, finished: last.snapshot.result !== null };
        });
        samples.push({ wallMs: Date.now() - started, tick: progress.tick });
        if (progress.finished) break;
      }

      const frames = await page.evaluate(() => {
        const probe = (window as unknown as { frameProbe: { active: boolean; gaps: number[] } })
          .frameProbe;
        probe.active = false;
        const sorted = probe.gaps.sort((a, b) => a - b);
        return {
          max: sorted.at(-1) ?? Infinity,
          p95: sorted[Math.floor(sorted.length * 0.95)] ?? Infinity,
        };
      });

      const stats = await page.evaluate(() => {
        const worker = window.observedWorkers.at(-1)!;
        const start = worker.sent.findLast((m) => m.type === 'start');
        const activeBattleId = start && start.type === 'start' ? start.battleId : -1;
        const errors = worker.received.filter(
          (m) => m.type === 'error' && (m.battleId === undefined || m.battleId === activeBattleId),
        );
        const behindEvents = worker.received.filter(
          (m) => m.type === 'performance' && m.battleId === activeBattleId && m.behindRealTime,
        ).length;
        let totalSteps = 0;
        let totalMs = 0;
        let worstBatchMs = 0;
        let samplesCount = 0;
        const perStepMeans: number[] = [];
        let firstSnapTime: number | null = null;
        let lastSnapTime: number | null = null;
        let finalTick = 0;
        let finishedReason: string | null = null;
        for (let i = 0; i < worker.received.length; i++) {
          const m = worker.received[i];
          if (
            (m.type === 'snapshot' || m.type === 'compactSnapshot') &&
            m.battleId === activeBattleId
          ) {
            if (firstSnapTime === null) firstSnapTime = worker.times[i];
            lastSnapTime = worker.times[i];
            finalTick = m.type === 'compactSnapshot' ? m.tick : m.snapshot.tick;
            const res = m.type === 'compactSnapshot' ? m.result : m.snapshot.result;
            if (res) finishedReason = res.reason;
            if (m.stepTiming && m.stepTiming.steps > 0) {
              totalSteps += m.stepTiming.steps;
              totalMs += m.stepTiming.totalMs;
              perStepMeans.push(m.stepTiming.totalMs / m.stepTiming.steps);
              if (m.stepTiming.worstBatchMs > worstBatchMs) {
                worstBatchMs = m.stepTiming.worstBatchMs;
              }
              samplesCount++;
            }
          }
        }
        perStepMeans.sort((a, b) => a - b);
        const pct = (p: number) =>
          perStepMeans.length > 0
            ? perStepMeans[Math.min(perStepMeans.length - 1, Math.floor(perStepMeans.length * p))]
            : 0;
        const activeWallMs =
          firstSnapTime !== null && lastSnapTime !== null ? lastSnapTime - firstSnapTime : 0;
        return {
          errors,
          behindEvents,
          activeWallMs,
          finalTick,
          finishedReason,
          samplesCount,
          totalSteps,
          meanStepMs: totalSteps > 0 ? totalMs / totalSteps : 0,
          p95StepMs: pct(0.95),
          p99StepMs: pct(0.99),
          worstBatchMs,
          ticksPerSec: activeWallMs > 0 ? (finalTick * 1000) / activeWallMs : 0,
        };
      });

      await testInfo.attach(`${id}-wasm-performance`, {
        body: JSON.stringify({ samples, frames, stats }, null, 2),
        contentType: 'application/json',
      });
      console.log(
        `${id} (WASM): tick ${stats.finalTick} (${(stats.finalTick * 0.05).toFixed(1)} s sim, ${stats.ticksPerSec.toFixed(1)} ticks/s, reason=${stats.finishedReason ?? 'running'}), step mean ${stats.meanStepMs.toFixed(2)} ms, p95 ${stats.p95StepMs.toFixed(2)} ms, p99 ${stats.p99StepMs.toFixed(2)} ms, worst batch ${stats.worstBatchMs.toFixed(2)} ms, behind=${stats.behindEvents}, frame p95 ${frames.p95.toFixed(1)} ms, max ${frames.max.toFixed(1)} ms`,
      );

      expect(stats.errors, `${name} worker errors`).toEqual([]);
      expect(stats.samplesCount, `${name} step timing samples`).toBeGreaterThan(10);
      expect(stats.totalSteps, `${name} simulated ticks`).toBeGreaterThan(50);
      expect(
        stats.worstBatchMs,
        `${name} ADR 0001 hard worker stall ceiling (<250 ms)`,
      ).toBeLessThan(250);
      expect(frames.p95, `${name} CI p95 frame gap responsiveness guard`).toBeLessThan(100);
      expect(frames.max, `${name} CI maximum frame gap stall guard`).toBeLessThan(750);
    },
  );
}
