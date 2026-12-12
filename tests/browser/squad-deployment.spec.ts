// Squad deployment and multi-selection (UI overhaul): whole squad templates (an MG team with its
// emplaced gun, a rifle squad turned with R, an HQ dragged from the palette), Shift-click and box
// selection, forming a squad from loose soldiers, moving a selection by dragging it, the Map Maker
// squad tool with undo, and Officer Mode orders sent to several Shift-clicked squads. Results are
// read from the scenarios the page sends the real Worker for analysis, and its order commands.
import { expect, test } from '@playwright/test';
import type { Scenario } from '../../apps/web/src/lib/types';
import {
  analyzed,
  clickMap,
  dragOnMap,
  latestFrame,
  mapPosition,
  observeWorkers,
  openSkirmish,
  place,
  squadNamed,
} from './helpers';
import { openMaker } from './library-helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

test('an MG team deploys whole in one click with its gun emplaced and crewed by the team', async ({
  page,
}) => {
  await openSkirmish(page);
  await page.getByTestId('deploy-squad-fr-mg-team-1914').click();
  await clickMap(page, 20.5, 40.5);

  await expect(page.getByTestId('faction-0').locator('.roster-unit')).toHaveCount(5);
  await expect(page.getByTestId('selection-card')).toContainText('Mitrailleuse 1');
  await expect(page.getByTestId('deploy-squad-fr-mg-team-1914')).not.toHaveClass(/armed/);
  await expect
    .poll(async () => squadNamed(await analyzed(page), 'Mitrailleuse 1')?.units.length)
    .toBe(5);
  const scenario = await analyzed(page);
  const team = squadNamed(scenario, 'Mitrailleuse 1')!;
  // The five-man team of ADR 0029: chef de pièce, tireur, chargeur, aide-chargeur, pourvoyeur.
  expect(team.units.map((u) => u.definitionId)).toEqual([
    'fr-mg-leader-1914',
    'fr-mg-crew-1914',
    'fr-mg-crew-1914',
    'fr-mg-aide-1914',
    'fr-mg-ammo-1914',
  ]);
  expect(team.units.map((u) => u.id)).toContain(team.group.leader);
  expect(scenario!.emplacedWeapons).toEqual([
    expect.objectContaining({
      definitionId: 'st-etienne-1907',
      initialState: 'emplaced',
      initialFaction: 0,
      assignedGroup: team.group.id,
    }),
  ]);
});

test('a rifle squad deploys as a line facing the battle and R turns it before placing', async ({
  page,
}) => {
  await openSkirmish(page);
  const spread = (units: Scenario['units'], axis: 'x' | 'y') =>
    Math.max(...units.map((u) => u.position[axis])) -
    Math.min(...units.map((u) => u.position[axis]));

  // No enemy yet, so the squad faces the map centre (east): its line runs north to south.
  await page.getByTestId('deploy-squad-fr-escouade-1914').click();
  await clickMap(page, 12.5, 40);
  await expect
    .poll(async () => squadNamed(await analyzed(page), 'Escouade 1')?.units.length)
    .toBe(15);
  const first = squadNamed(await analyzed(page), 'Escouade 1')!;
  const riflemen = first.units.filter((u) => u.id !== first.group.leader);
  expect(spread(riflemen, 'x')).toBeLessThan(0.01);
  expect(spread(riflemen, 'y')).toBeCloseTo(19.5, 1);

  // Two presses of R (45° each) turn the next squad, also facing east, to face south: its line
  // runs west to east.
  await page.getByTestId('deploy-squad-fr-escouade-1914').click();
  const hover = (await mapPosition(page, 30.5, 40)).page;
  await page.mouse.move(hover.x, hover.y);
  await page.keyboard.press('r');
  await page.keyboard.press('r');
  await clickMap(page, 30.5, 40);
  await expect
    .poll(async () => squadNamed(await analyzed(page), 'Escouade 2')?.units.length)
    .toBe(15);
  const second = squadNamed(await analyzed(page), 'Escouade 2')!;
  const line = second.units.filter((u) => u.id !== second.group.leader);
  expect(spread(line, 'y')).toBeLessThan(0.01);
  expect(spread(line, 'x')).toBeCloseTo(19.5, 1);
});

test('a squad dragged from the palette lands where it is dropped', async ({ page }) => {
  await openSkirmish(page);
  const canvas = page.getByTestId('battlefield').locator('canvas');
  const { position } = await mapPosition(page, 24.5, 60.5);
  await page.getByTestId('deploy-squad-fr-hq-1914').dragTo(canvas, { targetPosition: position });
  await expect
    .poll(async () => squadNamed(await analyzed(page), 'Chef de section 1')?.units.length)
    .toBe(3);
  const hq = squadNamed(await analyzed(page), 'Chef de section 1')!;
  const leader = hq.units.find((u) => u.id === hq.group.leader)!;
  expect(leader.definitionId).toBe('fr-officer-1914');
  expect(Math.hypot(leader.position.x - 24.5, leader.position.y - 60.5)).toBeLessThan(1);
});

test('Shift-click bundles loose soldiers and G forms them into a squad with a leader', async ({
  page,
}) => {
  await openSkirmish(page);
  await place(page, 0, 10.5, 20.5);
  await place(page, 0, 12.5, 20.5);
  await place(page, 0, 14.5, 20.5);

  await clickMap(page, 10.5, 20.5);
  await expect(page.getByTestId('selected-unit')).toBeVisible();
  await clickMap(page, 12.5, 20.5, ['Shift']);
  await clickMap(page, 14.5, 20.5, ['Shift']);
  await expect(page.getByTestId('selection-card')).toContainText('3 soldiers');
  // Shift-clicking a selected soldier drops him from the bundle.
  await clickMap(page, 14.5, 20.5, ['Shift']);
  await expect(page.getByTestId('selection-card')).toContainText('2 soldiers');
  await clickMap(page, 14.5, 20.5, ['Shift']);

  await page.keyboard.press('g');
  await expect.poll(async () => squadNamed(await analyzed(page), 'Squad 1')?.units.length).toBe(3);
  const squad = squadNamed(await analyzed(page), 'Squad 1')!;
  expect(squad.group.leader).toBe(Math.min(...squad.units.map((u) => u.id)));
  await expect(page.getByTestId(`roster-squad-${squad.group.id}`)).toContainText('Squad 1');
  await expect(page.getByTestId('squad-name')).toHaveValue('Squad 1');
});

test('a box selection moves together when one of its soldiers is dragged', async ({ page }) => {
  await openSkirmish(page);
  await place(page, 0, 10.5, 20.5);
  await place(page, 0, 14.5, 20.5);
  await place(page, 0, 30.5, 20.5);

  await dragOnMap(page, [8, 18], [17, 23]);
  await expect(page.getByTestId('selection-card')).toContainText('2 soldiers');
  await dragOnMap(page, [10.5, 20.5], [10.5, 30.5]);

  await expect
    .poll(async () => (await analyzed(page))?.units.map((u) => [u.position.x, u.position.y]))
    .toEqual([
      [expect.closeTo(10.5, 0), expect.closeTo(30.5, 0)],
      [expect.closeTo(14.5, 0), expect.closeTo(30.5, 0)],
      [30.5, 20.5],
    ]);
});

test('the Map Maker squad tool places a whole MG team as one undoable step', async ({ page }) => {
  await openMaker(page);
  await expect.poll(async () => (await analyzed(page)) !== null).toBe(true);
  const before = (await analyzed(page))!;

  await page.getByRole('button', { name: 'squad', exact: true }).click();
  await page.getByTestId('squad-tool-template').selectOption('de-mg-team-1914');
  const canvas = page.locator('.maker canvas');
  const { position } = await mapPosition(page, 20.5, 40.5, canvas, { width: 128, height: 80 });
  await canvas.click({ position });

  await expect
    .poll(async () => squadNamed(await analyzed(page), 'MG-Trupp 1')?.units.length)
    .toBe(5);
  const placed = (await analyzed(page))!;
  const team = squadNamed(placed, 'MG-Trupp 1')!;
  expect(placed.emplacedWeapons.length).toBe(before.emplacedWeapons.length + 1);
  expect(placed.emplacedWeapons.at(-1)).toMatchObject({
    definitionId: 'mg-08',
    assignedGroup: team.group.id,
  });
  await expect(page.getByTestId('selection-card')).toContainText('MG-Trupp 1');

  await page.keyboard.press('Control+z');
  await expect.poll(async () => (await analyzed(page))?.units.length).toBe(before.units.length);
  const undone = (await analyzed(page))!;
  expect(undone.groups.length).toBe(before.groups.length);
  expect(undone.emplacedWeapons.length).toBe(before.emplacedWeapons.length);
});

test('Officer Mode sends one order to every Shift-clicked squad', async ({ page }) => {
  await page.goto('/');
  await page.getByTestId('open-officer-mode').click();
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('officer-battle-status')).toHaveText('RUNNING');
  await page.getByTestId('pause-battle').click();
  await expect(page.getByTestId('resume-battle')).toBeVisible();

  const scenario = await page.evaluate(() => {
    const start = window.observedWorkers.at(-1)?.sent.findLast((m) => m.type === 'start');
    return start?.type === 'start' ? start.scenario : null;
  });
  const frame = await latestFrame(page);
  if (!scenario?.officerMode || !frame) throw new Error('No Officer Mode battle is running.');
  const { playerFaction, commanderUnitId } = scenario.officerMode;
  // One clearly separated soldier from each of two squads the commander does not lead.
  const picks = scenario.groups
    .filter((g) => g.faction === playerFaction)
    .filter((g) => !scenario.units.some((u) => u.group === g.id && u.id === commanderUnitId))
    .map((g) => {
      const members = frame.units.filter(
        (u) => scenario.units.find((s) => s.id === u.id)?.group === g.id,
      );
      const clear = members.find((u) =>
        frame.units.every(
          (o) =>
            o.id === u.id ||
            Math.hypot(o.position.x - u.position.x, o.position.y - u.position.y) > 1.5,
        ),
      );
      return clear ? { group: g, unit: clear } : null;
    })
    .filter((pick) => pick !== null)
    .slice(0, 2);
  expect(picks).toHaveLength(2);
  const [a, b] = picks as NonNullable<(typeof picks)[number]>[];

  await clickMap(page, a.unit.position.x, a.unit.position.y);
  await expect(page.getByTestId('officer-target-select')).toHaveValue(`group:${a.group.id}`);
  await clickMap(page, b.unit.position.x, b.unit.position.y, ['Shift']);
  await expect(page.getByTestId('officer-also-ordering')).toContainText(b.group.name);

  await page.getByTestId('order-hold-here').click();
  await expect
    .poll(() =>
      page.evaluate(() =>
        (window.observedWorkers.at(-1)?.sent ?? []).flatMap((m) =>
          m.type === 'issueOrder' &&
          m.order.payload.kind === 'hold' &&
          m.order.target.kind === 'group'
            ? [m.order.target.groupId]
            : [],
        ),
      ),
    )
    .toEqual([a.group.id, b.group.id]);
});
