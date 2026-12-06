import { test, expect } from '@playwright/test';
import { CompactSnapshotView } from '../../apps/web/src/lib/compact-snapshot';
import { clickMap, latestSnapshot, observeWorkers, openSkirmish, place } from './helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

test('splash exposes the supported modes and session options', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByRole('button', { name: /Campaign/ })).toBeDisabled();
  await expect(page.getByRole('button', { name: /Puzzles/ })).toBeDisabled();
  await page.getByRole('button', { name: /Options/ }).click();
  await page.getByRole('checkbox', { name: 'Show' }).uncheck();
  await page.getByRole('button', { name: /Back/ }).click();
  await page.getByRole('button', { name: /Options/ }).click();
  await expect(page.getByRole('checkbox', { name: 'Show' })).not.toBeChecked();
  await page.getByRole('button', { name: 'Enter fullscreen' }).click();
  await expect.poll(() => page.evaluate(() => !!document.fullscreenElement)).toBe(true);
  await page.getByRole('button', { name: 'Exit fullscreen' }).click();
  await expect.poll(() => page.evaluate(() => !!document.fullscreenElement)).toBe(false);
});

test('setup validates walls and overlap through Rust and keeps per-soldier doctrine', async ({
  page,
}) => {
  await openSkirmish(page);
  await expect(page.getByTestId('start-battle')).toBeDisabled();
  await page.getByTestId('add-soldier-0').click();
  await page.getByTestId('choose-infantry').click();
  await clickMap(page, 62.5, 20.5);
  await expect(page.getByRole('alert')).toContainText(/open ground/);
  await clickMap(page, 10.5, 20.5);
  await expect(page.getByTestId('selected-unit')).toBeVisible();
  await page.getByTestId('engagement-distance').fill('5');
  await page.getByTestId('fallback-hp').fill('65');
  await page.getByTestId('position-preference').selectOption('cover');
  await page.getByTestId('route-preference').selectOption('protected');
  await page.getByTestId('add-soldier-1').click();
  await page.getByTestId('choose-infantry').click();
  await clickMap(page, 10.5, 20.5);
  await expect(page.getByRole('alert')).toContainText(/overlap/);
  await clickMap(page, 30.5, 20.5);
  await expect(page.getByTestId('engagement-distance')).toHaveValue('100');
  await expect(page.getByTestId('start-battle')).toBeEnabled();
  await page
    .getByTestId('faction-0')
    .getByRole('button', { name: /Infantry #1/ })
    .click();
  await expect(page.getByTestId('engagement-distance')).toHaveValue('5');
  await expect(page.getByTestId('fallback-hp')).toHaveValue('65');
  await expect(page.getByTestId('position-preference')).toHaveValue('cover');
  await expect(page.getByTestId('route-preference')).toHaveValue('protected');
});

test(
  'real WASM moves and damages units; pause freezes time and reset restores setup',
  { tag: '@smoke' },
  async ({ page }) => {
    await openSkirmish(page);
    await place(page, 0, 2.5, 2.5);
    await page.getByTestId('engagement-distance').fill('4');
    await page.getByTestId('fallback-hp').fill('0');
    await place(page, 1, 12.5, 2.5);
    await page.getByTestId('fallback-hp').fill('0');
    await page.getByTestId('start-battle').click();
    await expect
      .poll(async () => (await latestSnapshot(page))?.units[0].position.x)
      .toBeGreaterThan(2.5);
    await expect
      .poll(async () => (await latestSnapshot(page))?.units.some((unit) => unit.hp < 100), {
        timeout: 12_000,
      })
      .toBe(true);
    await page.getByTestId('pause-battle').click();
    await expect(page.getByTestId('battle-status')).toHaveText('PAUSED');
    const paused = await latestSnapshot(page);
    await page.waitForTimeout(350); // Assert an actual frozen interval, not merely the pause label.
    expect(await latestSnapshot(page)).toEqual(paused);
    await page.getByTestId('resume-battle').click();
    await expect.poll(async () => (await latestSnapshot(page))?.tick).toBeGreaterThan(paused!.tick);
    await page.getByTestId('reset-battle').click();
    await expect(page.getByTestId('battle-status')).toHaveText('SETUP');
    await page
      .getByTestId('faction-0')
      .getByRole('button', { name: /Infantry #1/ })
      .click();
    await expect(page.getByTestId('engagement-distance')).toHaveValue('4');
    await expect(page.getByTestId('faction-0')).toContainText('100 HP');
    // An old result delivered after reset must not replace the current setup.
    await page.evaluate(() => {
      window.observedWorkers.at(-1)!.worker.dispatchEvent(
        new MessageEvent('message', {
          data: {
            type: 'result',
            battleId: 1,
            result: { winner: 0, reason: 'elimination', elapsed: 1, factions: [] },
          },
        }),
      );
    });
    await expect(page.getByTestId('battle-status')).toHaveText('SETUP');
    await page.getByTestId('start-battle').click();
    await expect
      .poll(() =>
        page.evaluate(() => {
          const starts = window.observedWorkers
            .at(-1)!
            .sent.filter((message) => message.type === 'start');
          return (
            starts.length === 2 &&
            JSON.stringify(starts[0].scenario) === JSON.stringify(starts[1].scenario)
          );
        }),
      )
      .toBe(true);
  },
);

test(
  'changing doctrine changes the first firing position in the same setup',
  { tag: '@smoke' },
  async ({ page }) => {
    await openSkirmish(page);
    await place(page, 0, 10.5, 20.5);
    await page.getByTestId('engagement-distance').fill('15');
    await page.getByTestId('fallback-hp').fill('0');
    await place(page, 1, 22.5, 20.5);
    await page.getByTestId('engagement-distance').fill('6');
    await page.getByTestId('fallback-hp').fill('0');
    await page.getByTestId('start-battle').click();
    await expect
      .poll(async () => (await latestSnapshot(page))?.units[0].shotsFired, { timeout: 10_000 })
      .toBeGreaterThan(0);
    const firstLongRangeX = await page.evaluate(() => {
      const message = window.observedWorkers
        .at(-1)!
        .received.find((m) => m.type === 'snapshot' && m.snapshot.units[0].shotsFired > 0);
      return message?.type === 'snapshot' ? message.snapshot.units[0].position.x : NaN;
    });
    await page.getByTestId('reset-battle').click();
    await page
      .getByTestId('faction-0')
      .getByRole('button', { name: /Infantry #1/ })
      .click();
    await page.getByTestId('engagement-distance').fill('6');
    await page.getByTestId('start-battle').click();
    await expect
      .poll(
        () =>
          page.evaluate(() =>
            window.observedWorkers
              .at(-1)!
              .received.some(
                (m) =>
                  m.type === 'snapshot' && m.battleId === 3 && m.snapshot.units[0].shotsFired > 0,
              ),
          ),
        { timeout: 12_000 },
      )
      .toBe(true);
    const firstShortRangeX = await page.evaluate(() => {
      const message = window.observedWorkers
        .at(-1)!
        .received.find(
          (m) => m.type === 'snapshot' && m.battleId === 3 && m.snapshot.units[0].shotsFired > 0,
        );
      return message?.type === 'snapshot' ? message.snapshot.units[0].position.x : NaN;
    });
    expect(firstShortRangeX).toBeGreaterThan(firstLongRangeX + 1);
  },
);

test('an elimination result is displayed and can be reset', async ({ page }) => {
  await openSkirmish(page);
  await place(page, 0, 2.5, 2.5);
  await page.getByTestId('fallback-hp').fill('0');
  await place(page, 1, 7.5, 2.5);
  await page.getByTestId('fallback-hp').fill('0');
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('FINISHED', { timeout: 20_000 });
  await expect(page.getByText('AFTER ACTION REPORT')).toBeVisible();
  await expect(page.getByText(/survivors \/ .*casualties/).first()).toBeVisible();
  await page.getByTestId('reset-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('SETUP');
});

test('leaving and reopening terminates the old Worker and starts empty', async ({ page }) => {
  await openSkirmish(page);
  await place(page, 0, 2.5, 2.5);
  await page.getByRole('button', { name: /Main menu/ }).click();
  await page.getByRole('button', { name: /01 Skirmish/ }).click();
  await expect(page.getByTestId('battle-status')).toHaveText('SETUP');
  await expect(page.getByTestId('faction-0')).toContainText('0 / 100');
  expect(
    await page.evaluate(() => window.observedWorkers.map((worker) => worker.terminated)),
  ).toEqual([true, false]);
});

test('WASM initialization failure is visible and retry recovers', async ({ page }) => {
  await page.route('**/*.wasm', (route) => route.abort());
  await page.goto('/');
  await page.getByRole('button', { name: /01 Skirmish/ }).click();
  await expect(page.getByRole('alert')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Retry' })).toBeVisible();
  await page.unroute('**/*.wasm');
  await page.getByRole('button', { name: 'Retry' }).click();
  await expect(page.getByTestId('battle-status')).toHaveText('SETUP');
});

test(
  'the real production Worker validates input and ends at simulation time limit',
  { tag: '@smoke' },
  async ({ page }) => {
    await openSkirmish(page);
    const messages = await page.evaluate(async () => {
      const { worker, received } = window.observedWorkers.at(-1)!;
      const ready = received.find((message) => message.type === 'ready');
      if (!ready || ready.type !== 'ready') throw new Error('No catalog from Rust');
      const scenario = {
        map: {
          width: 32,
          height: 20,
          surfaces: Array(640).fill('open'),
          elevations: Array(693).fill(0),
          obstacles: [],
          patrol: [],
        },
        seed: 1,
        factions: ready.catalog.defaultFactions,
        loadouts: [],
        timeLimit: 1,
        units: [0, 1].map((faction) => ({
          id: faction + 1,
          faction,
          definitionId: 'infantry',
          position: { x: faction ? 30.5 : 1.5, y: 1.5 },
          doctrine: { ...ready.catalog.defaultDoctrine },
        })),
      };
      return await new Promise<Window['observedWorkers'][number]['received']>((resolve, reject) => {
        const timer = setTimeout(
          () => reject(new Error('Worker timeout test did not finish')),
          5000,
        );
        worker.addEventListener('message', function handler(event) {
          if (event.data.type === 'result') {
            clearTimeout(timer);
            worker.removeEventListener('message', handler);
            resolve(received);
          }
        });
        worker.postMessage({
          type: 'validate',
          requestId: 999,
          forStart: true,
          scenario: { ...scenario, units: [] },
        });
        worker.postMessage({ type: 'start', battleId: 100, scenario });
      });
    });
    const validation = messages.find((m) => m.type === 'validation' && m.requestId === 999);
    expect(validation?.type === 'validation' && validation.validation.valid).toBe(false);
    const result = messages.find((m) => m.type === 'result');
    expect(result?.type === 'result' && result.result).toMatchObject({
      winner: null,
      reason: 'timeout',
      elapsed: 1,
    });
    expect(messages.filter((m) => m.type === 'result')).toHaveLength(1);
  },
);

test('map selection clears deployment and exposes authoritative terrain inspection', async ({
  page,
}) => {
  await openSkirmish(page);
  await expect(page.getByTestId('map-preset')).toHaveValue('training');
  await place(page, 0, 2.5, 2.5);
  await page.getByTestId('map-preset').selectOption('woodland');
  await expect(page.getByTestId('faction-0')).toContainText('0 / 100');
  await page.getByLabel('Inspect column').fill('24');
  await page.getByLabel('Inspect row').fill('12');
  await expect(page.getByTestId('terrain-readout')).toContainText('Woodland');
  await expect(page.getByTestId('terrain-readout')).toContainText('movement x0.70');
  await place(page, 0, 10.5, 20.5);
  await page.getByTestId('route-preference').selectOption('protected');
  await page.getByTestId('fallback-hp').fill('0');
  await place(page, 1, 20.5, 20.5);
  await page.getByTestId('fallback-hp').fill('0');
  await page.getByTestId('start-battle').click();
  await expect
    .poll(async () => (await latestSnapshot(page))?.tick ?? 0, { timeout: 10_000 })
    .toBeGreaterThan(20);
  await page
    .getByTestId('faction-0')
    .getByRole('button', { name: /Infantry #1/ })
    .click();
  await expect(page.getByTestId('unit-terrain-status')).toContainText(/revealed/i);
  await page.getByTestId('reset-battle').click();
  await expect(page.getByTestId('map-preset')).toHaveValue('woodland');
  await page
    .getByTestId('faction-0')
    .getByRole('button', { name: /Infantry #1/ })
    .click();
  await expect(page.getByTestId('route-preference')).toHaveValue('protected');
});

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

test('real Workers apply terrain movement and sight and reject malformed terrain', async ({
  page,
}) => {
  test.setTimeout(30_000);
  await openSkirmish(page);
  const observations = await page.evaluate(async () => {
    const original = window.observedWorkers.at(-1)!;
    const ready = original.received.find((m) => m.type === 'ready');
    if (!ready || ready.type !== 'ready') throw new Error('Missing catalog');
    const catalog = ready.catalog;
    const makeMap = (surface: string) => ({
      width: 32,
      height: 20,
      surfaces: Array(640).fill(surface),
      elevations: Array(693).fill(0),
      obstacles: [] as {
        x: number;
        y: number;
        width: number;
        height: number;
        heightMetres: number;
      }[],
      patrol: [{ x: 8.5, y: 5.5 }],
    });
    const makeScenario = (map: ReturnType<typeof makeMap>, near: boolean) => ({
      map,
      seed: 1,
      factions: catalog.defaultFactions,
      loadouts: [],
      timeLimit: 180,
      units: [0, 1].map((faction) => ({
        id: faction + 1,
        faction,
        definitionId: catalog.units[0].id,
        position: { x: faction ? (near ? 7.5 : 28.5) : 3.5, y: faction && !near ? 18.5 : 5.5 },
        doctrine: { ...catalog.defaultDoctrine },
      })),
    });
    const road = makeMap('road'),
      mud = makeMap('mud'),
      clear = makeMap('open'),
      wall = makeMap('open'),
      ridge = makeMap('open');
    // Wall isolates the distant foe on road/mud so unit 0 patrols across the surface instead of engaging.
    for (const m of [road, mud]) {
      m.obstacles.push({
        x: 15,
        y: 0,
        width: 1,
        height: 20,
        heightMetres: catalog.fullObstacleHeight,
      });
    }
    wall.obstacles.push({
      x: 5,
      y: 5,
      width: 1,
      height: 1,
      heightMetres: catalog.fullObstacleHeight,
    });
    for (let y = 0; y <= 20; y++) ridge.elevations[y * 33 + 5] = 4;
    const scenarios = [
      makeScenario(road, false),
      makeScenario(mud, false),
      makeScenario(clear, true),
      makeScenario(wall, true),
      makeScenario(ridge, true),
    ];
    const workers = scenarios.map(() => new Worker(original.url, { type: 'module' }));
    try {
      const run = (worker: Worker, scenario: unknown, index: number) =>
        new Promise<{ x: number; target: number | null }>((resolve, reject) => {
          const timeout = setTimeout(
            () => reject(new Error(`Terrain worker ${index} timed out`)),
            7000,
          );
          worker.addEventListener('message', (event) => {
            const message = event.data;
            if (message.type === 'ready')
              worker.postMessage({ type: 'start', battleId: 1, scenario });
            else if (message.type === 'error') {
              clearTimeout(timeout);
              reject(new Error(message.message));
            } else if (
              message.type === 'snapshot' &&
              message.snapshot.tick >= (index < 2 ? 45 : 2)
            ) {
              clearTimeout(timeout);
              resolve({
                x: message.snapshot.units[0].position.x,
                target: message.snapshot.units[0].targetId,
              });
            }
          });
          worker.postMessage({ type: 'initialize' });
        });
      const values = await Promise.all(
        workers.map((worker, index) => run(worker, scenarios[index], index)),
      );
      const invalid = makeScenario(makeMap('open'), false);
      invalid.map.elevations.pop();
      const badSurface = makeScenario(makeMap('unknown'), false);
      const errors = await Promise.all(
        [invalid, badSurface].map(
          (scenario, index) =>
            new Promise<string>((resolve, reject) => {
              const requestId = 900 + index;
              const timeout = setTimeout(() => reject(new Error('Validation timeout')), 5000);
              const handler = (event: MessageEvent) => {
                if (event.data.requestId !== requestId) return;
                clearTimeout(timeout);
                original.worker.removeEventListener('message', handler);
                resolve(
                  event.data.type === 'validation'
                    ? String(event.data.validation.valid)
                    : event.data.message,
                );
              };
              original.worker.addEventListener('message', handler);
              original.worker.postMessage({
                type: 'validate',
                requestId,
                scenario,
                forStart: true,
              });
            }),
        ),
      );
      return { values, errors };
    } finally {
      workers.forEach((worker) => worker.terminate());
    }
  });
  expect(observations.values[0].x).toBeGreaterThan(observations.values[1].x + 0.2);
  expect(observations.values[2].target).toBe(2);
  expect(observations.values[3].target).toBeNull();
  expect(observations.values[4].target).toBeNull();
  expect(observations.errors[0]).toBe('false');
  expect(observations.errors[1]).toMatch(/unknown variant/i);
});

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

test('preset layouts fit wide and narrow viewports', async ({ page }, testInfo) => {
  test.setTimeout(90_000);
  await page.setViewportSize({ width: 1440, height: 900 });
  await openSkirmish(page);
  for (const id of ['training', 'ridge', 'woodland']) {
    await page.getByTestId('map-preset').selectOption(id);
    await place(page, 0, 2.5, 2.5);
    for (const width of [1440, 900]) {
      await page.setViewportSize({ width, height: 900 });
      await expect
        .poll(() => page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth))
        .toBe(true);
      await page.screenshot({ path: testInfo.outputPath(`${id}-${width}.png`), fullPage: true });
    }
  }
});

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

test('toggling fire while moving changes shots fired while advancing in real WASM', async ({
  page,
}) => {
  await openSkirmish(page);
  await place(page, 0, 10.5, 10.5);
  await page.getByTestId('engagement-distance').fill('4');
  await page.getByTestId('fallback-hp').fill('0');
  await expect(page.getByTestId('fire-while-moving')).not.toBeChecked();
  await place(page, 1, 30.5, 10.5);
  await page.getByTestId('engagement-distance').fill('4');
  await page.getByTestId('fallback-hp').fill('0');
  await page.getByTestId('start-battle').click();
  await expect
    .poll(async () => (await latestSnapshot(page))?.tick ?? 0, { timeout: 10_000 })
    .toBeGreaterThanOrEqual(45);
  const offShotsWhileAdvancing = await page.evaluate(() => {
    const snaps = window.observedWorkers
      .at(-1)!
      .received.filter((m) => m.type === 'snapshot' && m.battleId === 1)
      .map((m) => (m.type === 'snapshot' ? m.snapshot : null))
      .filter((s): s is NonNullable<typeof s> => s !== null);
    const lastAdvancing = snaps.findLast((s) => s.units[0].behavior === 'advancing');
    return lastAdvancing?.units[0].shotsFired ?? 0;
  });
  expect(offShotsWhileAdvancing).toBe(0);

  await page.getByTestId('reset-battle').click();
  await page
    .getByTestId('faction-0')
    .getByRole('button', { name: /Infantry #1/ })
    .click();
  await page.getByTestId('fire-while-moving').check();
  await expect(page.getByTestId('fire-while-moving')).toBeChecked();
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('faction-0')).toContainText(/Advancing|Engaging/);
  await expect
    .poll(
      () =>
        page.evaluate(() =>
          window.observedWorkers
            .at(-1)!
            .received.some(
              (m) =>
                m.type === 'snapshot' &&
                m.battleId === 3 &&
                m.snapshot.units[0].behavior === 'advancing' &&
                m.snapshot.units[0].shotsFired > 0,
            ),
        ),
      { timeout: 10_000 },
    )
    .toBe(true);
});

test('time limit defaults to 10 minutes, supports no time limit, and End battle reports stopped draw', async ({
  page,
}) => {
  await openSkirmish(page);
  await expect(page.getByTestId('time-limit-minutes')).toHaveValue('10');
  await expect(page.getByTestId('no-time-limit')).not.toBeChecked();
  await expect(page.getByTestId('battle-clock')).toContainText('10:00');

  await page.getByTestId('no-time-limit').check();
  await expect(page.getByTestId('time-limit-minutes')).toBeDisabled();
  await expect(page.getByTestId('battle-clock')).toContainText('NO LIMIT');

  await place(page, 0, 2.5, 2.5);
  await place(page, 1, 29.5, 17.5);
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('RUNNING');
  const startScenario = await page.evaluate(() => {
    const msg = window.observedWorkers.at(-1)!.sent.find((m) => m.type === 'start');
    return msg?.type === 'start' ? msg.scenario : null;
  });
  expect(startScenario?.timeLimit).toBeNull();

  await expect.poll(async () => (await latestSnapshot(page))?.tick ?? 0).toBeGreaterThan(2);
  await page.getByTestId('pause-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('PAUSED');
  await page.getByTestId('end-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('FINISHED');
  await expect(page.getByText('AFTER ACTION REPORT')).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Draw', exact: true })).toBeVisible();
  await expect(page.getByText(/Battle ended early/)).toBeVisible();
  await expect(page.getByText(/1 survivors \/ 0 casualties/).first()).toBeVisible();
  await page.getByTestId('reset-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('SETUP');
  await expect(page.getByTestId('no-time-limit')).toBeChecked();
});

test('compact binary snapshot transport streams transferable buffers and on-demand unit inventory for large battles', async ({
  page,
}) => {
  await openSkirmish(page);
  const summary = await page.evaluate(async () => {
    const { worker, received } = window.observedWorkers.at(-1)!;
    const ready = received.find((m) => m.type === 'ready');
    if (!ready || ready.type !== 'ready') throw new Error('Missing catalog');
    const catalog = ready.catalog;
    const unitCount = 64;
    const scenario = {
      map: {
        width: 32,
        height: 20,
        surfaces: Array(640).fill('open'),
        elevations: Array(693).fill(0),
        obstacles: [],
        patrol: [{ x: 16.5, y: 10.5 }],
      },
      seed: 1,
      factions: catalog.defaultFactions,
      loadouts: [],
      timeLimit: 60,
      units: Array.from({ length: unitCount }, (_, i) => {
        const faction = i < 32 ? 0 : 1;
        const local = i % 32;
        const col = Math.floor(local / 16);
        const row = local % 16;
        return {
          id: i + 1,
          faction,
          definitionId: catalog.units[0].id,
          position: { x: faction === 0 ? 11.5 - col : 20.5 + col, y: 2.5 + row },
          doctrine: { ...catalog.defaultDoctrine },
        };
      }),
    };
    const battleId = 200;
    const compactMessages: {
      tick: number;
      unitCount: number;
      byteLength: number;
      firstId: number;
      firstX: number;
      firstHp: number;
      hasInspected: boolean;
      inspectedVersion: number | null;
    }[] = [];
    let fullSnapshotCount = 0;
    let directInventoryCount = 0;
    let inspectedInitialWeight = 0;

    await new Promise<void>((resolve, reject) => {
      const timeout = setTimeout(() => reject(new Error('Compact battle timed out')), 10_000);
      let requestedInspect = false;
      function onMessage(event: MessageEvent) {
        const msg = event.data;
        if (msg.battleId !== battleId) return;
        if (msg.type === 'error') {
          clearTimeout(timeout);
          worker.removeEventListener('message', onMessage);
          reject(new Error(msg.message));
          return;
        }
        if (msg.type === 'snapshot') {
          fullSnapshotCount++;
        } else if (msg.type === 'unitInventory') {
          directInventoryCount++;
          inspectedInitialWeight = msg.update.inventory.weightGrams;
        } else if (msg.type === 'compactSnapshot') {
          const view = new DataView(msg.buffer);
          compactMessages.push({
            tick: msg.tick,
            unitCount: msg.unitCount,
            byteLength: msg.buffer.byteLength,
            firstId: view.getUint32(24, true),
            firstX: view.getFloat64(0, true),
            firstHp: view.getFloat64(16, true),
            hasInspected: msg.inspectedInventory !== null,
            inspectedVersion: msg.inspectedInventory?.version ?? null,
          });
          if (!requestedInspect && msg.tick >= 2) {
            requestedInspect = true;
            worker.postMessage({ type: 'inspect', battleId, unitId: 1 });
          }
          if (msg.tick >= 12) {
            clearTimeout(timeout);
            worker.removeEventListener('message', onMessage);
            worker.postMessage({ type: 'reset', battleId: battleId + 1 });
            resolve();
          }
        }
      }
      worker.addEventListener('message', onMessage);
      worker.postMessage({ type: 'start', battleId, scenario });
    });

    return { compactMessages, fullSnapshotCount, directInventoryCount, inspectedInitialWeight };
  });

  expect(summary.fullSnapshotCount).toBe(0);
  expect(summary.compactMessages.length).toBeGreaterThanOrEqual(4);
  expect(summary.compactMessages[0].unitCount).toBe(64);
  expect(summary.compactMessages[0].byteLength).toBe(64 * 72);
  expect(summary.compactMessages[0].firstId).toBe(1);
  expect(summary.compactMessages[0].firstHp).toBe(100);
  expect(summary.compactMessages[0].hasInspected).toBe(false);
  expect(summary.directInventoryCount).toBe(1);
  expect(summary.inspectedInitialWeight).toBe(9244);
  expect(summary.compactMessages.at(-1)!.tick).toBeGreaterThanOrEqual(12);
});

test('behind-real-time indicator surfaces Worker lag and clears when caught up or paused', async ({
  page,
}) => {
  await openSkirmish(page);
  await place(page, 0, 2.5, 2.5);
  await place(page, 1, 29.5, 17.5);
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('RUNNING');
  await expect(page.getByTestId('behind-realtime')).toHaveCount(0);

  await page.evaluate(() => {
    window.observedWorkers.at(-1)!.worker.dispatchEvent(
      new MessageEvent('message', {
        data: { type: 'performance', battleId: 1, behindRealTime: true },
      }),
    );
  });
  await expect(page.getByTestId('behind-realtime')).toHaveText('Simulation behind real time');

  await page.evaluate(() => {
    window.observedWorkers.at(-1)!.worker.dispatchEvent(
      new MessageEvent('message', {
        data: { type: 'performance', battleId: 1, behindRealTime: false },
      }),
    );
  });
  await expect(page.getByTestId('behind-realtime')).toHaveCount(0);

  await page.evaluate(() => {
    window.observedWorkers.at(-1)!.worker.dispatchEvent(
      new MessageEvent('message', {
        data: { type: 'performance', battleId: 1, behindRealTime: true },
      }),
    );
  });
  await expect(page.getByTestId('behind-realtime')).toBeVisible();
  await page.getByTestId('pause-battle').click();
  await expect(page.getByTestId('behind-realtime')).toHaveCount(0);
});

test('renderer shares faction sprite textures and culls off-screen units when zoomed in', async ({
  page,
}) => {
  await openSkirmish(page);
  await place(page, 0, 2.5, 2.5);
  await place(page, 0, 2.5, 77.5);
  await place(page, 1, 125.5, 2.5);
  await place(page, 1, 125.5, 77.5);

  const battlefield = page.getByTestId('battlefield');
  await expect(battlefield).toHaveAttribute('data-unit-textures', '2');
  await expect(battlefield).toHaveAttribute('data-visible-units', '4');
  await expect(battlefield).toHaveAttribute('data-culled-units', '0');

  const zoomIn = page.getByRole('button', { name: 'Zoom in', exact: true });
  for (let i = 0; i < 6; i++) await zoomIn.click();
  await expect
    .poll(async () => Number(await battlefield.getAttribute('data-culled-units')))
    .toBeGreaterThan(0);
  await expect
    .poll(async () => Number(await battlefield.getAttribute('data-visible-units')))
    .toBeLessThan(4);

  await page.getByRole('button', { name: 'Fit map', exact: true }).click();
  await expect(battlefield).toHaveAttribute('data-visible-units', '4');
  await expect(battlefield).toHaveAttribute('data-culled-units', '0');
});

test(
  'impact events cross both JSON and compact snapshots and drive rendered tracers',
  { tag: '@smoke' },
  async ({ page }) => {
    await openSkirmish(page);
    await place(page, 0, 2.5, 2.5);
    await page.getByTestId('fallback-hp').fill('0');
    await place(page, 1, 8.5, 2.5);
    await page.getByTestId('fallback-hp').fill('0');

    const battlefield = page.getByTestId('battlefield');
    await expect(battlefield).toHaveAttribute('data-rendered-impacts', '0');

    await page.getByTestId('start-battle').click();
    await expect
      .poll(
        () =>
          page.evaluate(() =>
            window.observedWorkers
              .at(-1)!
              .received.flatMap((m) => (m.type === 'snapshot' ? m.snapshot.impacts : [])),
          ),
        { timeout: 10_000 },
      )
      .toEqual(
        expect.arrayContaining([
          expect.objectContaining({
            source: 'shot',
            shooterId: expect.any(Number),
            origin: { x: expect.any(Number), y: expect.any(Number) },
            impact: { x: expect.any(Number), y: expect.any(Number) },
          }),
        ]),
      );

    await expect
      .poll(async () => Number(await battlefield.getAttribute('data-rendered-impacts')), {
        timeout: 10_000,
      })
      .toBeGreaterThan(0);

    await page.getByTestId('reset-battle').click();
    await expect(battlefield).toHaveAttribute('data-rendered-impacts', '0');
    await expect(battlefield).toHaveAttribute('data-active-tracers', '0');

    // Compact snapshot transport (>= 32 units) must also stream impact events from WASM.
    const compactImpacts = await page.evaluate(async () => {
      const { worker, received } = window.observedWorkers.at(-1)!;
      const ready = received.find((m) => m.type === 'ready');
      if (!ready || ready.type !== 'ready') throw new Error('Missing catalog');
      const catalog = ready.catalog;
      const scenario = {
        map: {
          width: 32,
          height: 20,
          surfaces: Array(640).fill('open'),
          elevations: Array(693).fill(0),
          obstacles: [],
          patrol: [{ x: 16.5, y: 10.5 }],
        },
        seed: 1,
        factions: catalog.defaultFactions,
        loadouts: [],
        timeLimit: 60,
        units: Array.from({ length: 32 }, (_, i) => {
          const faction = i < 16 ? 0 : 1;
          const row = i % 16;
          return {
            id: i + 1,
            faction,
            definitionId: catalog.units[0].id,
            position: { x: faction === 0 ? 11.5 : 17.5, y: 2.5 + row },
            doctrine: { ...catalog.defaultDoctrine, fallbackHp: 0 },
          };
        }),
      };
      const battleId = 300;
      const collected: {
        tick: number;
        source: string;
        kind: string;
        shooterId: number;
      }[] = [];
      let fullSnapshots = 0;

      await new Promise<void>((resolve, reject) => {
        const timeout = setTimeout(
          () => reject(new Error('Compact impact test timed out')),
          10_000,
        );
        function onMessage(event: MessageEvent) {
          const msg = event.data;
          if (msg.battleId !== battleId) return;
          if (msg.type === 'error') {
            clearTimeout(timeout);
            worker.removeEventListener('message', onMessage);
            reject(new Error(msg.message));
            return;
          }
          if (msg.type === 'snapshot') {
            fullSnapshots++;
          } else if (msg.type === 'compactSnapshot') {
            for (const ev of msg.impacts) {
              collected.push({
                tick: ev.tick,
                source: ev.source,
                kind: ev.kind,
                shooterId: ev.shooterId,
              });
            }
            if (collected.length > 0 || msg.tick >= 25) {
              clearTimeout(timeout);
              worker.removeEventListener('message', onMessage);
              worker.postMessage({ type: 'reset', battleId: battleId + 1 });
              resolve();
            }
          }
        }
        worker.addEventListener('message', onMessage);
        worker.postMessage({ type: 'start', battleId, scenario });
      });

      return { collected, fullSnapshots };
    });

    expect(compactImpacts.fullSnapshots).toBe(0);
    expect(compactImpacts.collected.length).toBeGreaterThan(0);
    expect(compactImpacts.collected[0].source).toMatch(/^(shot|blast)$/);
    expect(compactImpacts.collected[0].kind).toMatch(
      /^(soldier|obstacle|ground|vegetation|maxRange|blast)$/,
    );
  },
);

test('grouped contact sharing exposes Seen and Reported contacts in live UI and compact snapshots', async ({
  page,
}) => {
  await page.goto('/');
  await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
  await expect(page.getByText(/Draft can be saved|Ready to test/)).toBeVisible();

  // Build a v4 grouped scenario: #1 sees enemy #3 directly, #2 is behind a full wall within voice range.
  const doc = await page.evaluate(() => {
    const ready = window.observedWorkers.at(-1)!.received.find((m) => m.type === 'ready');
    if (!ready || ready.type !== 'ready') throw new Error('Catalog unavailable');
    const width = 24;
    const height = 14;
    return {
      format: '2nd-hand-combat-scenario',
      schemaVersion: 4,
      name: 'Contact sharing UI test',
      description: 'Verifies Seen vs Reported contact inspection',
      scenario: {
        seed: 7,
        timeLimit: 180,
        factions: ready.catalog.defaultFactions,
        groups: [{ id: 1, name: 'Alpha Section', faction: 0, leader: 1, doctrine: {} }],
        loadouts: [],
        map: {
          width,
          height,
          surfaces: Array(width * height).fill('open'),
          elevations: Array((width + 1) * (height + 1)).fill(0),
          obstacles: [{ x: 8, y: 0, width: 1, height: 14, heightMetres: 2.4 }],
          patrol: [],
        },
        units: [
          {
            id: 1,
            faction: 0,
            definitionId: 'infantry',
            position: { x: 11.5, y: 7.5 },
            group: 1,
            doctrine: { fallbackHp: 0 },
            loadout: { kind: 'inline', entries: [] },
          },
          {
            id: 2,
            faction: 0,
            definitionId: 'infantry',
            position: { x: 4.5, y: 7.5 },
            group: 1,
            doctrine: { fallbackHp: 0 },
            loadout: { kind: 'inline', entries: [] },
          },
          {
            id: 3,
            faction: 1,
            definitionId: 'infantry',
            position: { x: 18.5, y: 7.5 },
            doctrine: { fallbackHp: 0 },
            loadout: { kind: 'inline', entries: [] },
          },
        ],
      },
    };
  });

  await page.locator('input[type=file]').setInputFiles({
    name: 'contact-sharing.json',
    mimeType: 'application/json',
    buffer: Buffer.from(JSON.stringify(doc)),
  });
  await expect(async () => {
    const guard = page.getByRole('dialog', { name: 'Unsaved changes' });
    if (await guard.isVisible())
      await guard.getByRole('button', { name: 'Discard', exact: true }).click();
    await expect(page.getByLabel('Name', { exact: true })).toHaveValue(doc.name);
  }).toPass({ timeout: 10_000 });

  await expect(page.getByRole('button', { name: 'Test battle', exact: true })).toBeEnabled();
  await page.getByRole('button', { name: 'Test battle', exact: true }).click();
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('RUNNING');

  // Inspect #1 (direct observer): should report Enemy #3 as Seen.
  await page
    .getByTestId('faction-0')
    .getByRole('button', { name: /Infantry #1/ })
    .click();
  await expect(page.getByTestId('contact-source-3')).toHaveText('Seen', { timeout: 10_000 });

  // Inspect #2 (behind wall, within voice range of #1): should receive Reported (1 hop, ±1.5 m).
  await page
    .getByTestId('faction-0')
    .getByRole('button', { name: /Infantry #2/ })
    .click();
  await expect(page.getByTestId('contact-source-3')).toHaveText('Reported (1 hop, ±1.5 m)', {
    timeout: 10_000,
  });
  await expect(page.getByTestId('contact-3')).toContainText('s ago');

  // Verify compact snapshot mode also delivers inspectedContacts for #2 through the real Worker.
  const compactContacts = await page.evaluate(async (scenario) => {
    const { worker } = window.observedWorkers.at(-1)!;
    const battleId = 400;
    return await new Promise<
      { enemyId: number; source: string; hops: number; errorRadius: number }[]
    >((resolve, reject) => {
      const timeout = setTimeout(
        () => reject(new Error('Compact contact inspection timed out')),
        12_000,
      );
      function onMessage(event: MessageEvent) {
        const msg = event.data;
        if (msg.battleId !== battleId) return;
        if (msg.type === 'error') {
          clearTimeout(timeout);
          worker.removeEventListener('message', onMessage);
          reject(new Error(msg.message));
          return;
        }
        if (msg.type === 'compactSnapshot' && msg.inspectedContacts?.unitId === 2) {
          const reported = msg.inspectedContacts.contacts.filter(
            (c: { source: string }) => c.source === 'reported',
          );
          if (reported.length > 0) {
            clearTimeout(timeout);
            worker.removeEventListener('message', onMessage);
            worker.postMessage({ type: 'reset', battleId: battleId + 1 });
            resolve(reported);
          }
        }
      }
      worker.addEventListener('message', onMessage);
      worker.postMessage({ type: 'start', battleId, scenario, compact: true });
      worker.postMessage({ type: 'inspect', battleId, unitId: 2 });
    });
  }, doc.scenario);

  expect(compactContacts).toEqual(
    expect.arrayContaining([
      expect.objectContaining({
        enemyId: 3,
        source: 'reported',
        hops: 1,
        errorRadius: 1.5,
      }),
    ]),
  );
});

test(
  'fog-of-war viewer hides unseen enemy from faction snapshot and field and shows it in All-seeing',
  { tag: '@smoke' },
  async ({ page }) => {
    await page.goto('/');
    await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
    await expect(page.getByText(/Draft can be saved|Ready to test/)).toBeVisible();

    // Wall at x=10 splits the map:
    // - #1 (North, Group 1 "Alpha") at (4.5, 10.5): behind wall, sees NO enemies.
    // - #2 (North, Group 2 "Beta") at (13.5, 4.5): east of wall, sees #3 at (19.5, 4.5), NOT #4 behind south wall.
    // - #3 (South) at (19.5, 4.5): visible to #2 (Beta), hidden from #1 (Alpha).
    // - #4 (South) at (19.5, 11.5): behind horizontal wall at y=8, hidden from ALL North units!
    const doc = await page.evaluate(() => {
      const ready = window.observedWorkers.at(-1)!.received.find((m) => m.type === 'ready');
      if (!ready || ready.type !== 'ready') throw new Error('Catalog unavailable');
      const width = 26;
      const height = 16;
      return {
        format: '2nd-hand-combat-scenario',
        schemaVersion: 4,
        name: 'Fog of war E2E',
        description: 'Verifies faction/group fog of war and All-seeing toggle',
        scenario: {
          seed: 9,
          timeLimit: 180,
          factions: ready.catalog.defaultFactions,
          groups: [
            { id: 1, name: 'Alpha', faction: 0, leader: 1, doctrine: {} },
            { id: 2, name: 'Beta', faction: 0, leader: 2, doctrine: {} },
          ],
          loadouts: [],
          map: {
            width,
            height,
            surfaces: Array(width * height).fill('open'),
            elevations: Array((width + 1) * (height + 1)).fill(0),
            obstacles: [
              { x: 10, y: 0, width: 1, height: 16, heightMetres: 2.4 },
              { x: 11, y: 8, width: 15, height: 1, heightMetres: 2.4 },
            ],
            patrol: [],
          },
          units: [
            {
              id: 1,
              faction: 0,
              definitionId: 'infantry',
              position: { x: 4.5, y: 10.5 },
              group: 1,
              doctrine: { fallbackHp: 0 },
              loadout: { kind: 'inline', entries: [] },
            },
            {
              id: 2,
              faction: 0,
              definitionId: 'infantry',
              position: { x: 13.5, y: 4.5 },
              group: 2,
              doctrine: { fallbackHp: 0 },
              loadout: { kind: 'inline', entries: [] },
            },
            {
              id: 3,
              faction: 1,
              definitionId: 'infantry',
              position: { x: 19.5, y: 4.5 },
              doctrine: { fallbackHp: 0 },
              loadout: { kind: 'inline', entries: [] },
            },
            {
              id: 4,
              faction: 1,
              definitionId: 'infantry',
              position: { x: 19.5, y: 11.5 },
              doctrine: { fallbackHp: 0 },
              loadout: { kind: 'inline', entries: [] },
            },
          ],
        },
      };
    });

    await page.locator('input[type=file]').setInputFiles({
      name: 'fog-of-war.json',
      mimeType: 'application/json',
      buffer: Buffer.from(JSON.stringify(doc)),
    });
    await expect(async () => {
      const guard = page.getByRole('dialog', { name: 'Unsaved changes' });
      if (await guard.isVisible())
        await guard.getByRole('button', { name: 'Discard', exact: true }).click();
      await expect(page.getByLabel('Name', { exact: true })).toHaveValue(doc.name);
    }).toPass({ timeout: 10_000 });

    await expect(page.getByRole('button', { name: 'Test battle', exact: true })).toBeEnabled();
    await page.getByRole('button', { name: 'Test battle', exact: true }).click();
    await page.getByTestId('start-battle').click();
    await expect(page.getByTestId('battle-status')).toHaveText('RUNNING');

    const battlefield = page.getByTestId('battlefield');
    const latestSnapshotIds = () =>
      page.evaluate(() => {
        const snaps = window.observedWorkers.at(-1)!.received.filter((m) => m.type === 'snapshot');
        const last = snaps.at(-1);
        return last && last.type === 'snapshot' ? last.snapshot.units.map((u) => u.id) : [];
      });

    // Wait for perception to run (tick >= 1) in default All-seeing mode: all 4 units present.
    await expect.poll(latestSnapshotIds, { timeout: 10_000 }).toEqual([1, 2, 3, 4]);
    await expect(battlefield).toHaveAttribute('data-rendered-unit-ids', '1,2,3,4');

    // Switch mid-battle to Faction 0 (North): hidden enemy #4 behind the wall must vanish from BOTH
    // the Worker snapshot payload AND the rendered battlefield, while seen enemy #3 remains.
    await page.getByTestId('viewer-select').selectOption('faction:0');
    await expect.poll(latestSnapshotIds, { timeout: 10_000 }).toEqual([1, 2, 3]);
    await expect(battlefield).toHaveAttribute('data-rendered-unit-ids', '1,2,3');
    await expect(page.getByTestId('faction-1')).toContainText('Not spotted');

    // Switch mid-battle to Group 1 (Alpha, behind wall): BOTH enemies #3 and #4 vanish!
    await page.getByTestId('viewer-select').selectOption('group:1');
    await expect.poll(latestSnapshotIds, { timeout: 10_000 }).toEqual([1, 2]);
    await expect(battlefield).toHaveAttribute('data-rendered-unit-ids', '1,2');

    // Switch back to All-seeing: hidden enemies #3 and #4 immediately reappear on snapshot and field.
    await page.getByTestId('viewer-select').selectOption('all');
    await expect.poll(latestSnapshotIds, { timeout: 10_000 }).toEqual([1, 2, 3, 4]);
    await expect(battlefield).toHaveAttribute('data-rendered-unit-ids', '1,2,3,4');
  },
);

test(
  'the built-in 1914 scenario loads in Skirmish and opens as an unsaved Map Maker copy',
  { tag: '@smoke' },
  async ({ page }) => {
    await openSkirmish(page);
    await page.getByTestId('map-preset').selectOption('scenario:bois-le-comte-1914');
    await expect(page.getByTestId('faction-0')).toContainText('Republic of France');
    await expect(page.getByTestId('faction-1')).toContainText('German Empire');
    await expect(page.getByTestId('start-battle')).toBeEnabled();
    await page.getByTestId('open-in-maker').click();
    await expect(page.getByLabel('Name', { exact: true })).toHaveValue(
      'Bois-le-Comte, 22 August 1914',
    );
    await expect(page.getByLabel('Width', { exact: true })).toHaveValue('384');
    await expect(page.getByLabel('Faction 0 name')).toHaveValue('Republic of France');
    // An unsaved copy: nothing was written to the browser library.
    await expect(page.locator('.library-item strong', { hasText: 'Bois-le-Comte' })).toHaveCount(0);
  },
);

test('compact-snapshot 1914 battle displays live morale, weapon status, and hides private state under fog', async ({
  page,
}) => {
  await openSkirmish(page);
  await page.getByTestId('map-preset').selectOption('scenario:bois-le-comte-1914');
  await expect(page.getByTestId('start-battle')).toBeEnabled();
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('battle-clock')).toContainText(/\d+\.\ds/, { timeout: 15_000 });
  await page.getByTestId('pause-battle').click();
  await expect(page.getByTestId('battle-status')).toContainText('PAUSED');

  // Inspect a French soldier in compact-snapshot mode (82 units > 32): behavior, morale, and
  // magazine weapon status render without falsely reporting out-of-ammunition.
  await page.getByTestId('faction-0').locator('.roster-unit').first().click();
  await expect(page.getByTestId('unit-behavior')).toContainText('Status:');
  await expect(page.getByTestId('unit-weapon-status')).toContainText('Ready:');
  await expect(page.getByTestId('unit-weapon-status')).toContainText(/Magazine: \d+ \/ \d+/);
  await expect(page.getByTestId('unit-morale')).toBeVisible();
  await expect(page.getByTestId('unit-morale')).toContainText(
    /Morale: (steady|shaken|pinned|broken|surrendered)/i,
  );
  await expect(page.getByTestId('inventory')).not.toContainText('Out of ammunition');

  // Under Republic of France fog of war, a spotted German soldier shows terrain status but hides
  // private morale and weapon/magazine readouts.
  await page.getByTestId('viewer-select').selectOption('faction:0');
  const spottedGerman = page
    .getByTestId('faction-1')
    .locator('.roster-unit:not([disabled])')
    .first();
  await expect(spottedGerman).toBeVisible({ timeout: 10_000 });
  await spottedGerman.click();
  await expect(page.getByTestId('unit-terrain-status')).toBeVisible();
  await expect(page.getByTestId('unit-morale')).toHaveCount(0);
  await expect(page.getByTestId('unit-weapon-status')).toHaveCount(0);

  // Switching back to All-seeing restores the inspected German soldier's morale and weapon readouts.
  await page.getByTestId('viewer-select').selectOption('all');
  await expect(page.getByTestId('unit-morale')).toBeVisible();
  await expect(page.getByTestId('unit-weapon-status')).toBeVisible();
});

test('compact binary frames preserve high unsigned 32-bit target IDs matching JSON snapshots', async ({
  page,
}) => {
  await openSkirmish(page);
  const comparison = await page.evaluate(async () => {
    const worker = window.observedWorkers.at(-1)!.worker;
    const ready = window.observedWorkers.at(-1)!.received.find((m) => m.type === 'ready');
    if (!ready || ready.type !== 'ready') throw new Error('Catalog missing');
    const highId = 0x80000002; // 2147483650 (> i32::MAX)
    const maxId = 0xffffffff; // 4294967295 (u32::MAX)
    const scenario = {
      seed: 11,
      timeLimit: 60,
      factions: ready.catalog.defaultFactions,
      groups: [],
      loadouts: [],
      map: {
        width: 20,
        height: 12,
        surfaces: Array(20 * 12).fill('open'),
        elevations: Array(21 * 13).fill(0),
        obstacles: [],
        patrol: [
          { x: 3.5, y: 6.5 },
          { x: 16.5, y: 6.5 },
        ],
      },
      units: [
        {
          id: 0,
          faction: 0,
          definitionId: 'infantry',
          position: { x: 4.5, y: 6.5 },
          doctrine: { mission: 'hold', engagementDistance: 30 },
        },
        {
          id: highId,
          faction: 1,
          definitionId: 'infantry',
          position: { x: 12.5, y: 6.5 },
          doctrine: { mission: 'hold', engagementDistance: 30 },
        },
        {
          id: maxId,
          faction: 1,
          definitionId: 'infantry',
          position: { x: 14.5, y: 6.5 },
          doctrine: { mission: 'hold', engagementDistance: 30 },
        },
      ],
    };

    const runOne = (compact: boolean) =>
      new Promise<{
        targets?: Record<number, number | null>;
        tick?: number;
        elapsed?: number;
        unitCount?: number;
        bytes?: number[];
      }>((resolve, reject) => {
        const battleId = compact ? 9902 : 9901;
        const timeout = setTimeout(
          () => reject(new Error('Timed out waiting for snapshot')),
          10_000,
        );
        const onMsg = (event: MessageEvent) => {
          const msg = event.data;
          if (msg.battleId !== battleId) return;
          if (msg.type === 'snapshot' && msg.snapshot.tick >= 2) {
            clearTimeout(timeout);
            worker.removeEventListener('message', onMsg);
            worker.postMessage({ type: 'stop', battleId });
            const targets: Record<number, number | null> = {};
            for (const u of msg.snapshot.units) targets[u.id] = u.targetId;
            resolve({ targets });
          } else if (msg.type === 'compactSnapshot' && msg.tick >= 2) {
            clearTimeout(timeout);
            worker.removeEventListener('message', onMsg);
            worker.postMessage({ type: 'stop', battleId });
            resolve({
              tick: msg.tick,
              elapsed: msg.elapsed,
              unitCount: msg.unitCount,
              bytes: Array.from(new Uint8Array(msg.buffer)),
            });
          }
        };
        worker.addEventListener('message', onMsg);
        worker.postMessage({ type: 'start', battleId, scenario, compact });
      });

    const json = await runOne(false);
    const compact = await runOne(true);
    return { highId, maxId, json: json.targets!, compact };
  });

  const view = new CompactSnapshotView(
    comparison.compact.tick!,
    comparison.compact.elapsed!,
    comparison.compact.unitCount!,
    Uint8Array.from(comparison.compact.bytes!).buffer,
    null,
  );
  const compactTargets: Record<number, number | null> = {};
  for (let i = 0; i < view.unitCount; i++) {
    compactTargets[view.id(i)] = view.targetId(i);
  }
  expect(comparison.json[0]).toBe(comparison.highId);
  expect(compactTargets[0]).toBe(comparison.highId);
  expect(comparison.json[comparison.highId]).toBe(0);
  expect(compactTargets[comparison.highId]).toBe(0);
  expect(comparison.json[comparison.maxId]).toBe(0);
  expect(compactTargets[comparison.maxId]).toBe(0);
});

test('applying a catalog doctrine preset updates squad controls and starts in real WASM', async ({
  page,
}) => {
  await openSkirmish(page);
  await place(page, 0, 20.5, 40.5);
  await place(page, 1, 100.5, 40.5);
  await page.getByTestId('faction-0').locator('.roster-unit').first().click();
  await expect(page.getByTestId('doctrine-preset')).toBeVisible();
  await page.getByTestId('doctrine-preset').selectOption('1914-close-order');
  await page.getByTestId('apply-doctrine-preset').click();

  await page.getByTestId('squad-doctrine-section').locator('summary').click();
  await expect(page.getByTestId('formation')).toHaveValue('line');
  await expect(page.getByTestId('formation-over-cover')).toBeChecked();
  await expect(page.getByTestId('fire-discipline')).toHaveValue('volley');
  await expect(page.getByTestId('initiative')).toHaveValue('low');
  await expect(page.getByTestId('charge-distance')).toHaveValue('70');

  await expect(page.getByTestId('start-battle')).toBeEnabled();
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('battle-clock')).toContainText('LIVE VIEW');
  await expect.poll(async () => (await latestSnapshot(page))?.elapsed ?? 0).toBeGreaterThan(0.5);
});

test('fire posture and fire between rushes doctrine edit, show provenance, and start in real WASM', async ({
  page,
}) => {
  await openSkirmish(page);
  await place(page, 0, 20.5, 40.5);
  await place(page, 1, 100.5, 40.5);
  await page.getByTestId('faction-0').locator('.roster-unit').first().click();
  await page.getByTestId('squad-doctrine-section').locator('summary').click();
  await expect(page.getByTestId('fire-posture')).toHaveValue('auto');
  await expect(page.getByTestId('fire-while-rushing')).toBeChecked();
  await expect(page.getByTestId('reset-fireWhileRushing')).toHaveCount(0);

  await page.getByTestId('fire-posture').selectOption('kneeling');
  await page.getByTestId('fire-while-rushing').uncheck();
  await expect(page.getByTestId('fire-posture')).toHaveValue('kneeling');
  await expect(page.getByTestId('fire-while-rushing')).not.toBeChecked();
  await expect(page.getByTestId('reset-fireWhileRushing')).toBeVisible();

  await page.getByTestId('reset-fireWhileRushing').click();
  await expect(page.getByTestId('fire-while-rushing')).toBeChecked();
  await page.getByTestId('fire-while-rushing').uncheck();

  await expect(page.getByTestId('start-battle')).toBeEnabled();
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('battle-clock')).toContainText('LIVE VIEW');
  await expect.poll(async () => (await latestSnapshot(page))?.elapsed ?? 0).toBeGreaterThan(0.5);
});

test(
  'Bois-le-Comte 1914 runs in real Chromium WASM with measurable step latency and responsive frames',
  { tag: '@stress' },
  async ({ page }, testInfo) => {
    test.setTimeout(120_000);
    await page.setViewportSize({ width: 1440, height: 900 });
    await openSkirmish(page);
    await page.getByTestId('map-preset').selectOption('scenario:bois-le-comte-1914');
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

    await testInfo.attach('bois-le-comte-wasm-performance', {
      body: JSON.stringify({ samples, frames, stats }, null, 2),
      contentType: 'application/json',
    });
    console.log(
      `bois-le-comte-1914 (WASM): tick ${stats.finalTick} (${(stats.finalTick * 0.05).toFixed(1)} s sim, ${stats.ticksPerSec.toFixed(1)} ticks/s, reason=${stats.finishedReason ?? 'running'}), step mean ${stats.meanStepMs.toFixed(2)} ms, p95 ${stats.p95StepMs.toFixed(2)} ms, p99 ${stats.p99StepMs.toFixed(2)} ms, worst batch ${stats.worstBatchMs.toFixed(2)} ms, behind=${stats.behindEvents}, frame p95 ${frames.p95.toFixed(1)} ms, max ${frames.max.toFixed(1)} ms`,
    );

    expect(stats.errors, 'Bois-le-Comte worker errors').toEqual([]);
    expect(stats.samplesCount, 'Bois-le-Comte step timing samples').toBeGreaterThan(10);
    expect(stats.totalSteps, 'Bois-le-Comte simulated ticks').toBeGreaterThan(50);
    expect(
      stats.worstBatchMs,
      'Bois-le-Comte ADR 0001 hard worker stall ceiling (<250 ms)',
    ).toBeLessThan(250);
    expect(frames.p95, 'Bois-le-Comte CI p95 frame gap responsiveness guard').toBeLessThan(100);
    expect(frames.max, 'Bois-le-Comte CI maximum frame gap stall guard').toBeLessThan(750);
  },
);
