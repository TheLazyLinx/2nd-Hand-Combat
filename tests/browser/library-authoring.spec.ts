// Map Maker authoring saved through the library: resizing, layout errors, terrain tools, imported IDs, obstacles, patrol points, and brush strokes.
import { test, expect } from '@playwright/test';
import { observeWorkers } from './helpers';
import { exported, fixture, importFile, makerTab, openMaker } from './library-helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

test('shrinking clips authored objects and undo restores every scenario field', async ({
  page,
}, info) => {
  await openMaker(page);
  const original = fixture('Resize authored terrain');
  original.scenario.map.surfaces[9] = 'road';
  original.scenario.map.elevations[10] = -0.2;
  await importFile(page, original);
  await page.getByLabel('Width', { exact: true }).fill('4');
  await page.getByLabel('Height', { exact: true }).fill('4');
  await page.getByRole('button', { name: 'Preview resize' }).click();
  await expect(
    page.getByText(/Removes 1 soldier and 1 patrol point\. Clips 1 obstacle\./),
  ).toBeVisible();
  await page.getByRole('button', { name: 'Apply resize' }).click();
  const resized = await exported(page, info.outputPath('resized.json'));
  expect(resized.scenario.map.surfaces).toHaveLength(16);
  expect(resized.scenario.map.surfaces[5]).toBe('road');
  expect(resized.scenario.map.elevations[6]).toBe(-0.2);
  expect(resized.scenario.map.obstacles).toEqual([
    { x: 3, y: 3, width: 1, height: 1, heightMetres: 0.9 },
  ]);
  expect(resized.scenario.map.patrol).toEqual([{ x: 2.5, y: 2.5 }]);
  expect(resized.scenario.units).toEqual([original.scenario.units[0]]);
  await page.getByRole('button', { name: 'Undo', exact: true }).click();
  expect(await exported(page, info.outputPath('restored.json'))).toEqual(original);
});

test('layout errors remain portable drafts and fixing the selected soldier enables play', async ({
  page,
}, info) => {
  await openMaker(page);
  const draft = fixture('Blocked soldier draft');
  draft.scenario.units[0].position = { x: 3.5, y: 3.5 };
  await importFile(page, draft);
  await expect(page.getByRole('button', { name: 'Test battle' })).toBeDisabled();
  expect(await exported(page, info.outputPath('draft.json'))).toEqual(draft);
  await makerTab(page, 'Forces');
  await page.getByRole('button', { name: '#1 North', exact: true }).click();
  await page.getByLabel('Selected X', { exact: true }).fill('1.5');
  await page.getByLabel('Selected Y', { exact: true }).fill('1.5');
  await page.getByLabel('Selected X', { exact: true }).focus();
  await expect(page.getByRole('button', { name: 'Test battle' })).toBeEnabled();
});

test('surface and elevation tools update the real terrain analysis and undo as gestures', async ({
  page,
}, info) => {
  await openMaker(page);
  await page.getByRole('combobox', { name: /Surface/ }).selectOption('road');
  await page.getByLabel('Edit column').fill('2');
  await page.getByLabel('Edit row').fill('2');
  await page.getByRole('button', { name: 'Apply at coordinates' }).click();
  await page.getByRole('button', { name: 'Raise', exact: true }).click();
  await page.getByLabel('Elevation amount').fill('0.2');
  await page.getByRole('button', { name: 'Apply at coordinates' }).click();
  let document = await exported(page, info.outputPath('painted.json'));
  expect(document.scenario.map.surfaces[2 * 128 + 2]).toBe('road');
  expect(document.scenario.map.elevations[3 * 129 + 3]).toBeCloseTo(0.2);
  await page.getByRole('button', { name: 'Undo', exact: true }).click();
  document = await exported(page, info.outputPath('undone.json'));
  expect(document.scenario.map.elevations.every((value: number) => value === 0)).toBe(true);
  expect(document.scenario.map.surfaces[2 * 128 + 2]).toBe('road');
});

test('imported faction and unit IDs remain usable when authoring and deploying', async ({
  page,
}) => {
  await openMaker(page);
  const document = fixture('Stable imported IDs');
  const [north, south] = document.scenario.factions;
  document.scenario.factions = [
    { ...north, id: 10 },
    { ...south, id: 20 },
  ];
  document.scenario.units[0].faction = 10;
  document.scenario.units[0].id = 0xffffffff;
  document.scenario.units[1].faction = 20;
  await importFile(page, document);
  await page.getByRole('button', { name: 'Soldier', exact: true }).click();
  await page.getByLabel('Edit column').fill('1');
  await page.getByLabel('Edit row').fill('5');
  await page.getByRole('button', { name: 'Apply at coordinates' }).click();
  await makerTab(page, 'Forces');
  await expect(page.getByRole('button', { name: '#1 North', exact: true })).toBeVisible();
  await makerTab(page, 'Selected');
  await page.getByLabel('Selected faction', { exact: true }).selectOption('20');
  await makerTab(page, 'Forces');
  await expect(page.getByRole('button', { name: '#1 South', exact: true })).toBeVisible();
  await makerTab(page, 'Selected');
  await page.getByLabel('Selected faction', { exact: true }).selectOption('10');
  await page.getByRole('button', { name: 'Test battle' }).click();
  await expect(page.getByTestId('faction-10')).toContainText('Infantry #1');
  await expect(page.getByTestId('faction-20')).toContainText('Infantry #2');
  await expect(page.getByTestId('start-battle')).toBeEnabled();
});

test('numeric obstacle properties author a rectangular solid footprint', async ({ page }, info) => {
  await openMaker(page);
  await page.getByRole('button', { name: 'Obstacle', exact: true }).click();
  await page.getByLabel('Edit column').fill('4');
  await page.getByLabel('Edit row').fill('4');
  await page.getByRole('button', { name: 'Apply at coordinates' }).click();
  await page.getByLabel('Obstacle width', { exact: true }).fill('3');
  await page.getByLabel('Obstacle depth', { exact: true }).fill('2');
  await page.getByLabel('Obstacle width', { exact: true }).focus();
  const document = await exported(page, info.outputPath('rectangular-obstacle.json'));
  expect(document.scenario.map.obstacles).toEqual([
    { x: 4, y: 4, width: 3, height: 2, heightMetres: 0.9 },
  ]);
});

test('patrol points retain authored order and reordering is undoable', async ({ page }, info) => {
  await openMaker(page);
  await page.getByRole('button', { name: 'Patrol', exact: true }).click();
  for (const coordinate of [2, 6]) {
    await page.getByLabel('Edit column').fill(String(coordinate));
    await page.getByLabel('Edit row').fill(String(coordinate));
    await page.getByRole('button', { name: 'Apply at coordinates' }).click();
  }
  await page.getByRole('button', { name: 'Move earlier', exact: true }).click();
  expect(
    (await exported(page, info.outputPath('ordered-patrol.json'))).scenario.map.patrol,
  ).toEqual([
    { x: 6.5, y: 6.5 },
    { x: 2.5, y: 2.5 },
  ]);
  await page.getByRole('button', { name: 'Undo', exact: true }).click();
  expect(
    (await exported(page, info.outputPath('restored-patrol.json'))).scenario.map.patrol,
  ).toEqual([
    { x: 2.5, y: 2.5 },
    { x: 6.5, y: 6.5 },
  ]);
});

test('a sparse pointer stroke paints continuously and undo removes the entire gesture', async ({
  page,
}, info) => {
  await openMaker(page);
  await page.getByRole('combobox', { name: /Surface/ }).selectOption('road');
  const canvas = page.locator('.maker canvas'),
    box = await canvas.boundingBox();
  if (!box) throw new Error('Missing editor canvas');
  const scale = Math.min(box.width / 128, box.height / 80);
  const origin = {
    x: box.x + (box.width - scale * 128) / 2,
    y: box.y + (box.height - scale * 80) / 2,
  };
  await page.mouse.move(origin.x + 1.5 * scale, origin.y + 1.5 * scale);
  await page.mouse.down();
  await page.mouse.move(origin.x + 8.5 * scale, origin.y + 1.5 * scale);
  await page.mouse.up();
  const document = await exported(page, info.outputPath('pointer-stroke.json'));
  expect(document.scenario.map.surfaces.slice(129, 137)).toEqual(Array(8).fill('road'));
  await page.getByRole('button', { name: 'Undo', exact: true }).click();
  expect(
    (await exported(page, info.outputPath('pointer-undone.json'))).scenario.map.surfaces.every(
      (value: string) => value === 'open',
    ),
  ).toBe(true);
});
