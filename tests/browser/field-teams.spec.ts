// Complete field gun teams in Skirmish and Map Maker.
import { expect, test } from '@playwright/test';
import { analyzed, clickMap, observeWorkers, openSkirmish } from './helpers';
import { applyAt, exported, makerTab, openMaker } from './library-helpers';

test('Skirmish rotates and deploys a French 75 with its officer and gunners', async ({ page }) => {
  await observeWorkers(page);
  await openSkirmish(page);
  await page.getByTestId('deploy-squad-fr-75-team-1914').click();
  await page.keyboard.press('r');
  await clickMap(page, 20.5, 40.5);
  await expect.poll(async () => (await analyzed(page))?.units.length).toBe(6);
  const s = (await analyzed(page))!;
  const gun = s.emplacedWeapons[0];
  expect(gun).toMatchObject({
    definitionId: 'canon-75',
    ammoRounds: 30,
    assignedGroup: s.groups[0].id,
  });
  expect(gun.facingRad).not.toBe(0);
  expect(s.units.find((u) => u.id === s.groups[0].leader)?.definitionId).toBe(
    'fr-artillery-officer-1914',
  );
  expect(
    s.units.filter((u) => u.definitionId === 'fr-gunner-1914' && u.group === gun.assignedGroup),
  ).toHaveLength(5);
});

test('Map Maker places a German field team as one undoable edit', async ({ page }, info) => {
  await openMaker(page);
  await page.getByRole('button', { name: 'Squad', exact: true }).click();
  await page.getByTestId('squad-tool-template').selectOption('de-77-team-1914');
  await applyAt(page, 20, 40);
  const read = async (name: string) =>
    (await exported(page, info.outputPath(name + '.json'))).scenario;
  const s = await read('team');
  expect(s.units.map((u: { definitionId: string }) => u.definitionId)).toEqual([
    'de-artillery-officer-1914',
    ...Array(5).fill('de-gunner-1914'),
  ]);
  expect(s.emplacedWeapons[0]).toMatchObject({
    definitionId: 'fk-77',
    ammoRounds: 24,
    assignedGroup: s.groups[0].id,
  });
  await page.getByRole('button', { name: 'Undo', exact: true }).click();
  expect(await read('undo')).toMatchObject({ units: [], groups: [], emplacedWeapons: [] });
  await page.getByRole('button', { name: 'Redo', exact: true }).click();
  expect(await read('redo')).toEqual(s);
});

test('editing MG training preserves artillery training and restores defaults', async ({
  page,
}, info) => {
  await openMaker(page);
  await page.getByRole('button', { name: 'Squad', exact: true }).click();
  await page.getByTestId('squad-tool-template').selectOption('fr-75-team-1914');
  await applyAt(page, 20, 40);
  await makerTab(page, 'Forces');
  await page.getByRole('button', { name: '#2 North', exact: true }).click();
  const mg = page.getByTestId('unit-mg-training');
  const artillery = page.getByTestId('unit-artillery-training');
  const read = async (name: string) =>
    (await exported(page, info.outputPath(name + '.json'))).scenario.units[1];
  await mg.selectOption('trained');
  expect((await read('both')).proficiencies).toEqual(['fieldArtillery', 'heavyMg']);
  await artillery.selectOption('untrained');
  expect((await read('mg')).proficiencies).toEqual(['heavyMg']);
  await mg.selectOption('');
  expect((await read('neither')).proficiencies).toEqual([]);
  await artillery.selectOption('');
  expect(await read('default')).not.toHaveProperty('proficiencies');
});
