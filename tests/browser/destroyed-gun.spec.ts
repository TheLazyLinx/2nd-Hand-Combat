// A gun knocked out by shellfire reads as destroyed everywhere it is named: the hover card, the
// squad list, its status panel and the symbol key.
import { expect, test, type Page } from '@playwright/test';
import { CompactSnapshotView } from '../../apps/web/src/lib/compact-snapshot';
import { hoverCard } from '../../apps/web/src/lib/hover-card';
import { gunStatusPills } from '../../apps/web/src/lib/live-status';
import type { Catalog, EmplacedWeaponSnapshot, Scenario } from '../../apps/web/src/lib/types';
import { latestFrame, mapPosition, observeWorkers } from './helpers';
import { fixture, importFile, openMaker } from './library-helpers';

test('the hover card says a gun is destroyed, not its state, crew or rounds', () => {
  const gun = {
    id: 1,
    definitionId: 'mg-08',
    position: { x: 5, y: 5 },
    facingRad: 0,
    state: 'emplaced',
    faction: 1,
    assignedGroup: 7,
    crewIds: [],
    loadedRounds: 0,
    reserveRounds: 0,
    jammed: true,
    knownTick: 10,
    destroyed: false,
  } as unknown as EmplacedWeaponSnapshot;
  const scenario = {
    factions: [{ id: 1, name: 'Germany', color: 0x4b5340 }],
    groups: [{ id: 7, name: 'MG-Trupp', faction: 1 }],
    units: [],
  } as unknown as Scenario;
  const catalog = {
    units: [],
    emplacedWeapons: [{ id: 'mg-08', name: 'MG 08' }],
  } as unknown as Catalog;
  const card = (mount: EmplacedWeaponSnapshot) => {
    const frame = new CompactSnapshotView(
      10,
      0.5,
      0,
      new ArrayBuffer(0),
      null,
      [],
      [],
      [],
      null,
      [],
      [mount],
    );
    return hoverCard(scenario, catalog, frame, { x: 5, y: 5 });
  };
  expect(card(gun)?.lines).toEqual(['Germany · MG-Trupp', 'Emplaced · Jammed · crew 0 · 0 rounds']);
  const wreck = { ...gun, destroyed: true };
  expect(card(wreck)).toEqual({
    kind: 'gun',
    title: 'MG 08',
    lines: ['Germany · MG-Trupp', 'Destroyed'],
  });
  expect(gunStatusPills(gun)).toEqual(['Jammed']);
  expect(gunStatusPills(wreck)).toEqual([]);
});

/**
 * An uncrewed MG 08 between two walls, shelled by the battery the North's officer directs; a
 * soldier waits at each end.
 */
async function shellTheGun(page: Page) {
  const doc = fixture('Shelled gun');
  const [width, height] = [60, 30];
  const target = { x: 30, y: 15 };
  const battery = {
    faction: 0,
    gun: 'canon-75',
    target,
    shell: 'he',
    rounds: 100,
    startSeconds: 1,
    intervalSeconds: 2,
    holdForOrders: true,
    liftForFriendlies: false,
  };
  const scenario = {
    ...doc.scenario,
    timeLimit: 600,
    map: {
      width,
      height,
      surfaces: Array(width * height).fill('open'),
      elevations: Array((width + 1) * (height + 1)).fill(0),
      obstacles: [6, 53].map((x) => ({ x, y: 0, width: 1, height, heightMetres: 3 })),
      patrol: [{ x: 3.5, y: 15.5 }],
      battlefield: { rooms: [], batteries: [battery] },
    },
    units: [
      { faction: 0, definitionId: 'fr-infantry-1914', x: 1.5 },
      { faction: 1, definitionId: 'de-infantry-1914', x: 58.5 },
    ].map(({ faction, definitionId, x }) => ({
      id: faction + 1,
      faction,
      definitionId,
      position: { x, y: 1.5 },
      doctrine: { mission: 'hold' },
    })),
    emplacedWeapons: [
      {
        id: 1,
        definitionId: 'mg-08',
        position: { x: 30, y: 15 },
        facingRad: Math.PI,
        initialState: 'emplaced',
        initialFaction: 1,
        ammoRounds: 500,
      },
    ],
  };
  await openMaker(page);
  await importFile(page, { ...doc, scenario });
  await page.getByRole('button', { name: 'Test battle', exact: true }).click();
  await page.getByTestId('speed-4').click();
  // No enemy stands near the gun, so only an officer's request brings the shells down on it. A
  // Skirmish has no officer: give the battle one as it starts, and send his request after it.
  await page.evaluate((center) => {
    const { worker } = window.observedWorkers.at(-1)!;
    const post = worker.postMessage.bind(worker);
    worker.postMessage = (message) => {
      if (message.type !== 'start') return post(message);
      const officerMode = { playerFaction: 0, commanderUnitId: 1, allowAllSeeingViewer: true };
      post({ ...message, scenario: { ...message.scenario, officerMode } });
      const order = {
        target: { kind: 'commanderSelf' },
        payload: { kind: 'requestFire', center },
      } as const;
      post({ type: 'issueOrder', battleId: message.battleId, requestId: 0, order });
    };
  }, target);
  await page.getByTestId('start-battle').click();
  await expect
    .poll(async () => (await latestFrame(page))?.emplacedWeapons[0]?.destroyed, { timeout: 60_000 })
    .toBe(true);
}

test('a gun destroyed in battle is marked in the squad list, hover card and symbol key', async ({
  page,
}) => {
  test.setTimeout(90_000);
  await observeWorkers(page);
  await shellTheGun(page);
  const row = page.getByTestId('roster-gun-1');
  await expect(row).toContainText('Destroyed');
  await expect(row).not.toContainText('Crew:');

  const at = await mapPosition(page, 30, 15);
  await page.mouse.move(at.page.x, at.page.y);
  await expect(page.getByTestId('hover-card')).toContainText('Destroyed');
  await expect(page.getByTestId('hover-card')).not.toContainText('Emplaced');

  await row.click();
  await expect(page.getByTestId('gun-state')).toHaveText('Destroyed');

  await page.getByTestId('open-symbol-key').click();
  await expect(
    page.getByTestId('symbol-key').getByText('Destroyed (crossed out)', { exact: true }),
  ).toBeVisible();
});
