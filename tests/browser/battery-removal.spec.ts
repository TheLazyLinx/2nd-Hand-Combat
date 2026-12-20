// Faction deletion must include its off-map battery in document history.
import { expect, test } from '@playwright/test';
import { applyAt, exported, makerTab, openMaker } from './library-helpers';

test('removing a faction removes its battery in the same undo step', async ({ page }, info) => {
  await openMaker(page);
  await page.getByRole('button', { name: 'Obstacle', exact: true }).click();
  await page.getByTestId('room-material').selectOption('timber');
  await applyAt(page, 20, 20);
  await makerTab(page, 'Forces');
  await page.getByRole('button', { name: 'Add faction' }).click();
  await page.getByLabel('Faction 2 name').fill('East');
  await page.getByLabel('Faction 2 name').blur();
  await makerTab(page, 'Scenario');
  for (const name of ['North', 'East']) {
    await page.getByRole('button', { name: new RegExp('Add battery .*' + name) }).click();
  }
  const field = async (name: string) =>
    (await exported(page, info.outputPath(name + '.json'))).scenario.map.battlefield;
  const before = await field('before');
  expect(before.batteries).toHaveLength(2);
  await makerTab(page, 'Forces');
  await page.getByTestId('editor-faction-2').getByText('Remove').click();
  const after = await field('after');
  expect(after).toEqual({ rooms: before.rooms, batteries: [before.batteries[0]] });
  await page.getByRole('button', { name: 'Undo', exact: true }).click();
  expect(await field('undo')).toEqual(before);
  await page.getByRole('button', { name: 'Redo', exact: true }).click();
  expect(await field('redo')).toEqual(after);
});
