// @stress: sixteen-soldier presets, with and without protected routes, through the real Worker.
import { test, expect } from '@playwright/test';
import { latestSnapshot, observeWorkers, openSkirmish, place } from './helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

test(
  'each preset sustains sixteen units without prolonged worker or frame stalls',
  { tag: '@stress' },
  async ({ page }, testInfo) => {
    test.setTimeout(240_000);
    await page.setViewportSize({ width: 1440, height: 900 });
    await openSkirmish(page);
    for (const id of ['training', 'ridge', 'woodland']) {
      await page.getByTestId('map-preset').selectOption(id);
      // Place forces with wide spacing so 16-unit combat starts promptly and sustains the full
      // 8-second real-time stress window. On Ridge, half engage north-south across the ridge
      // slopes while the other half advance across the central crest.
      for (let i = 0; i < 16; i++) {
        const faction = i < 8 ? 0 : 1;
        const slot = i % 8;
        const [x, y] =
          id === 'ridge'
            ? slot < 4
              ? [48.5 + slot * 10, faction === 0 ? 4.5 : 75.5]
              : [faction === 0 ? 18.5 : 110.5, 16.5 + (slot - 4) * 14]
            : [faction === 0 ? 12.5 : 115.5, 12.5 + slot * 8];
        await place(page, faction, x, y);
      }
      await page.screenshot({ path: testInfo.outputPath(`${id}-wide.png`), fullPage: true });
      if (id === 'ridge') {
        await page.setViewportSize({ width: 900, height: 900 });
        await expect
          .poll(() =>
            page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth),
          )
          .toBe(true);
        await page.screenshot({ path: testInfo.outputPath(`${id}-narrow.png`), fullPage: true });
        await page.setViewportSize({ width: 1440, height: 900 });
      }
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
      const started = Date.now();
      const samples: { wallMs: number; tick: number }[] = [];
      for (let second = 0; second < 8; second++) {
        // Wall-clock throughput sampling (ticks per real second), not a wait for a condition.
        await page.waitForTimeout(1000);
        const snap = await latestSnapshot(page);
        samples.push({
          wallMs: Date.now() - started,
          tick: snap?.tick ?? 0,
        });
        if (snap?.result) break;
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
      const { errors, stepStats, activeWallMs } = await page.evaluate(() => {
        const worker = window.observedWorkers.at(-1)!;
        const start = worker.sent.findLast((m) => m.type === 'start');
        const activeBattleId = start && start.type === 'start' ? start.battleId : -1;
        const errors = worker.received.filter(
          (m) => m.type === 'error' && (m.battleId === undefined || m.battleId === activeBattleId),
        );
        let totalSteps = 0;
        let totalMs = 0;
        let worstBatchMs = 0;
        let samplesCount = 0;
        let firstSnapTime: number | null = null;
        let lastSnapTime: number | null = null;
        for (let i = 0; i < worker.received.length; i++) {
          const m = worker.received[i];
          if (
            (m.type === 'snapshot' || m.type === 'compactSnapshot') &&
            m.battleId === activeBattleId
          ) {
            if (firstSnapTime === null) firstSnapTime = worker.times[i];
            lastSnapTime = worker.times[i];
            if (m.stepTiming && m.stepTiming.steps > 0) {
              totalSteps += m.stepTiming.steps;
              totalMs += m.stepTiming.totalMs;
              if (m.stepTiming.worstBatchMs > worstBatchMs) {
                worstBatchMs = m.stepTiming.worstBatchMs;
              }
              samplesCount++;
            }
          }
        }
        return {
          errors,
          activeWallMs:
            firstSnapTime !== null && lastSnapTime !== null ? lastSnapTime - firstSnapTime : 0,
          stepStats: {
            samples: samplesCount,
            totalSteps,
            meanStepMs: totalSteps > 0 ? totalMs / totalSteps : 0,
            worstBatchMs,
          },
        };
      });
      const shots =
        (await latestSnapshot(page))?.units.reduce((total, unit) => total + unit.shotsFired, 0) ??
        0;
      const last = samples.at(-1)!;
      const measuredWallMs = activeWallMs > 0 ? activeWallMs : last.wallMs;
      await testInfo.attach(`${id}-performance`, {
        body: JSON.stringify(
          { samples, measuredWallMs, frames, stepStats, errors, shots },
          null,
          2,
        ),
        contentType: 'application/json',
      });
      console.log(
        `${id}: tick ${last.tick}, active wall ${measuredWallMs.toFixed(0)} ms, worker step mean ${stepStats.meanStepMs.toFixed(2)} ms / worst batch ${stepStats.worstBatchMs.toFixed(2)} ms, frame p95 ${frames.p95.toFixed(1)} ms, max ${frames.max.toFixed(1)} ms`,
      );
      expect(errors, `${id} worker errors`).toEqual([]);
      expect(shots, `${id} combat activity`).toBeGreaterThan(0);
      expect(stepStats.samples, `${id} real Worker step timing samples`).toBeGreaterThan(10);
      // ADR 0001 hard Worker stall ceiling (<250 ms); reference-machine 5/20/40 ms targets are
      // enforced via native proxy budgets (`npm run bench:rust:check`).
      expect(
        stepStats.worstBatchMs,
        `${id} ADR 0001 hard worker stall ceiling (<250 ms)`,
      ).toBeLessThan(250);
      expect(last.tick, `${id} worker progression`).toBeGreaterThan((measuredWallMs / 50) * 0.8);
      // CI main-thread responsiveness guards (software compositing; not 60 fps hardware acceptance).
      expect(frames.p95, `${id} CI p95 frame gap responsiveness guard`).toBeLessThan(100);
      expect(frames.max, `${id} CI maximum frame gap stall guard`).toBeLessThan(750);
      await page.getByTestId('reset-battle').click();
    }
  },
);

test(
  'protected routes sustain sixteen units on each preset',
  { tag: '@stress' },
  async ({ page }, testInfo) => {
    test.setTimeout(90_000);
    await openSkirmish(page);
    const measurements = await page.evaluate(async () => {
      const { worker, received } = window.observedWorkers.at(-1)!;
      const ready = received.find((message) => message.type === 'ready');
      if (!ready || ready.type !== 'ready') throw new Error('Missing catalog');
      const catalog = ready.catalog;
      const measurements: {
        id: string;
        wallMs: number;
        tick: number;
        finished: boolean;
        workerStepMeanMs: number;
        workerStepWorstBatchMs: number;
        workerStepSamples: number;
        errors: string[];
      }[] = [];
      for (const [index, preset] of catalog.maps.entries()) {
        const battleId = 100 + 2 * index;
        const scenario = {
          map: preset.map,
          seed: 1,
          factions: catalog.defaultFactions,
          loadouts: [],
          timeLimit: 180,
          units: Array.from({ length: 16 }, (_, i) => ({
            id: i + 1,
            faction: i < 8 ? 0 : 1,
            definitionId: catalog.units[0].id,
            position: { x: i < 8 ? 56.5 : 71.5, y: 20.5 + (i % 8) * 5 },
            doctrine: { ...catalog.defaultDoctrine, routePreference: 'protected' as const },
          })),
        };
        const started = performance.now();
        worker.postMessage({ type: 'start', battleId, scenario });
        await new Promise<void>((resolve) => {
          const timer = setTimeout(done, 8000);
          function done() {
            clearTimeout(timer);
            worker.removeEventListener('message', onMessage);
            resolve();
          }
          function onMessage(event: MessageEvent) {
            if (
              event.data.battleId === battleId &&
              (event.data.type === 'result' || event.data.type === 'error')
            )
              done();
          }
          worker.addEventListener('message', onMessage);
        });
        const wallMs = performance.now() - started;
        const snaps = received.filter(
          (message) =>
            (message.type === 'snapshot' || message.type === 'compactSnapshot') &&
            message.battleId === battleId,
        );
        const latest = snaps.at(-1);
        let totalSteps = 0;
        let totalStepMs = 0;
        let worstBatchMs = 0;
        let timingSamples = 0;
        for (const msg of snaps) {
          if (
            (msg.type === 'snapshot' || msg.type === 'compactSnapshot') &&
            msg.stepTiming &&
            msg.stepTiming.steps > 0
          ) {
            totalSteps += msg.stepTiming.steps;
            totalStepMs += msg.stepTiming.totalMs;
            if (msg.stepTiming.worstBatchMs > worstBatchMs) {
              worstBatchMs = msg.stepTiming.worstBatchMs;
            }
            timingSamples++;
          }
        }
        const errors = received
          .filter((message) => message.type === 'error' && message.battleId === battleId)
          .map((message) => (message.type === 'error' ? message.message : ''));
        measurements.push({
          id: preset.id,
          wallMs,
          tick:
            latest?.type === 'snapshot'
              ? latest.snapshot.tick
              : latest?.type === 'compactSnapshot'
                ? latest.tick
                : 0,
          finished: received.some(
            (message) => message.type === 'result' && message.battleId === battleId,
          ),
          workerStepMeanMs: totalSteps > 0 ? totalStepMs / totalSteps : 0,
          workerStepWorstBatchMs: worstBatchMs,
          workerStepSamples: timingSamples,
          errors,
        });
        worker.postMessage({ type: 'reset', battleId: battleId + 1 });
      }
      return measurements;
    });
    await testInfo.attach('protected-route-performance', {
      body: JSON.stringify(measurements, null, 2),
      contentType: 'application/json',
    });
    for (const result of measurements) {
      console.log(
        `${result.id} protected: tick ${result.tick}, wall ${result.wallMs.toFixed(0)} ms, worker step mean ${result.workerStepMeanMs.toFixed(2)} ms / worst batch ${result.workerStepWorstBatchMs.toFixed(2)} ms, finished ${result.finished}`,
      );
      expect(result.errors, `${result.id} protected worker errors`).toEqual([]);
      expect(result.workerStepSamples, `${result.id} worker step samples`).toBeGreaterThan(0);
      // ADR 0001 hard stall ceiling (Never > 250 ms); reference-laptop 5/20/40 ms targets are
      // tracked via native proxy budgets (`sim-bench bench --check-budgets`) and attached metrics.
      expect(
        result.workerStepWorstBatchMs,
        `${result.id} ADR 0001 hard worker stall ceiling (<250 ms)`,
      ).toBeLessThan(250);
      if (!result.finished)
        expect(result.tick, `${result.id} protected worker progression`).toBeGreaterThan(
          (result.wallMs / 50) * 0.8,
        );
    }
  },
);
