// Skirmish Worker transport and rendering: compact binary frames, the behind-real-time indicator, and sprite batching and culling.
import { test, expect, type Locator, type Page } from '@playwright/test';
import { COMPACT_LAYOUT } from '../../apps/web/src/generated/sim-types';
import { CompactSnapshotView } from '../../apps/web/src/lib/compact-snapshot';
import { observeWorkers, openSkirmish, place } from './helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

/**
 * Runs the battle until `spotted` (a German the French have identified) is in the roster, then
 * pauses on a frame that still shows him. A far man takes a few seconds to identify
 * (`recognition.rs`), and may drop from view again, so resume and retry until the paused frame
 * holds him.
 */
async function pauseWithSpottedGerman(page: Page, spotted: Locator) {
  await expect(async () => {
    if ((await page.getByTestId('battle-status').textContent())?.includes('PAUSED')) {
      await page.getByTestId('resume-battle').click();
    }
    await expect(spotted).toBeAttached({ timeout: 30_000 });
    await page.getByTestId('pause-battle').click();
    await expect(page.getByTestId('battle-status')).toContainText('PAUSED');
    await expect(spotted).toBeAttached();
  }).toPass({ timeout: 75_000 });
}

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
          // The JSON frame format was removed; any such message is a regression.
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
  expect(summary.compactMessages[0].byteLength).toBe(64 * COMPACT_LAYOUT.unitBytes);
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
  // Place opposing soldiers at opposite corners of the 128 x 80 m map so the battle stays running
  // past the Pause click on slower CI runners (at 31 m the duel can end in ~1.4 s of battle time).
  await place(page, 0, 2.5, 2.5);
  await place(page, 1, 125.5, 77.5);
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

test('compact-snapshot 1914 battle displays live morale, weapon status, and hides private state under fog', async ({
  page,
}) => {
  test.setTimeout(90_000);
  await openSkirmish(page);
  await page.getByTestId('map-preset').selectOption('scenario:bois-le-comte-1914');
  await expect(page.getByTestId('start-battle')).toBeEnabled();
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('battle-clock')).toContainText(/LIVE VIEW \/ \d{2}:\d{2}/, {
    timeout: 15_000,
  });
  await page.getByTestId('pause-battle').click();
  await expect(page.getByTestId('battle-status')).toContainText('PAUSED');

  // Inspect a French soldier (82 units, compact frames): behavior, morale, and
  // magazine weapon status render without falsely reporting out-of-ammunition. The large
  // roster starts the battle collapsed.
  await page.getByTestId('roster-toggle-all-0').click();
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
  // private morale and weapon/magazine readouts, and its kit and supplies (never a stuck
  // "Loading live inventory…").
  await page.getByTestId('viewer-select').selectOption('faction:0');
  await page.getByTestId('roster-toggle-all-1').click();
  const spottedGerman = page
    .getByTestId('faction-1')
    .locator('.roster-unit:not([disabled])')
    .first();
  await pauseWithSpottedGerman(page, spottedGerman);
  await expect(spottedGerman).toBeVisible();
  await spottedGerman.click();
  await expect(page.getByTestId('unit-terrain-status')).toBeVisible();
  await expect(page.getByTestId('unit-morale')).toHaveCount(0);
  await expect(page.getByTestId('unit-weapon-status')).toHaveCount(0);
  await expect(page.getByTestId('inventory-withheld')).toBeVisible();
  await expect(page.getByTestId('inventory-pending')).toHaveCount(0);
  await expect(page.getByTestId('inventory-items')).toHaveCount(0);
  await expect(page.getByTestId('inventory-needs')).toHaveCount(0);

  // Switching back to All-seeing restores the inspected German soldier's morale, weapon, and
  // inventory readouts.
  await page.getByTestId('viewer-select').selectOption('all');
  await expect(page.getByTestId('unit-morale')).toBeVisible();
  await expect(page.getByTestId('unit-weapon-status')).toBeVisible();
  await expect(page.getByTestId('inventory-items')).toBeVisible();
  await expect(page.getByTestId('inventory-needs')).toBeVisible();
  await expect(page.getByTestId('inventory-withheld')).toHaveCount(0);
});

test('turning off exact enemy health hides a spotted enemy HP readout under fog but not in All-seeing', async ({
  page,
}) => {
  test.setTimeout(90_000);
  await page.goto('/');
  await page.getByRole('button', { name: /Options/ }).click();
  await page.getByRole('checkbox', { name: 'Exact enemy health' }).uncheck();
  await page.getByRole('button', { name: /Back/ }).click();
  await page.getByRole('button', { name: /01 Skirmish/ }).click();
  await page.getByTestId('map-preset').selectOption('scenario:bois-le-comte-1914');
  await expect(page.getByTestId('start-battle')).toBeEnabled();
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('battle-clock')).toContainText(/LIVE VIEW \/ \d{2}:\d{2}/, {
    timeout: 15_000,
  });
  await page.getByTestId('pause-battle').click();

  await page.getByTestId('viewer-select').selectOption('faction:0');
  // Both large rosters start the battle collapsed.
  await page.getByTestId('roster-toggle-all-0').click();
  await page.getByTestId('roster-toggle-all-1').click();
  const ownHp = page.getByTestId('faction-0').locator('.roster-unit .unit-hp').first();
  const spottedGermanHp = page
    .getByTestId('faction-1')
    .locator('.roster-unit:not([disabled]) .unit-hp')
    .first();
  await pauseWithSpottedGerman(page, spottedGermanHp);
  await expect(spottedGermanHp).toHaveText('');
  await expect(ownHp).toHaveText(/^\d+(\.\d+)? HP$/);

  await page.getByTestId('viewer-select').selectOption('all');
  await expect(page.getByTestId('faction-1').locator('.roster-unit .unit-hp').first()).toHaveText(
    /^\d+(\.\d+)? HP$/,
  );
});

test('compact binary frames preserve high unsigned 32-bit unit and target IDs', async ({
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

    const frame = await new Promise<{
      tick: number;
      elapsed: number;
      unitCount: number;
      bytes: number[];
    }>((resolve, reject) => {
      const battleId = 9902;
      const timeout = setTimeout(() => reject(new Error('Timed out waiting for snapshot')), 10_000);
      const onMsg = (event: MessageEvent) => {
        const msg = event.data;
        if (msg.battleId !== battleId) return;
        if (msg.type === 'compactSnapshot' && msg.tick >= 2) {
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
      worker.postMessage({ type: 'start', battleId, scenario });
    });
    return { highId, maxId, compact: frame };
  });

  const view = new CompactSnapshotView(
    comparison.compact.tick,
    comparison.compact.elapsed,
    comparison.compact.unitCount,
    Uint8Array.from(comparison.compact.bytes).buffer,
    null,
  );
  const compactTargets: Record<number, number | null> = {};
  for (let i = 0; i < view.unitCount; i++) {
    compactTargets[view.id(i)] = view.targetId(i);
  }
  expect(compactTargets[0]).toBe(comparison.highId);
  expect(compactTargets[comparison.highId]).toBe(0);
  expect(compactTargets[comparison.maxId]).toBe(0);
});
