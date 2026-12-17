// Full-strength platoon templates (H6): on a cleared 384 × 256 Bois-le-Comte map, one click deploys
// a French section (61) as its lieutenant's group with four escouades under it, and one a German
// Zug (73) in Skirmish Line with eight Gruppen under its Leutnant; the real Worker validates the
// setup and starts the battle. Results are read from the scenarios the page sends the Worker.
import { expect, test } from '@playwright/test';
import type { Scenario } from '../../apps/web/src/lib/types';
import { analyzed, clickMap, observeWorkers, openSkirmish, squadNamed } from './helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

/** The squads directly under `parent`, by name, with their soldiers. */
function squadsUnder(scenario: Scenario, parent: number) {
  return scenario.groups
    .filter((g) => g.parent === parent)
    .map((g) => ({ group: g, units: scenario.units.filter((u) => u.group === g.id) }));
}

test('a French section and a German Zug deploy whole as command trees and start a battle', async ({
  page,
}) => {
  await openSkirmish(page);
  await page.getByTestId('map-preset').selectOption('scenario:bois-le-comte-1914');
  await page.getByTestId('clear-forces').click();
  await page.getByTestId('confirm-clear').click();
  await expect.poll(async () => (await analyzed(page))?.units.length).toBe(0);

  await page.getByTestId('add-soldier-0').click();
  await page.getByTestId('nation-all').click();
  await page.getByTestId('deploy-squad-fr-section-1914').click();
  await clickMap(page, 90.5, 128.5);
  await expect
    .poll(async () => (await analyzed(page))?.units.filter((u) => u.faction === 0).length)
    .toBe(61);
  const french = (await analyzed(page))!;
  const section = squadNamed(french, 'Section 1')!;
  expect(section.units.map((u) => u.definitionId)).toEqual(['fr-officer-1914']);
  expect(section.group.leader).toBe(section.units[0].id);
  const escouades = squadsUnder(french, section.group.id);
  expect(escouades.map((s) => s.group.name)).toEqual([
    'Escouade 1',
    'Escouade 2',
    'Escouade 3',
    'Escouade 4',
  ]);
  for (const s of escouades) {
    expect(s.units).toHaveLength(15);
    const leader = s.units.find((u) => u.id === s.group.leader);
    expect(leader?.definitionId).toBe('fr-nco-1914');
    expect(s.group.doctrine.formation).toBeUndefined();
  }

  await page.getByTestId('add-soldier-1').click();
  await page.getByTestId('nation-all').click();
  await page.getByTestId('deploy-squad-de-zug-1914').click();
  await page.getByTestId('formation-skirmishLine').click();
  await clickMap(page, 300.5, 128.5);
  await expect
    .poll(async () => (await analyzed(page))?.units.filter((u) => u.faction === 1).length)
    .toBe(73);
  const both = (await analyzed(page))!;
  const zug = squadNamed(both, 'Zug 1')!;
  expect(zug.units.map((u) => u.definitionId)).toEqual(['de-officer-1914']);
  expect(zug.group.doctrine.formation).toBeUndefined();
  const gruppen = squadsUnder(both, zug.group.id);
  expect(gruppen).toHaveLength(8);
  for (const g of gruppen) {
    expect(g.units).toHaveLength(9);
    expect(g.group.faction).toBe(1);
    expect(g.group.doctrine.formation).toBe('skirmishLine');
  }

  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('RUNNING');
  const start = await page.evaluate(() =>
    window.observedWorkers.at(-1)?.sent.findLast((m) => m.type === 'start'),
  );
  expect(start?.type === 'start' && start.scenario.units.length).toBe(134);
});
