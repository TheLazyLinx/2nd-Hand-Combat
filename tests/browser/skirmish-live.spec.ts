// Live Skirmish battles in real WASM: movement and damage, pause and reset, doctrine differences, results, time limits, and impact events.
import { test, expect } from '@playwright/test';
import {
  expectNoFramesWhilePaused,
  latestFrame,
  observeWorkers,
  openDoctrineSection,
  openSkirmish,
  place,
} from './helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

test(
  'real WASM moves and damages units; pause freezes time and reset restores setup',
  { tag: '@smoke' },
  async ({ page }) => {
    await openSkirmish(page);
    await place(page, 0, 2.5, 2.5);
    await page.getByTestId('engagement-distance').fill('4');
    await page.getByTestId('fallback-hp').press('Home');
    await place(page, 1, 12.5, 2.5);
    await page.getByTestId('fallback-hp').press('Home');
    await page.getByTestId('start-battle').click();
    await expect
      .poll(async () => (await latestFrame(page))?.units[0].position.x)
      .toBeGreaterThan(2.5);
    await expect
      .poll(
        async () =>
          (await latestFrame(page))?.units.some((unit) => unit.hp !== null && unit.hp < 100),
        {
          timeout: 12_000,
        },
      )
      .toBe(true);
    await page.getByTestId('pause-battle').click();
    await expect(page.getByTestId('battle-status')).toHaveText('PAUSED');
    const paused = await latestFrame(page);
    // Assert an actual frozen interval, not merely the pause label.
    await expectNoFramesWhilePaused(page);
    expect(await latestFrame(page)).toEqual(paused);
    await page.getByTestId('resume-battle').click();
    await expect.poll(async () => (await latestFrame(page))?.tick).toBeGreaterThan(paused!.tick);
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
    await page.getByTestId('fallback-hp').press('Home');
    await place(page, 1, 22.5, 20.5);
    await page.getByTestId('engagement-distance').fill('6');
    await page.getByTestId('fallback-hp').press('Home');
    await page.getByTestId('start-battle').click();
    await expect
      .poll(async () => (await latestFrame(page))?.units[0].shotsFired, { timeout: 10_000 })
      .toBeGreaterThan(0);
    const firstLongRangeX = await page.evaluate(() => {
      const frame = window.observedWorkers
        .at(-1)!
        .received.filter((m) => m.type === 'compactSnapshot')
        .map((m) => window.decodeFrame(m)!)
        .find((f) => f.units[0].shotsFired > 0);
      return frame?.units[0].position.x ?? NaN;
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
                  m.type === 'compactSnapshot' &&
                  m.battleId === 3 &&
                  window.decodeFrame(m)!.units[0].shotsFired > 0,
              ),
          ),
        { timeout: 12_000 },
      )
      .toBe(true);
    const firstShortRangeX = await page.evaluate(() => {
      const frame = window.observedWorkers
        .at(-1)!
        .received.filter((m) => m.type === 'compactSnapshot' && m.battleId === 3)
        .map((m) => window.decodeFrame(m)!)
        .find((f) => f.units[0].shotsFired > 0);
      return frame?.units[0].position.x ?? NaN;
    });
    expect(firstShortRangeX).toBeGreaterThan(firstLongRangeX + 1);
  },
);

test('an elimination result is displayed and can be reset', async ({ page }) => {
  await openSkirmish(page);
  await place(page, 0, 2.5, 2.5);
  await page.getByTestId('fallback-hp').press('Home');
  await place(page, 1, 7.5, 2.5);
  await page.getByTestId('fallback-hp').press('Home');
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('FINISHED', { timeout: 20_000 });
  await expect(page.getByText('AFTER ACTION REPORT')).toBeVisible();
  await expect(page.getByText(/(man|men): .*on the field, .*casualties/).first()).toBeVisible();
  await page.getByTestId('reset-battle').click();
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

test('toggling fire while moving changes shots fired while advancing in real WASM', async ({
  page,
}) => {
  await openSkirmish(page);
  await place(page, 0, 10.5, 10.5);
  await page.getByTestId('engagement-distance').fill('4');
  await page.getByTestId('fallback-hp').press('Home');
  await expect(page.getByTestId('fire-while-moving')).not.toBeChecked();
  await place(page, 1, 30.5, 10.5);
  await page.getByTestId('engagement-distance').fill('4');
  await page.getByTestId('fallback-hp').press('Home');
  await page.getByTestId('start-battle').click();
  await expect
    .poll(async () => (await latestFrame(page))?.tick ?? 0, { timeout: 10_000 })
    .toBeGreaterThanOrEqual(45);
  const offShotsWhileAdvancing = await page.evaluate(() => {
    const snaps = window.observedWorkers
      .at(-1)!
      .received.filter((m) => m.type === 'compactSnapshot' && m.battleId === 1)
      .map((m) => window.decodeFrame(m)!);
    const lastAdvancing = snaps.findLast((s) => s.units[0].behavior === 'advancing');
    return lastAdvancing?.units[0].shotsFired ?? 0;
  });
  expect(offShotsWhileAdvancing).toBe(0);

  await page.getByTestId('reset-battle').click();
  await page
    .getByTestId('faction-0')
    .getByRole('button', { name: /Infantry #1/ })
    .click();
  await openDoctrineSection(page, 'fire');
  await page.getByTestId('fire-while-moving').check();
  await expect(page.getByTestId('fire-while-moving')).toBeChecked();
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('faction-0')).toContainText(/Advancing|Engaging/);
  await expect
    .poll(
      () =>
        page.evaluate(() =>
          window.observedWorkers.at(-1)!.received.some((m) => {
            if (m.type !== 'compactSnapshot' || m.battleId !== 3) return false;
            const unit = window.decodeFrame(m)!.units[0];
            return unit.behavior === 'advancing' && unit.shotsFired > 0;
          }),
        ),
      { timeout: 10_000 },
    )
    .toBe(true);
});

test(
  'impact events cross the compact frame and drive rendered tracers, at small and large unit counts',
  { tag: '@smoke' },
  async ({ page }) => {
    await openSkirmish(page);
    await place(page, 0, 2.5, 2.5);
    await page.getByTestId('fallback-hp').press('Home');
    await place(page, 1, 8.5, 2.5);
    await page.getByTestId('fallback-hp').press('Home');

    const battlefield = page.getByTestId('battlefield');
    await expect(battlefield).toHaveAttribute('data-rendered-impacts', '0');

    await page.getByTestId('start-battle').click();
    await expect
      .poll(
        () =>
          page.evaluate(() =>
            window.observedWorkers
              .at(-1)!
              .received.flatMap((m) => (m.type === 'compactSnapshot' ? m.impacts : [])),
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

    // A 32-unit battle must also stream impact events, and the Worker never sends a JSON frame.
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
