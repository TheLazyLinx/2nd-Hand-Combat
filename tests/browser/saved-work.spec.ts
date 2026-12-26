// Cross-tab recovery, setup history and fogged results through the real Worker and IndexedDB.
import { test, expect, type Page } from '@playwright/test';
import { analyzed, clickMap, observeWorkers, openSkirmish } from './helpers';
import {
  exported,
  fixture,
  importFile,
  makerTab,
  openFromLibrary,
  openMaker,
} from './library-helpers';
import type { SavedScenario } from '../../apps/web/src/lib/scenario-library';

test.beforeEach(async ({ page }) => observeWorkers(page));

function stored(page: Page) {
  return page.evaluate(
    () =>
      new Promise<SavedScenario[]>((resolve, reject) => {
        const req = indexedDB.open('2nd-hand-combat', 1);
        req.onerror = () => reject(req.error);
        req.onsuccess = () => {
          const db = req.result;
          const read = db.transaction('scenarios').objectStore('scenarios').getAll();
          read.onsuccess = () => resolve(read.result);
          read.onerror = () => reject(read.error);
          db.close();
        };
      }),
  );
}

for (const action of ['edit', 'rename', 'delete']) {
  test(`stale save after ${action} keeps both the stored state and an exportable draft`, async ({
    page,
    context,
  }, info) => {
    await openMaker(page);
    const doc = fixture();
    await importFile(page, doc);
    const [original] = await stored(page);
    const other = await context.newPage();
    await openMaker(other);
    await openFromLibrary(other, doc.name);
    const save = (tab: Page) =>
      tab.getByRole('button', { name: 'Save', exact: true }).first().click();
    if (action === 'edit') {
      await page.getByLabel('Seed', { exact: true }).fill('47');
      await page.keyboard.press('Tab');
      await expect(page.getByText('Ready to test', { exact: true })).toBeVisible();
      await save(page);
      await expect(page.getByText('Unsaved changes', { exact: true })).toHaveCount(0);
    } else {
      const name = action === 'rename' ? 'Rename' : 'Delete';
      await makerTab(page, 'Library');
      await page.locator('.library-item').getByRole('button', { name, exact: true }).click();
      const dialog = page.getByRole('dialog');
      if (action === 'rename') await dialog.getByRole('textbox').fill('New name');
      await dialog.getByRole('button', { name, exact: true }).click();
      await expect(dialog).toBeHidden();
    }
    await expect
      .poll(async () =>
        (await stored(page)).map((r) => [r.document.name, r.document.scenario.seed]),
      )
      .toEqual(
        action === 'delete'
          ? []
          : [[action === 'rename' ? 'New name' : doc.name, action === 'edit' ? 47 : 42]],
      );
    const before = await stored(page);
    await makerTab(other, 'Scenario');
    await other.getByLabel('Description', { exact: true }).fill('Local draft');
    await other.keyboard.press('Tab');
    await save(other);
    await expect(other.getByRole('alert')).toContainText('Save as copy');
    await expect(other.getByText('Unsaved changes', { exact: true })).toBeVisible();
    expect(await stored(page)).toEqual(before);
    const draft = await exported(other, info.outputPath('draft.json'));
    expect(draft.description).toBe('Local draft');
    await other.getByRole('button', { name: 'Save as copy' }).click();
    await expect(other.getByText('Unsaved changes', { exact: true })).toHaveCount(0);
    const after = await stored(page);
    expect(after.filter((r) => r.id === original.id)).toEqual(before);
    expect(after.filter((r) => r.id !== original.id).map((r) => r.document)).toEqual([draft]);
  });
}

test('time limit history remembers numeric values and branches only for valid changes', async ({
  page,
}) => {
  await openSkirmish(page);
  const limit = page.getByTestId('time-limit-minutes');
  const unlimited = page.getByTestId('no-time-limit');
  const undo = page.getByTestId('undo-setup');
  const redo = page.getByTestId('redo-setup');
  async function set(value: string) {
    await limit.fill(value);
    await limit.press('Tab');
  }
  await set('2');
  await undo.click();
  await expect(limit).toHaveValue('10');
  await set('61');
  await expect(limit).toHaveValue('10');
  await set('10.001');
  await expect(redo).toBeEnabled();
  await redo.click();
  await unlimited.check();
  await unlimited.uncheck();
  await set('4');
  await undo.click();
  await undo.click();
  await expect(unlimited).toBeChecked();
  await unlimited.uncheck();
  await expect(limit).toHaveValue('2');
  await expect(redo).toBeDisabled();
  await unlimited.check();
  await undo.click();
  await set('4');
  await expect(redo).toBeDisabled();
});

test('a saved scenario with no time limit in its file loads and shows as unlimited', async ({
  page,
}) => {
  const document = fixture('No time limit');
  delete (document.scenario as { timeLimit?: number }).timeLimit;
  await openMaker(page);
  await makerTab(page, 'Library');
  await importFile(page, document);
  await makerTab(page, 'Scenario');
  await expect(page.getByLabel('No time limit')).toBeChecked();

  await openSkirmish(page);
  const id = (await stored(page))[0].id;
  await page.getByTestId('map-preset').selectOption(`saved:${id}`);
  await expect(page.getByTestId('battle-clock')).toContainText('NO LIMIT');

  await page.getByRole('button', { name: /Main menu/ }).click();
  await page.getByTestId('open-officer-mode').click();
  await page.getByTestId('officer-scenario-select').selectOption(`saved:${id}`);
  await expect(page.locator('.map-top')).toContainText('NO LIMIT');
});

test('missing squad viewer falls back in the picker, start request and first frame', async ({
  page,
}) => {
  await openSkirmish(page);
  const viewer = page.getByTestId('viewer-select');
  await page.getByTestId('deploy-squad-fr-escouade-1914').click();
  await clickMap(page, 12.5, 40);
  await viewer.selectOption('group:1');
  await page.getByTestId('clear-forces').click();
  await page.getByTestId('confirm-clear').click();
  await expect(viewer).toHaveValue('all');
  await page.getByTestId('undo-setup').click();
  await viewer.selectOption('group:1');
  await page.getByTestId('add-soldier-1').click();
  await page.getByTestId('deploy-squad-de-gruppe-1914').click();
  await clickMap(page, 110.5, 40);
  await expect.poll(async () => (await analyzed(page))?.units.length).toBe(24);
  await expect(viewer).toHaveValue('group:1');
  await page.getByTestId('roster-squad-1').click();
  await page.getByTestId('disband-squad').click();
  await expect(viewer).toHaveValue('all');
  await page.getByTestId('undo-setup').click();
  await viewer.selectOption('group:1');
  await page.getByTestId('redo-setup').click();
  await expect(viewer).toHaveValue('all');
  await page.getByTestId('start-battle').click();
  await expect
    .poll(() =>
      page.evaluate(() => {
        const w = window.observedWorkers.at(-1)!;
        return [
          w.sent.find((m) => m.type === 'start')?.viewer,
          w.received.find((m) => m.type === 'compactSnapshot')?.unitCount,
        ];
      }),
    )
    .toEqual([{ kind: 'allSeeing' }, 24]);
});

for (const officer of [false, true]) {
  test(`hidden objective results stay last known on reopening in ${officer ? 'Officer Mode' : 'Skirmish'}`, async ({
    page,
  }) => {
    await openMaker(page);
    const doc = fixture('Hidden post');
    const sc = doc.scenario;
    sc.timeLimit = 47;
    sc.map = {
      width: 120,
      height: 24,
      surfaces: Array(2880).fill('open'),
      elevations: Array(3025).fill(0),
      obstacles: [{ x: 40, y: 0, width: 1, height: 24, heightMetres: 4 }],
      patrol: [
        { x: 2.5, y: 2.5 },
        { x: 114.5, y: 18.5 },
      ],
    };
    for (const u of sc.units) {
      u.position = { x: u.faction ? 70.5 : 10.5, y: 10.5 };
      u.doctrine = { mission: 'hold', engagementDistance: 5, chargeDistance: 0 };
    }
    if (officer) sc.units[0].definitionId = 'fr-officer-1914';
    const post = {
      id: 1,
      name: 'Post',
      shape: { kind: 'circle', center: sc.units[1].position, radius: 3 },
      holdSeconds: 45,
    };
    const objectiveZones = officer
      ? [
          { ...post, initialOwner: 0 },
          { ...post, id: 2, name: 'Hill', shape: { ...post.shape, center: { x: 86.5, y: 10.5 } } },
        ]
      : [post];
    await importFile(page, { ...doc, scenario: { ...sc, objectiveZones } });
    await page.getByRole('button', { name: 'Main menu', exact: true }).click();
    if (officer) await page.getByTestId('open-officer-mode').click();
    else await page.getByRole('button', { name: /01 Skirmish/ }).click();
    await page
      .getByTestId(officer ? 'officer-scenario-select' : 'map-preset')
      .selectOption({ label: doc.name });
    if (officer) await page.getByTestId('officer-allow-all-seeing').check();
    else await page.getByTestId('viewer-select').selectOption('faction:0');
    await page.getByTestId('start-battle').click();
    await page.getByTestId('speed-4').click();
    const modal = page.getByTestId('aar-modal');
    await expect(modal).toContainText('South wins', { timeout: 20000 });
    const list = page.getByTestId('aar-objectives');
    for (let i = 0; i < 2; i++) {
      await expect(modal).toContainText('Last known objective control');
      await expect(list).toContainText(officer ? 'Post: North' : 'Post: No confirmed holder');
      await page.getByTestId('aar-inspect').click();
      if (i === 0) await page.getByTestId('aar-reopen').click();
    }
    await page
      .getByTestId(officer ? 'officer-viewer-select' : 'viewer-select')
      .selectOption(officer ? 'allSeeing' : 'all');
    await page.getByTestId('aar-reopen').click();
    await expect(modal).toContainText('Objectives held');
    await expect(list).toContainText('Post: South');
    if (officer) await expect(list).toContainText('Hill: Unheld');
  });
}
