// Skirmish terrain: map selection and inspection, terrain movement and sight in real Workers, and preset layouts.
import { test, expect } from '@playwright/test';
import { observeWorkers, openSkirmish, place } from './helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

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
  await page.getByTestId('fallback-hp').press('Home');
  await place(page, 1, 20.5, 20.5);
  await page.getByTestId('fallback-hp').press('Home');
  // Paused at first contact: one rifle hit can end this duel (ADR 0031) before the inspection.
  await page.getByTestId('pause-on-contact').check();
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('PAUSED', { timeout: 10_000 });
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
            } else if (message.type === 'compactSnapshot' && message.tick >= (index < 2 ? 45 : 2)) {
              clearTimeout(timeout);
              const unit = window.decodeFrame(message)!.units[0];
              resolve({ x: unit.position.x, target: unit.targetId });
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
