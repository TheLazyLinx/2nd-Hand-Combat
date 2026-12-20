// Playback and on-map overlays over the real Worker/WASM path: speed changes keep outcomes
// bit-identical, Pause on first contact, and unit role, objective, squad and cover-posture cues.

import { expect, test } from '@playwright/test';
import {
  expectNoFramesWhilePaused,
  latestFrame,
  observeWorkers,
  openSkirmish,
  place,
} from './helpers';

test('playback speed 0.5x, 1x, and 4x produce bit-identical battle outcomes in real WASM', async ({
  page,
}) => {
  test.setTimeout(45_000);
  await observeWorkers(page);
  await openSkirmish(page);

  const runs = await page.evaluate(async () => {
    const original = window.observedWorkers.at(-1)!;
    const ready = original.received.find((m) => m.type === 'ready');
    if (!ready || ready.type !== 'ready') throw new Error('Missing catalog');
    const catalog = ready.catalog;

    const scenario = {
      map: {
        width: 40,
        height: 24,
        surfaces: Array(40 * 24).fill('open'),
        elevations: Array(41 * 25).fill(0),
        obstacles: [],
        patrol: [
          { x: 10.5, y: 12.5 },
          { x: 30.5, y: 12.5 },
        ],
      },
      seed: 1914,
      factions: catalog.defaultFactions,
      groups: [],
      loadouts: [],
      objectiveZones: [],
      timeLimit: 4,
      units: [
        {
          id: 1,
          faction: 0,
          definitionId: catalog.units[0].id,
          position: { x: 8.5, y: 11.5 },
          doctrine: { engagementDistance: 35, fallbackHp: 0 },
        },
        {
          id: 2,
          faction: 0,
          definitionId: catalog.units[0].id,
          position: { x: 8.5, y: 13.5 },
          doctrine: { engagementDistance: 35, fallbackHp: 0 },
        },
        {
          id: 3,
          faction: 1,
          definitionId: catalog.units[0].id,
          position: { x: 26.5, y: 11.5 },
          doctrine: { engagementDistance: 35, fallbackHp: 0 },
        },
        {
          id: 4,
          faction: 1,
          definitionId: catalog.units[0].id,
          position: { x: 26.5, y: 13.5 },
          doctrine: { engagementDistance: 35, fallbackHp: 0 },
        },
      ],
    };

    const speeds = [0.5, 1, 4] as const;
    const workers = speeds.map(() => new Worker(original.url, { type: 'module' }));
    try {
      const runSpeed = (worker: Worker, speed: (typeof speeds)[number]) =>
        new Promise<{
          speed: number;
          wallMs: number;
          tick: number;
          elapsed: number;
          result: unknown;
          units: {
            id: number;
            x: number;
            y: number;
            hp: number | null;
            behavior: string;
            shots: number;
          }[];
        }>((resolve, reject) => {
          const startedAt = performance.now();
          let finalSnap: {
            tick: number;
            elapsed: number;
            units: {
              id: number;
              x: number;
              y: number;
              hp: number | null;
              behavior: string;
              shots: number;
            }[];
          } | null = null;
          const timeout = setTimeout(
            () => reject(new Error(`Playback speed ${speed}x timed out`)),
            25_000,
          );
          worker.addEventListener('message', (event) => {
            const msg = event.data;
            if (msg.type === 'ready') {
              worker.postMessage({ type: 'start', battleId: 1, scenario, speed });
            } else if (msg.type === 'error') {
              clearTimeout(timeout);
              reject(new Error(msg.message));
            } else if (msg.type === 'compactSnapshot') {
              const frame = window.decodeFrame(msg)!;
              finalSnap = {
                tick: frame.tick,
                elapsed: frame.elapsed,
                units: frame.units.map((u) => ({
                  id: u.id,
                  x: u.position.x,
                  y: u.position.y,
                  hp: u.hp,
                  behavior: u.behavior,
                  shots: u.shotsFired,
                })),
              };
            } else if (msg.type === 'result') {
              clearTimeout(timeout);
              if (!finalSnap) {
                reject(new Error(`Missing final snapshot at ${speed}x`));
                return;
              }
              resolve({
                speed,
                wallMs: performance.now() - startedAt,
                tick: finalSnap.tick,
                elapsed: finalSnap.elapsed,
                result: msg.result,
                units: finalSnap.units,
              });
            }
          });
          worker.postMessage({ type: 'initialize' });
        });

      return await Promise.all(workers.map((w, i) => runSpeed(w, speeds[i])));
    } finally {
      workers.forEach((w) => w.terminate());
    }
  });

  const [half, normal, fast] = runs;
  expect(half.tick).toBe(normal.tick);
  expect(fast.tick).toBe(normal.tick);
  expect(half.elapsed).toBe(normal.elapsed);
  expect(fast.elapsed).toBe(normal.elapsed);
  expect(half.result).toEqual(normal.result);
  expect(fast.result).toEqual(normal.result);
  expect(half.units).toEqual(normal.units);
  expect(fast.units).toEqual(normal.units);
  // 4x runs measurably faster in wall-clock time than 0.5x.
  expect(fast.wallMs).toBeLessThan(half.wallMs * 0.7);
});

test(
  'Pause on first contact auto-pauses cleanly and resumes without breaking playback speed',
  { tag: '@smoke' },
  async ({ page }) => {
    await observeWorkers(page);
    await openSkirmish(page);
    await place(page, 0, 20.5, 10.5);
    await place(page, 1, 100.5, 10.5);

    await page.getByTestId('speed-4').click();
    await expect(page.getByTestId('speed-4')).toHaveAttribute('aria-pressed', 'true');
    await page.getByTestId('pause-on-contact').check();
    await page.getByTestId('start-battle').click();

    await expect(page.getByTestId('battle-status')).toHaveText('PAUSED', { timeout: 10_000 });
    await expect(page.getByTestId('paused-on-contact')).toBeVisible();

    const pausedTick = (await latestFrame(page))?.tick ?? 0;
    expect(pausedTick).toBeGreaterThan(0);
    await expectNoFramesWhilePaused(page);
    expect((await latestFrame(page))?.tick ?? 0).toBe(pausedTick);

    await page.getByTestId('resume-battle').click();
    await expect(page.getByTestId('battle-status')).toHaveText('RUNNING');
    await expect(page.getByTestId('paused-on-contact')).toHaveCount(0);
    await expect.poll(async () => (await latestFrame(page))?.tick ?? 0).toBeGreaterThan(pausedTick);
  },
);

test('on-map storytelling renders distinct unit roles, objective zones, squad links, and formation cues', async ({
  page,
}) => {
  await observeWorkers(page);
  await page.goto('/');
  await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
  await expect(page.getByText(/Draft can be saved|Ready to test/)).toBeVisible();

  // Place two North soldiers in a Line formation group and one South soldier.
  await page.getByRole('button', { name: 'Soldier', exact: true }).click();
  for (const [factionId, col, row] of [
    ['0', '16', '20'],
    ['0', '16', '24'],
    ['1', '80', '22'],
  ] as const) {
    await page.getByLabel('Faction', { exact: true }).selectOption(factionId);
    await page.getByLabel('Edit column', { exact: true }).fill(col);
    await page.getByLabel('Edit row', { exact: true }).fill(row);
    await page.getByRole('button', { name: 'Apply at coordinates', exact: true }).click();
  }

  await page.getByRole('tab', { name: 'Forces', exact: true }).click();
  await page.getByTestId('add-group-0').click();
  await page.getByTestId('group-doctrine-preset').selectOption('1914-close-order');
  await page.getByTestId('group-apply-doctrine-preset').click();
  // Assign both North soldiers to Group #1.
  for (const label of ['#1 North', '#2 North']) {
    await page.getByRole('tab', { name: 'Forces', exact: true }).click();
    await page.getByRole('button', { name: label, exact: true }).click();
    await page.getByTestId('unit-group').selectOption('1');
  }

  // Author a territorial objective zone.
  await page.getByRole('button', { name: 'Objective', exact: true }).click();
  await page.getByLabel('Edit column', { exact: true }).fill('48');
  await page.getByLabel('Edit row', { exact: true }).fill('22');
  await page.getByRole('button', { name: 'Apply at coordinates', exact: true }).click();

  await expect(page.getByRole('button', { name: 'Test battle' })).toBeEnabled();
  await page.getByRole('button', { name: 'Test battle' }).click();
  await expect(page.getByTestId('battle-status')).toHaveText('SETUP');

  // Even in setup, the objective zone renders and squad leader has a distinct role silhouette.
  const field = page.getByTestId('battlefield');
  await expect(field).toHaveAttribute('data-rendered-objectives', '1');
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('RUNNING');

  await expect
    .poll(async () =>
      field.evaluate((el) => ({
        objectives: Number(el.dataset.renderedObjectives ?? 0),
        groupLinks: Number(el.dataset.renderedGroupLinks ?? 0),
        formationCues: Number(el.dataset.renderedFormationCues ?? 0),
        unitRoles: Number(el.dataset.unitRoles ?? 0),
      })),
    )
    .toEqual(
      expect.objectContaining({
        objectives: 1,
        groupLinks: 1,
        unitRoles: 1,
      }),
    );
  await expect
    .poll(async () => field.evaluate((el) => Number(el.dataset.renderedFormationCues ?? 0)))
    .toBeGreaterThanOrEqual(1);
});

test('soldiers behind cover are drawn crouched to it and ducked below it (ADR 0027)', async ({
  page,
}) => {
  test.setTimeout(90_000);
  await observeWorkers(page);
  await openSkirmish(page);
  await page.getByTestId('map-preset').selectOption('scenario:la-ferte-1914');
  await expect(page.getByTestId('start-battle')).toBeEnabled();
  await page.getByTestId('start-battle').click();
  await page.getByTestId('speed-4').click();
  const field = page.getByTestId('battlefield');
  const bodies = () =>
    field.evaluate((el) => ({
      crouched: Number(el.dataset.crouchedUnits ?? 0),
      ducked: Number(el.dataset.duckedUnits ?? 0),
    }));

  // The machine-gun crews have nothing to fire at yet: they lie below their parapets.
  await expect.poll(async () => (await bodies()).ducked, { timeout: 20_000 }).toBeGreaterThan(0);
  // Keeping watch, an MG 08 gunner rises to his sights every few seconds, crouched to them.
  await expect.poll(async () => (await bodies()).crouched, { timeout: 60_000 }).toBeGreaterThan(0);
});
