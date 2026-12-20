// Combined arms through the editor, portable document, library and real WASM Worker.
import { expect, test } from '@playwright/test';
import { clickMap, observeWorkers, openSkirmish } from './helpers';
import {
  openMaker,
  applyAt,
  exported,
  makerTab,
  storeRecord,
  openFromLibrary,
} from './library-helpers';
test.beforeEach(async ({ page }) => observeWorkers(page));

test('rooms and scheduled fire survive export and reload, v9 stays unsupported', async ({
  page,
}, info) => {
  await openMaker(page);
  await page.getByLabel('Name', { exact: true }).fill('Mill road');
  await page.getByRole('button', { name: 'Obstacle', exact: true }).click();
  await page.getByTestId('room-material').selectOption('timber');
  await applyAt(page, 20, 20);
  await makerTab(page, 'Scenario');
  await page.getByRole('button', { name: 'Add battery · North' }).click();
  await page.getByLabel('Target X', { exact: true }).fill('23');
  await page.getByLabel('Target Y', { exact: true }).fill('23');
  await page.getByLabel('Start (s)', { exact: true }).fill('1');
  await page.getByLabel('Start (s)', { exact: true }).blur();
  const doc = await exported(page, info.outputPath('room-v10.json'));
  expect(doc.schemaVersion).toBe(10);
  expect(doc.scenario.map.battlefield.rooms).toEqual([{ x: 20, y: 20, material: 'timber' }]);
  expect(doc.scenario.map.battlefield.batteries[0]).toMatchObject({
    gun: 'canon-75',
    shell: 'he',
    target: { x: 23, y: 23 },
    startSeconds: 1,
  });
  await page.getByRole('button', { name: 'Save', exact: true }).first().click();
  await expect(page.getByText('Unsaved changes', { exact: true })).toHaveCount(0);
  await storeRecord(
    page,
    'old-9',
    { ...doc, name: 'Old room', schemaVersion: 9 },
    '2026-12-01T00:00:00.000Z',
  );
  await page.reload();
  await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
  await expect(page.getByTestId('unsupported-saved')).toContainText('format 9');
  await openFromLibrary(page, 'Mill road');
  const saved = await exported(page, info.outputPath('reloaded.json'));
  expect(saved.scenario.map.battlefield).toEqual(doc.scenario.map.battlefield);
});

test('the mill hamlet publishes both guns and terrain changes and resets cleanly', async ({
  page,
}) => {
  await openSkirmish(page);
  await page.getByTestId('map-preset').selectOption('scenario:hamlet-1914');
  await page.getByTestId('start-battle').click();
  await expect
    .poll(
      () =>
        page.evaluate(() => {
          const msg = window.observedWorkers
            .at(-1)
            ?.received.findLast(
              (m) => m.type === 'compactSnapshot' && !!m.terrainDelta?.craters.length,
            );
          if (msg?.type !== 'compactSnapshot') return null;
          return {
            guns: msg.emplacedWeapons.map((g) => g.definitionId).sort(),
            hit: msg.terrainDelta?.cells[msg.terrainDelta.craters[0]]?.surface === 'mud',
          };
        }),
      { timeout: 30000 },
    )
    .toEqual({ guns: ['canon-75', 'fk-77', 'mg-08'], hit: true });
  await page.getByTestId('reset-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('SETUP');
  await page.getByTestId('start-battle').click();
  await expect
    .poll(() =>
      page.evaluate(() => {
        const worker = window.observedWorkers.at(-1);
        const starts = worker?.sent.filter((m) => m.type === 'start') ?? [];
        const start = starts.at(-1);
        const msg = worker?.received.find(
          (m) => m.type === 'compactSnapshot' && m.battleId === start?.battleId,
        );
        return (
          starts.length === 2 &&
          msg?.type === 'compactSnapshot' &&
          msg.tick === 0 &&
          !msg.terrainDelta
        );
      }),
    )
    .toBe(true);
});

test('Officer Mode redirects a battery without moving the commander or revealing hidden guns', async ({
  page,
}) => {
  await page.goto('/');
  await page.getByTestId('open-officer-mode').click();
  await page.getByTestId('officer-scenario-select').selectOption('scenario:hamlet-1914');
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('officer-viewer-locked')).toBeVisible();
  await page.getByTestId('request-fire').click();
  await clickMap(page, 170, 80);
  await expect
    .poll(() =>
      page.evaluate(() => {
        const w = window.observedWorkers.at(-1);
        const order = w?.sent.findLast((m) => m.type === 'issueOrder');
        const accepted = w?.received.some((m) => m.type === 'orderIssued');
        const initial = w?.received.find((m) => m.type === 'compactSnapshot');
        return [
          order?.type === 'issueOrder' ? order.order.payload.kind : null,
          accepted,
          initial?.type === 'compactSnapshot'
            ? initial.emplacedWeapons.map((g) => g.definitionId)
            : null,
        ];
      }),
    )
    .toEqual(['requestFire', true, ['canon-75']]);
});
