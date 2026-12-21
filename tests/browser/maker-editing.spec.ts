// Map Maker editing over the real Worker/WASM path: a recorded plan step against the armed tool
// (#91), modal dialogs and the keyboard (#93), the resize preview against the resize (#94),
// refused numbers (#95), the starting commander after a soldier goes (#101), a gun's ammunition
// after a change of type (#102), and tool settings across a test battle (#107).
import { expect, test, type Page } from '@playwright/test';
import { resizeScenario } from '../../apps/web/src/lib/editor';
import { describeResize, resizeLosses } from '../../apps/web/src/lib/resize-preview';
import type { Scenario } from '../../apps/web/src/lib/types';
import { withUnitsRemoved } from '../../apps/web/src/lib/unit-selection';
import { analyzed, mapPosition, observeWorkers } from './helpers';
import { applyAt, fixture, importFile, makerTab, openMaker } from './library-helpers';

test.beforeEach(async ({ page }) => {
  await observeWorkers(page);
  await page.emulateMedia({ reducedMotion: 'reduce' });
});

/** The current document's scenario, once the Worker has been sent the latest edit. */
async function current(page: Page): Promise<Scenario> {
  await expect(page.getByText(/Draft can be saved|Ready to test|Fix structural/)).toBeVisible();
  const scenario = await analyzed(page);
  if (!scenario) throw new Error('no scenario was sent for analysis');
  return scenario;
}

const arm = (page: Page, tool: string) => page.getByTestId(`maker-tool-${tool}`).click();

/** Imports the 8 × 8 library fixture as changed by `edit`. */
async function openFixture(page: Page, edit: (scenario: Scenario) => void) {
  const document = fixture('Editing fixture');
  edit(document.scenario as unknown as Scenario);
  await openMaker(page);
  await makerTab(page, 'Library');
  await importFile(page, document);
}

async function selectSoldier(page: Page, label: string) {
  await makerTab(page, 'Forces');
  await page.getByRole('button', { name: label }).click();
}

/** Presses `key` with nothing focused, as after a click on the map. */
async function pressOnPage(page: Page, key: string) {
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  await page.keyboard.press(key);
}

for (const armed of ['obstacle', 'room', 'surface'] as const) {
  test(`recording a standing plan leaves the armed ${armed} tool out`, async ({ page }) => {
    await openMaker(page);
    await arm(page, armed === 'surface' ? 'surface' : 'obstacle');
    if (armed === 'room') await page.getByTestId('room-material').selectOption({ index: 1 });
    if (armed === 'surface') {
      await page.locator('.tool-settings select').first().selectOption({ index: 3 });
    }
    await makerTab(page, 'Forces');
    await page.getByTestId('add-group-0').click();
    const before = await current(page);
    await page.getByTestId('plan-record-main').click();

    const at = async (x: number, y: number) =>
      (await mapPosition(page, x, y, page.locator('.maker canvas'), before.map)).page;
    const [from, to] = [await at(40, 40), await at(48, 44)];
    await page.mouse.move(from.x, from.y);
    await page.mouse.down();
    await page.mouse.move(to.x, to.y, { steps: 6 });
    await page.mouse.up();
    await expect(page.getByTestId('plan-step')).toHaveCount(1);
    // Still recording the same squad: a second click adds the second step.
    await page.mouse.click(to.x, to.y);
    await expect(page.getByTestId('plan-step')).toHaveCount(2);
    await expect(page.getByTestId('group-standing-plan')).toBeVisible();

    const after = await current(page);
    expect(after.map).toEqual(before.map);
    expect(after.groups[0].standingPlan?.steps).toHaveLength(2);

    // Recording over, the tool works again.
    await page.getByTestId('plan-record-main').click();
    await page.mouse.click(from.x, from.y);
    await expect.poll(async () => (await current(page)).map).not.toEqual(before.map);
  });
}

test('an open dialog keeps shortcuts off the map, holds focus and cancels on Escape', async ({
  page,
}) => {
  await openMaker(page);
  await page.getByRole('button', { name: 'Save', exact: true }).first().click();
  await expect(page.getByText('Unsaved changes', { exact: true })).toHaveCount(0);
  await arm(page, 'soldier');
  await applyAt(page, 10, 10);
  expect((await current(page)).units).toHaveLength(1);
  await makerTab(page, 'Library');
  const item = page.locator('.library-item');
  const opener = item.getByRole('button', { name: 'Delete', exact: true });
  const dialog = (name: string) => page.getByRole('dialog', { name, exact: true });

  // Delete: opens on Cancel, Tab goes round inside, and focus returns to the opener.
  const del = dialog('Delete scenario');
  await opener.click();
  await expect(del.getByRole('button', { name: 'Cancel' })).toBeFocused();
  await page.keyboard.press('Delete');
  await page.keyboard.press('Tab');
  await expect(del.getByRole('button', { name: 'Delete' })).toBeFocused();
  await page.keyboard.press('Shift+Tab');
  await expect(del.getByRole('button', { name: 'Cancel' })).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(del).toHaveCount(0);
  await expect(opener).toBeFocused();

  // The same with nothing focused: Delete and Ctrl+Z reach neither the soldier nor the history.
  await opener.click();
  await pressOnPage(page, 'Delete');
  await page.keyboard.press('Control+z');
  await expect(del).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(del).toHaveCount(0);
  await expect(item).toHaveCount(1);

  const rename = dialog('Rename scenario');
  await item.getByRole('button', { name: 'Rename', exact: true }).click();
  await expect(rename.getByRole('textbox')).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(rename).toHaveCount(0);

  const guard = dialog('Unsaved changes');
  await page.getByRole('combobox', { name: /Copy built-in/ }).selectOption('ridge');
  await expect(guard.getByRole('button', { name: 'Save' })).toBeFocused();
  await pressOnPage(page, 'Delete');
  await page.keyboard.press('Escape');
  await expect(guard).toHaveCount(0);
  expect((await current(page)).units).toHaveLength(1);

  // With the dialogs closed, Delete removes the soldier as before.
  await pressOnPage(page, 'Delete');
  await expect.poll(async () => (await current(page)).units.length).toBe(0);
});

test('the resize preview names everything the resize takes away', async ({ page }) => {
  await openFixture(page, (s) => {
    s.map.obstacles.push({ x: 2, y: 6, width: 4, height: 1, heightMetres: 1 });
  });
  await arm(page, 'emplaced');
  await applyAt(page, 6, 2);
  await arm(page, 'objective');
  await page.getByLabel('Objective radius').fill('1');
  await applyAt(page, 6, 4);
  await makerTab(page, 'Scenario');
  await page.getByLabel('Width', { exact: true }).fill('5');
  await page.getByRole('button', { name: 'Preview resize' }).click();
  const losses = page.getByTestId('resize-losses');
  await expect(losses).toHaveText(
    'Northwest anchor. Removes 1 soldier, 1 crewed gun, 1 objective and 1 patrol point. Clips 1 obstacle.',
  );
  await page.getByLabel('Width', { exact: true }).fill('');
  await expect(losses).toContainText('Enter a width and height');
  await page.getByLabel('Width', { exact: true }).fill('5');

  const before = await current(page);
  await page.getByRole('button', { name: 'Apply resize' }).click();
  await expect(page.getByText('5 × 8', { exact: true })).toBeVisible();
  const after = await current(page);
  const lost = (of: (s: Scenario) => readonly unknown[]) => of(before).length - of(after).length;
  expect([
    lost((s) => s.units),
    lost((s) => s.emplacedWeapons ?? []),
    lost((s) => s.objectiveZones),
    lost((s) => s.map.patrol),
    lost((s) => s.map.obstacles),
  ]).toEqual([1, 1, 1, 1, 0]);
});

test('resize losses count rooms, batteries and obstacles, and say when there are none', () => {
  const s = fixture().scenario as unknown as Scenario;
  s.map.obstacles.push({ x: 6, y: 0, width: 1, height: 1, heightMetres: 1 });
  s.map.battlefield = {
    rooms: [{ x: 1, y: 1, material: 'wood' }],
    batteries: [6, 7].map((x) => ({ target: { x, y: 1 } })),
  } as unknown as NonNullable<Scenario['map']['battlefield']>;
  expect(describeResize(resizeLosses(s, 8, 8))).toBe('Nothing is removed.');
  expect(describeResize(resizeLosses(s, 9, 9))).toBe('Nothing is removed.');
  expect(describeResize(resizeLosses(s, 4, 8))).toBe(
    'Removes 1 soldier, 1 patrol point, 1 obstacle, 1 room and 2 batteries. Clips 1 obstacle.',
  );
});

test('refused numbers leave the item alone, say why and restore the field', async ({ page }) => {
  await openFixture(page, (s) => {
    s.units[0].position = { x: 1.5, y: 1.5 };
  });
  const alert = page.locator('.stage').getByRole('alert');
  /** Types `bad` in `field` and expects `reason`, with the field back at `value`. */
  const refuses = async (label: string, bad: string, value: string, reason: string | RegExp) => {
    const field = page.getByLabel(label, { exact: true });
    await field.fill(bad);
    await field.blur();
    await expect(alert).toHaveText(reason);
    await expect(field).toHaveValue(value);
  };

  await selectSoldier(page, '#1 North');
  const start = await current(page);
  for (const bad of ['9999', '-1', '8', '']) {
    await refuses('Selected X', bad, '1.5', 'X must be at least 0 and less than 8.');
  }
  await refuses('Selected Y', '', '1.5', 'Y must be at least 0 and less than 8.');
  expect(await current(page)).toEqual(start);
  // A good value is taken and the message goes.
  await page.getByLabel('Selected X', { exact: true }).fill('2.5');
  await page.getByLabel('Selected X', { exact: true }).blur();
  await expect(alert).toHaveCount(0);
  await expect.poll(async () => (await current(page)).units[0].position.x).toBe(2.5);

  await arm(page, 'emplaced');
  await applyAt(page, 6, 2);
  await refuses('Emplaced X', '', '6.5', 'X must be at least 0 and less than 8.');

  // The fixture's wall: 2 × 1 at (3, 3).
  await arm(page, 'select');
  await applyAt(page, 3, 3);
  const walls = (await current(page)).map.obstacles;
  await refuses('Selected X', '2.5', '3', 'Obstacle X must be a whole number from 0 to 6.');
  await refuses('Selected Y', '8', '3', 'Obstacle Y must be a whole number from 0 to 7.');
  await refuses('Obstacle width', '6', '2', 'Obstacle width must be a whole number from 1 to 5.');
  await refuses('Obstacle depth', '', '1', 'Obstacle depth must be a whole number from 1 to 5.');
  for (const bad of ['0', '', '99999']) {
    await refuses('Height (m)', bad, '0.9', /^Obstacle height must be more than 0/);
  }
  expect((await current(page)).map.obstacles).toEqual(walls);
});

test('a starting commander who is removed or changes side is forgotten', async ({ page }) => {
  await openFixture(page, (s) => {
    s.officerMode = { playerFaction: 0, commanderUnitId: 1, allowAllSeeingViewer: true };
    s.units.push({ ...structuredClone(s.units[0]), id: 3, position: { x: 1.5, y: 4.5 } });
  });
  const config = async () => (await current(page)).officerMode;
  const kept = { playerFaction: 0, allowAllSeeingViewer: true };

  // Someone else goes: the commander stays.
  await selectSoldier(page, '#3 North');
  await pressOnPage(page, 'Delete');
  await expect.poll(async () => (await current(page)).units.length).toBe(2);
  expect(await config()).toEqual({ ...kept, commanderUnitId: 1 });

  await selectSoldier(page, '#1 North');
  await page.getByLabel('Selected faction').selectOption('1');
  await expect.poll(config).toEqual(kept);
  await page.getByRole('button', { name: 'Undo', exact: true }).click();
  await expect.poll(config).toEqual({ ...kept, commanderUnitId: 1 });

  await selectSoldier(page, '#1 North');
  await pressOnPage(page, 'Delete');
  await expect.poll(config).toEqual(kept);
});

test('removing several soldiers and resizing also forget a lost commander', () => {
  const s = fixture().scenario as unknown as Scenario;
  s.officerMode = { playerFaction: 1, commanderUnitId: 2, allowAllSeeingViewer: false };
  const kept = { playerFaction: 1, allowAllSeeingViewer: false };
  expect(withUnitsRemoved(s, [1, 2]).officerMode).toEqual(kept);
  expect(withUnitsRemoved(s, [1]).officerMode).toEqual(s.officerMode);
  expect(resizeScenario(s, 4, 8).officerMode).toEqual(kept);
  expect(resizeScenario(s, 7, 7).officerMode).toEqual(s.officerMode);
  delete s.officerMode;
  expect(withUnitsRemoved(s, [2])).not.toHaveProperty('officerMode');
});

test("a gun comes with its team's ammunition, also after a change of type", async ({ page }) => {
  await openMaker(page);
  const loads = await page.evaluate(() => {
    const ready = window.observedWorkers.at(-1)!.received.find((m) => m.type === 'ready');
    if (ready?.type !== 'ready') throw new Error('Catalog unavailable');
    return Object.fromEntries(
      ready.catalog.squadTemplates.flatMap((t) =>
        t.gun ? [[t.gun.definitionId, t.gun.ammoRounds]] : [],
      ),
    );
  });
  expect(loads['canon-75']).toBeGreaterThan(1);
  await arm(page, 'emplaced');
  await page.getByLabel('Crewed gun type').selectOption('mg-08');
  await applyAt(page, 20, 20);
  const gun = async () => {
    const [m] = (await current(page)).emplacedWeapons ?? [];
    return [m?.definitionId, m?.ammoRounds];
  };
  await expect.poll(gun).toEqual(['mg-08', loads['mg-08']]);
  await page.getByTestId('emplaced-definition').selectOption('canon-75');
  await expect.poll(gun).toEqual(['canon-75', loads['canon-75']]);
  await expect(page.getByTestId('emplaced-ammo')).toHaveValue(String(loads['canon-75']));
  await page.getByTestId('emplaced-definition').selectOption('mg-08');
  await expect.poll(gun).toEqual(['mg-08', loads['mg-08']]);
});

test('every placing setting survives a test battle', async ({ page }) => {
  await openMaker(page);
  await arm(page, 'soldier');
  await applyAt(page, 10, 10);
  await page.getByLabel('Faction', { exact: true }).selectOption('1');
  await applyAt(page, 60, 10);

  const settings: [tool: string, field: ReturnType<Page['locator']>, value: string][] = [
    ['obstacle', page.getByTestId('room-material'), 'remove'],
    ['squad', page.getByLabel('Squad template'), 'fr-escouade-1914'],
    ['squad', page.getByLabel('Squad formation'), 'line'],
    ['emplaced', page.getByLabel('Crewed gun type'), 'canon-75'],
    ['objective', page.getByLabel('Objective zone shape'), 'rect'],
  ];
  for (const [tool, field, value] of settings) {
    await arm(page, tool);
    await field.selectOption(value);
  }
  const radius = page.getByLabel('Objective radius');
  await radius.fill('5');

  await expect(page.getByRole('button', { name: 'Test battle' })).toBeEnabled();
  await page.getByRole('button', { name: 'Test battle' }).click();
  await expect(page.getByTestId('battle-status')).toBeVisible();
  await page.getByRole('button', { name: /MapMaker/i }).click();
  await expect(page.getByText(/Ready to test/)).toBeVisible();

  for (const [tool, field, value] of settings) {
    await arm(page, tool);
    await expect(field).toHaveValue(value);
  }
  await expect(radius).toHaveValue('5');
});
