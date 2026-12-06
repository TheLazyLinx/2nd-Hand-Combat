import { test, expect, type Page } from '@playwright/test';
import { readFile } from 'node:fs/promises';
import { observeWorkers } from './helpers';

function fixture(name = 'Library round trip') {
  return {
    format: '2nd-hand-combat-scenario',
    schemaVersion: 1,
    name,
    description: 'Portable custom setup',
    scenario: {
      seed: 42,
      timeLimit: 90,
      factions: [0, 1],
      map: {
        width: 8,
        height: 8,
        surfaces: Array(64).fill('open'),
        elevations: Array(81).fill(0),
        obstacles: [{ x: 3, y: 3, width: 2, height: 1, heightMetres: 0.9 }],
        patrol: [
          { x: 2.5, y: 2.5 },
          { x: 5.5, y: 5.5 },
        ],
      },
      units: [0, 1].map((faction) => ({
        id: faction + 1,
        faction,
        definitionId: 'infantry',
        position: { x: faction ? 6.5 : 1.5, y: faction ? 6.5 : 1.5 },
        doctrine: {
          engagementDistance: 6,
          fallbackHp: 35,
          positionPreference: 'cover',
          routePreference: 'protected',
        },
      })),
    },
  };
}
async function upgradedV2(page: Page, document: ReturnType<typeof fixture>) {
  return page.evaluate((document) => {
    const ready = window.observedWorkers
      .at(-1)!
      .received.find((message) => message.type === 'ready');
    if (!ready || ready.type !== 'ready') throw new Error('Catalog unavailable');
    const defaults = ready.catalog.defaultDoctrine;
    return {
      ...document,
      schemaVersion: 2 as const,
      scenario: {
        ...document.scenario,
        units: document.scenario.units.map((unit) => ({
          ...unit,
          doctrine: {
            ...unit.doctrine,
            grenades: structuredClone(defaults.grenades),
            medical: structuredClone(defaults.medical),
            outOfAmmoBehavior: defaults.outOfAmmoBehavior,
          },
        })),
      },
    };
  }, document);
}
async function upgradedV3(page: Page, document: ReturnType<typeof fixture>) {
  return page.evaluate((document) => {
    const ready = window.observedWorkers
      .at(-1)!
      .received.find((message) => message.type === 'ready');
    if (!ready || ready.type !== 'ready') throw new Error('Catalog unavailable');
    const defaults = ready.catalog.defaultDoctrine;
    const defaultFactions = ready.catalog.defaultFactions;
    return {
      ...document,
      schemaVersion: 3 as const,
      scenario: {
        ...document.scenario,
        factions: document.scenario.factions.map((id, index) => ({
          id,
          name: defaultFactions[index].name,
          color: defaultFactions[index].color,
          patrolDirection: defaultFactions[index].patrolDirection,
        })),
        loadouts: [],
        units: document.scenario.units.map((unit) => ({
          ...unit,
          doctrine: {
            ...unit.doctrine,
            grenades: structuredClone(defaults.grenades),
            medical: structuredClone(defaults.medical),
            outOfAmmoBehavior: defaults.outOfAmmoBehavior,
            fireWhileMoving: defaults.fireWhileMoving,
          },
        })),
      },
    };
  }, document);
}
async function upgraded(page: Page, document: ReturnType<typeof fixture>) {
  return page.evaluate((document) => {
    const ready = window.observedWorkers
      .at(-1)!
      .received.find((message) => message.type === 'ready');
    if (!ready || ready.type !== 'ready') throw new Error('Catalog unavailable');
    const defaults = ready.catalog.defaultDoctrine;
    const defaultFactions = ready.catalog.defaultFactions;
    return {
      ...document,
      schemaVersion: 7 as const,
      scenario: {
        ...document.scenario,
        factions: document.scenario.factions.map((id, index) => ({
          ...structuredClone(defaultFactions[index]),
          id,
          doctrine: {},
        })),
        groups: [],
        loadouts: [],
        objectiveZones: [],
        units: document.scenario.units.map((unit) => ({
          ...unit,
          doctrine: {
            ...unit.doctrine,
            grenades: structuredClone(defaults.grenades),
            medical: structuredClone(defaults.medical),
            outOfAmmoBehavior: defaults.outOfAmmoBehavior,
            fireWhileMoving: defaults.fireWhileMoving,
          },
        })),
      },
    };
  }, document);
}
async function openMaker(page: Page) {
  await page.goto('/');
  await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
  await expect(page.getByLabel('Name', { exact: true })).toBeVisible();
  await expect(page.getByText(/Draft can be saved|Ready to test/)).toBeVisible();
}
async function importFile(page: Page, value: unknown) {
  // A finished import saves the document as a new library record. Wait for that rather than
  // the name field, which already matches when a same-named document is re-imported while the
  // unsaved-changes guard has not opened yet.
  const records = page.locator('.library-item');
  const before = await records.count();
  await page.locator('input[type=file]').setInputFiles({
    name: 'scenario.json',
    mimeType: 'application/json',
    buffer: Buffer.from(JSON.stringify(value)),
  });
  await expect(async () => {
    const guard = page.getByRole('dialog', { name: 'Unsaved changes' });
    if (await guard.isVisible())
      await guard.getByRole('button', { name: 'Discard', exact: true }).click();
    await expect(records).toHaveCount(before + 1, { timeout: 500 });
  }).toPass({ timeout: 10_000 });
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue(
    (value as { name: string }).name,
  );
  await expect(page.getByText(/Ready to test|Draft can be saved/)).toBeVisible();
}
async function exported(page: Page, path: string) {
  const downloaded = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Export', exact: true }).click();
  await (await downloaded).saveAs(path);
  return JSON.parse(await readFile(path, 'utf8'));
}

test.beforeEach(async ({ page }) => observeWorkers(page));

test(
  'portable scenarios preserve their authored fields and survive a browser reload',
  { tag: '@smoke' },
  async ({ page }, info) => {
    await openMaker(page);
    const document = fixture();
    await importFile(page, document);
    await page.getByRole('button', { name: 'Save', exact: true }).first().click();
    await expect(page.getByText('Unsaved changes', { exact: true })).toHaveCount(0);
    const downloadEvent = page.waitForEvent('download');
    await page.getByRole('button', { name: 'Export', exact: true }).click();
    const download = await downloadEvent;
    const path = info.outputPath('scenario.json');
    await download.saveAs(path);
    expect(JSON.parse(await readFile(path, 'utf8'))).toEqual(await upgraded(page, document));
    await page.reload();
    await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
    const entry = page.locator('.library-item').filter({ hasText: document.name });
    await entry.getByRole('button', { name: 'Open', exact: true }).click();
    const guard = page.getByRole('dialog', { name: 'Unsaved changes' });
    if (await guard.isVisible())
      await guard.getByRole('button', { name: 'Discard', exact: true }).click();
    await expect(page.getByLabel('Seed', { exact: true })).toHaveValue('42');
    await expect(page.getByLabel('Time limit', { exact: true })).toHaveValue('90');
    await expect(page.getByText('Ready to test', { exact: true })).toBeVisible();
  },
);

test('unsupported and malformed imports leave the current draft intact', async ({ page }) => {
  await openMaker(page);
  const originalName = await page.getByLabel('Name', { exact: true }).inputValue();
  await page.locator('input[type=file]').setInputFiles({
    name: 'future.json',
    mimeType: 'application/json',
    buffer: Buffer.from(JSON.stringify({ ...fixture(), schemaVersion: 9 })),
  });
  await expect(page.getByRole('alert')).toContainText(/version.*not supported/i);
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue(originalName);
  await page.locator('input[type=file]').setInputFiles({
    name: 'broken.json',
    mimeType: 'application/json',
    buffer: Buffer.from('{ broken'),
  });
  await expect(page.getByRole('alert')).toContainText(/not valid.*JSON/i);
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue(originalName);
  const malformed = fixture();
  malformed.scenario.map.elevations = [];
  await page.locator('input[type=file]').setInputFiles({
    name: 'bad-terrain.json',
    mimeType: 'application/json',
    buffer: Buffer.from(JSON.stringify(malformed)),
  });
  await expect(page.getByRole('alert')).toContainText(/Terrain arrays/);
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue(originalName);
});

test('storage transaction failure keeps the unsaved draft exportable', async ({ page }, info) => {
  await openMaker(page);
  await importFile(page, fixture('Export after storage failure'));
  await page.getByLabel('Description', { exact: true }).fill('Edits awaiting storage');
  await page.getByLabel('Name', { exact: true }).focus();
  await page.evaluate(() => {
    const original = IDBDatabase.prototype.transaction;
    IDBDatabase.prototype.transaction = function (...args: Parameters<IDBDatabase['transaction']>) {
      if (args[1] === 'readwrite')
        throw new DOMException('Simulated quota exceeded', 'QuotaExceededError');
      return original.apply(this, args);
    };
  });
  await page.getByRole('button', { name: 'Save', exact: true }).first().click();
  await expect(page.getByRole('alert')).toContainText(/quota/i);
  await expect(page.getByText('Unsaved changes', { exact: true })).toBeVisible();
  const downloaded = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Export', exact: true }).click();
  const path = info.outputPath('recovered.json');
  await (await downloaded).saveAs(path);
  expect(JSON.parse(await readFile(path, 'utf8')).name).toBe('Export after storage failure');
});

test('shrinking clips authored objects and undo restores every scenario field', async ({
  page,
}, info) => {
  await openMaker(page);
  const original = await upgraded(page, fixture('Resize authored terrain'));
  original.scenario.map.surfaces[9] = 'road';
  original.scenario.map.elevations[10] = -0.2;
  await importFile(page, original);
  await page.getByLabel('Width', { exact: true }).fill('4');
  await page.getByLabel('Height', { exact: true }).fill('4');
  await page.getByRole('button', { name: 'Preview resize' }).click();
  await expect(page.getByText(/1 soldiers and 1 patrol points removed; 1 obstacles/)).toBeVisible();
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
  const draft = await upgraded(page, fixture('Blocked soldier draft'));
  draft.scenario.units[0].position = { x: 3.5, y: 3.5 };
  await importFile(page, draft);
  await expect(page.getByRole('button', { name: 'Test battle' })).toBeDisabled();
  expect(await exported(page, info.outputPath('draft.json'))).toEqual(draft);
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
  await page.getByRole('button', { name: 'raise', exact: true }).click();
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

test('a saved full scenario loads through Skirmish and reset restores its detached starting copy', async ({
  page,
}) => {
  await openMaker(page);
  const document = fixture('Skirmish library setup');
  await importFile(page, document);
  await page.getByRole('button', { name: 'Main menu', exact: true }).click();
  await page.getByRole('button', { name: /01 Skirmish/ }).click();
  await page.getByTestId('map-preset').selectOption({ label: document.name });
  await expect(page.getByTestId('start-battle')).toBeEnabled();
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('RUNNING');
  await page.getByTestId('pause-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('PAUSED');
  await page.getByTestId('reset-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('SETUP');
  await page.getByTestId('start-battle').click();
  const starts = await page.evaluate(() =>
    window.observedWorkers.at(-1)!.sent.filter((message) => message.type === 'start'),
  );
  expect(starts).toHaveLength(2);
  const normalized = await upgraded(page, document);
  for (const start of starts)
    if (start.type === 'start') expect(start.scenario).toEqual(normalized.scenario);
});

test('library duplication, rename and confirmed deletion affect only the chosen record', async ({
  page,
}) => {
  await openMaker(page);
  await importFile(page, fixture('Original library record'));
  const entries = page.locator('.library-item');
  await entries
    .filter({ hasText: 'Original library record' })
    .getByRole('button', { name: 'Duplicate', exact: true })
    .click();
  await expect(entries).toHaveCount(2);
  const duplicate = entries.filter({ hasText: 'Original library record copy' });
  await duplicate.getByRole('button', { name: 'Rename', exact: true }).click();
  const rename = page.getByRole('dialog', { name: 'Rename scenario', exact: true });
  await rename.getByRole('textbox', { name: 'Name', exact: true }).fill('Renamed copy');
  await rename.getByRole('button', { name: 'Rename', exact: true }).click();
  const renamed = entries.filter({ hasText: 'Renamed copy' });
  await renamed.getByRole('button', { name: 'Delete', exact: true }).click();
  const confirm = page.getByRole('dialog', { name: 'Delete scenario', exact: true });
  await confirm.getByRole('button', { name: 'Cancel', exact: true }).click();
  await expect(entries).toHaveCount(2);
  await renamed.getByRole('button', { name: 'Delete', exact: true }).click();
  await confirm.getByRole('button', { name: 'Delete', exact: true }).click();
  await expect(entries).toHaveCount(1);
  await expect(entries).toContainText('Original library record');
});

test('imported faction and unit IDs remain usable when authoring and deploying', async ({
  page,
}) => {
  await openMaker(page);
  const document = fixture('Stable imported IDs');
  document.scenario.factions = [10, 20];
  document.scenario.units[0].faction = 10;
  document.scenario.units[0].id = 0xffffffff;
  document.scenario.units[1].faction = 20;
  await importFile(page, document);
  await page.getByRole('button', { name: 'soldier', exact: true }).click();
  await page.getByLabel('Edit column').fill('1');
  await page.getByLabel('Edit row').fill('5');
  await page.getByRole('button', { name: 'Apply at coordinates' }).click();
  await expect(page.getByRole('button', { name: '#1 North', exact: true })).toBeVisible();
  await page.getByLabel('Selected faction', { exact: true }).selectOption('20');
  await expect(page.getByRole('button', { name: '#1 South', exact: true })).toBeVisible();
  await page.getByLabel('Selected faction', { exact: true }).selectOption('10');
  await page.getByRole('button', { name: 'Test battle' }).click();
  await expect(page.getByTestId('faction-10')).toContainText('Infantry #1');
  await expect(page.getByTestId('faction-20')).toContainText('Infantry #2');
  await expect(page.getByTestId('start-battle')).toBeEnabled();
});

test('a delayed save cannot attach its library identity to a newly opened document', async ({
  page,
}) => {
  await openMaker(page);
  await page.getByLabel('Name', { exact: true }).fill('Delayed original');
  await page.getByLabel('Description', { exact: true }).focus();
  await expect(page.getByRole('button', { name: 'Export', exact: true })).toBeEnabled();
  await page.evaluate(() => {
    const original = IDBDatabase.prototype.transaction;
    IDBDatabase.prototype.transaction = function (...args: Parameters<IDBDatabase['transaction']>) {
      const tx = original.apply(this, args);
      if (args[1] === 'readwrite')
        Object.defineProperty(tx, 'oncomplete', {
          set(listener: (event: Event) => void) {
            tx.addEventListener('complete', (event) =>
              setTimeout(() => listener.call(tx, event), 1500),
            );
          },
        });
      return tx;
    };
  });
  await page.getByRole('button', { name: 'Save', exact: true }).first().click();
  await page.getByRole('button', { name: 'New blank', exact: true }).click();
  await page
    .getByRole('dialog', { name: 'Unsaved changes', exact: true })
    .getByRole('button', { name: 'Discard', exact: true })
    .click();
  await page.getByLabel('Name', { exact: true }).fill('Independent new draft');
  await page.getByLabel('Description', { exact: true }).focus();
  await expect(page.locator('.library-item')).toHaveCount(1);
  await page.getByRole('button', { name: 'Save', exact: true }).first().click();
  await expect(page.locator('.library-item')).toHaveCount(2);
  await expect(page.locator('.library-item').filter({ hasText: 'Delayed original' })).toBeVisible();
  await expect(
    page.locator('.library-item').filter({ hasText: 'Independent new draft' }),
  ).toBeVisible();
});

test('numeric obstacle properties author a rectangular solid footprint', async ({ page }, info) => {
  await openMaker(page);
  await page.getByRole('button', { name: 'obstacle', exact: true }).click();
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
  await page.getByRole('button', { name: 'patrol', exact: true }).click();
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

test('inventory doctrines round trip through v5 export and the scenario library', async ({
  page,
}, info) => {
  await openMaker(page);
  await importFile(page, fixture('Inventory doctrine document'));
  await page.getByRole('button', { name: '#1 North', exact: true }).click();
  await expect(page.getByTestId('inventory-load')).toContainText('9.34 / 20.00 kg');
  await page.getByTestId('selected-unit').getByText('Grenades', { exact: true }).click();
  await page.getByTestId('grenade-distance').fill('5.5');
  await page.getByTestId('grenade-enemies').fill('3');
  await page.getByTestId('grenade-safety').fill('0.75');
  await page.getByTestId('grenade-policy').selectOption('never');
  await expect(page.getByTestId('grenade-distance')).toHaveCount(0);
  await page.getByTestId('grenade-policy').selectOption('clusters');
  await expect(page.getByTestId('grenade-enemies')).toHaveValue('3');
  await page.getByTestId('selected-unit').getByText('Medical supplies', { exact: true }).click();
  await page.getByTestId('medical-hp').fill('65');
  await page.getByTestId('medical-safe').fill('7');
  await page.getByTestId('medical-cooldown').fill('12');
  await page.getByTestId('medical-policy').selectOption('lowHealth');
  await expect(page.getByTestId('medical-safe')).toHaveCount(0);
  await page.getByTestId('medical-policy').selectOption('outOfContact');
  await expect(page.getByTestId('medical-safe')).toHaveValue('7');
  await page.getByTestId('ammo-behavior').selectOption('continueDoctrine');
  await page.getByTestId('fire-while-moving').check();
  await page.getByTestId('maker-no-time-limit').check();
  // Keep the last numeric input focused: exporting must not lose the click to blur validation.
  await page.getByTestId('medical-cooldown').fill('12');
  await expect(page.getByText('Ready to test', { exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Export', exact: true })).toBeEnabled();
  const document = await exported(page, info.outputPath('inventory-doctrine-v4.json'));
  expect(document.schemaVersion).toBe(7);
  expect(document.scenario.timeLimit).toBeNull();
  expect(document.scenario.units[0].doctrine).toMatchObject({
    grenades: { policy: 'clusters', maxDistance: 5.5, minEnemies: 3, safetyMargin: 0.75 },
    medical: { policy: 'outOfContact', hpThreshold: 65, safeSeconds: 7, cooldownSeconds: 12 },
    outOfAmmoBehavior: 'continueDoctrine',
    fireWhileMoving: true,
  });
  expect(document.scenario.units[0]).not.toHaveProperty('inventory');
  await page.getByRole('button', { name: 'Save', exact: true }).first().click();
  await expect(page.getByText('Unsaved changes', { exact: true })).toHaveCount(0);
  await page.reload();
  await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
  await page
    .locator('.library-item')
    .filter({ hasText: document.name })
    .getByRole('button', { name: 'Open', exact: true })
    .click();
  await page
    .getByRole('dialog', { name: 'Unsaved changes' })
    .getByRole('button', { name: 'Discard', exact: true })
    .click();
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue(document.name);
  expect(await exported(page, info.outputPath('inventory-doctrine-reloaded.json'))).toEqual(
    document,
  );
  await importFile(page, document);
  expect(await exported(page, info.outputPath('inventory-doctrine-imported.json'))).toEqual(
    document,
  );
});

test('v4 documents open as v5 with inherited mission defaults and v5 doctrine round trips', async ({
  page,
}, info) => {
  await openMaker(page);
  const v4 = { ...(await upgraded(page, fixture('Mission doctrine document'))), schemaVersion: 4 };
  await importFile(page, v4);
  const opened = await exported(page, info.outputPath('mission-v4-opened.json'));
  expect(opened).toEqual({ ...v4, schemaVersion: 7 });
  expect(opened.scenario.units[0].doctrine).not.toHaveProperty('mission');

  await page.getByRole('button', { name: '#1 North', exact: true }).click();
  await expect(page.getByTestId('mission')).toHaveValue('patrol');
  await expect(page.getByTestId('charge-distance')).toHaveValue('0');
  await expect(page.getByTestId('bayonet')).toHaveValue('onCharge');
  await expect(page.getByTestId('source-mission')).toHaveText('Game default');
  await page.getByTestId('mission').selectOption('hold');
  await page.getByTestId('bayonet').selectOption('fixed');
  await page.getByTestId('charge-distance').fill('60');
  await expect(page.getByTestId('source-mission')).toHaveText('Soldier override');
  await expect(page.getByText('Ready to test', { exact: true })).toBeVisible();
  const document = await exported(page, info.outputPath('mission-v5.json'));
  expect(document.schemaVersion).toBe(7);
  expect(document.scenario.units[0].doctrine).toMatchObject({
    mission: 'hold',
    chargeDistance: 60,
    bayonet: 'fixed',
  });
  expect(document.scenario.units[1].doctrine).not.toHaveProperty('mission');
  await importFile(page, document);
  expect(await exported(page, info.outputPath('mission-v5-imported.json'))).toEqual(document);
});

test('malformed supplied inventory doctrines are rejected without changing the draft', async ({
  page,
}) => {
  await openMaker(page);
  const originalName = await page.getByLabel('Name', { exact: true }).inputValue();
  const valid = await upgradedV3(page, fixture('Invalid doctrine'));
  const missing = structuredClone(valid);
  Reflect.deleteProperty(missing.scenario.units[0].doctrine, 'medical');
  const unknownPolicy = structuredClone(valid);
  (unknownPolicy.scenario.units[0].doctrine.grenades as { policy: string }).policy = 'invalid';
  const v4PartialMed = await upgraded(page, fixture('Malformed v4 medical override'));
  Object.assign(v4PartialMed.scenario.units[0].doctrine, { medical: { policy: 'never' } });
  const legacyMalformed = fixture('Malformed legacy doctrine');
  Object.assign(legacyMalformed.scenario.units[0].doctrine, { grenades: { policy: 'never' } });
  for (const [document, error] of [
    [missing, /Medical doctrine/],
    [unknownPolicy, /unknown variant|policy/i],
    [v4PartialMed, /Medical|hpThreshold|threshold/i],
    [legacyMalformed, /maxDistance|Maximum throw distance/i],
  ] as const) {
    await page.locator('input[type=file]').setInputFiles({
      name: 'invalid.json',
      mimeType: 'application/json',
      buffer: Buffer.from(JSON.stringify(document)),
    });
    await expect(page.getByRole('alert')).toContainText(error);
    await expect(page.getByLabel('Name', { exact: true })).toHaveValue(originalName);
  }
});

test('out-of-range inventory doctrine imports as an editable draft with validation errors', async ({
  page,
}) => {
  await openMaker(page);
  const valid = await upgraded(page, fixture('Out of range inventory doctrine'));
  const outOfRange = structuredClone(valid);
  outOfRange.scenario.units[0].doctrine.grenades.maxDistance = 2;
  outOfRange.scenario.units[0].doctrine.grenades.safetyMargin = 1;
  await importFile(page, outOfRange);
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue(outOfRange.name);
  await expect(page.getByText('Draft can be saved; resolve issues to test.')).toBeVisible();
  await expect(
    page.getByText(
      'error: Inventory doctrine values are outside supported ranges or inconsistent.',
    ),
  ).toBeVisible();
  await expect(page.getByRole('button', { name: 'Test battle', exact: true })).toBeDisabled();
  await page.getByRole('button', { name: '#1 North', exact: true }).click();
  await page.getByTestId('selected-unit').getByText('Grenades', { exact: true }).click();
  await page.getByTestId('grenade-distance').fill('5.5');
  await expect(page.getByText('Ready to test', { exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Test battle', exact: true })).toBeEnabled();
});

test(
  'opening a legacy library record upgrades in memory without writing or becoming dirty',
  { tag: '@smoke' },
  async ({ page }, info) => {
    await openMaker(page);
    const legacy = fixture('Legacy stored inventory scenario');
    await page.evaluate(
      (document) =>
        new Promise<void>((resolve, reject) => {
          const request = indexedDB.open('2nd-hand-combat', 1);
          request.onerror = () => reject(request.error);
          request.onsuccess = () => {
            const db = request.result,
              tx = db.transaction('scenarios', 'readwrite');
            tx.objectStore('scenarios').put({
              id: 'legacy-inventory',
              updatedAt: '2026-01-01T00:00:00.000Z',
              document,
            });
            tx.oncomplete = () => {
              db.close();
              resolve();
            };
            tx.onerror = () => {
              db.close();
              reject(tx.error);
            };
          };
        }),
      legacy,
    );
    await page.reload();
    await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
    await page
      .locator('.library-item')
      .filter({ hasText: legacy.name })
      .getByRole('button', { name: 'Open', exact: true })
      .click();
    await page
      .getByRole('dialog', { name: 'Unsaved changes' })
      .getByRole('button', { name: 'Discard', exact: true })
      .click();
    await expect(page.getByLabel('Name', { exact: true })).toHaveValue(legacy.name);
    await expect(page.getByText('Unsaved changes', { exact: true })).toHaveCount(0);
    expect(await exported(page, info.outputPath('legacy-upgraded-v3.json'))).toEqual(
      await upgraded(page, legacy),
    );
    const stored = await page.evaluate(
      () =>
        new Promise<{ document: unknown; updatedAt: string }>((resolve, reject) => {
          const request = indexedDB.open('2nd-hand-combat', 1);
          request.onerror = () => reject(request.error);
          request.onsuccess = () => {
            const db = request.result,
              tx = db.transaction('scenarios', 'readonly');
            const entry = tx.objectStore('scenarios').get('legacy-inventory');
            tx.oncomplete = () => {
              db.close();
              resolve(entry.result);
            };
            tx.onerror = () => {
              db.close();
              reject(tx.error);
            };
          };
        }),
    );
    expect(stored.document).toEqual(legacy);
    expect(stored.updatedAt).toBe('2026-01-01T00:00:00.000Z');
    await page.getByRole('button', { name: 'Save', exact: true }).first().click();
    await expect
      .poll(() =>
        page.evaluate(
          () =>
            new Promise<number>((resolve, reject) => {
              const request = indexedDB.open('2nd-hand-combat', 1);
              request.onerror = () => reject(request.error);
              request.onsuccess = () => {
                const db = request.result,
                  tx = db.transaction('scenarios', 'readonly');
                const entry = tx.objectStore('scenarios').get('legacy-inventory');
                tx.oncomplete = () => {
                  db.close();
                  resolve(entry.result.document.schemaVersion);
                };
                tx.onerror = () => {
                  db.close();
                  reject(tx.error);
                };
              };
            }),
        ),
      )
      .toBe(7);
  },
);

test('opening and importing v2 scenarios upgrades in memory to v5 without mutating stored records', async ({
  page,
}, info) => {
  await openMaker(page);
  const v1 = fixture('Legacy v2 scenario');
  const v2 = await upgradedV2(page, v1);
  v2.scenario.units[0].doctrine.grenades = {
    policy: 'anySafeTarget',
    maxDistance: 5,
    minEnemies: 2,
    safetyMargin: 0.5,
  };
  await page.evaluate(
    (document) =>
      new Promise<void>((resolve, reject) => {
        const request = indexedDB.open('2nd-hand-combat', 1);
        request.onerror = () => reject(request.error);
        request.onsuccess = () => {
          const db = request.result,
            tx = db.transaction('scenarios', 'readwrite');
          tx.objectStore('scenarios').put({
            id: 'legacy-v2-record',
            updatedAt: '2026-02-01T00:00:00.000Z',
            document,
          });
          tx.oncomplete = () => {
            db.close();
            resolve();
          };
          tx.onerror = () => {
            db.close();
            reject(tx.error);
          };
        };
      }),
    v2,
  );
  await page.reload();
  await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
  await page
    .locator('.library-item')
    .filter({ hasText: v2.name })
    .getByRole('button', { name: 'Open', exact: true })
    .click();
  await page
    .getByRole('dialog', { name: 'Unsaved changes' })
    .getByRole('button', { name: 'Discard', exact: true })
    .click();
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue(v2.name);
  await expect(page.getByText('Unsaved changes', { exact: true })).toHaveCount(0);
  const exportedDoc = await exported(page, info.outputPath('legacy-v2-upgraded-v4.json'));
  expect(exportedDoc.schemaVersion).toBe(7);
  expect(exportedDoc.scenario.factions).toHaveLength(2);
  expect(exportedDoc.scenario.factions[0]).toMatchObject({ id: 0, name: 'North', doctrine: {} });
  expect(exportedDoc.scenario.groups).toEqual([]);
  expect(exportedDoc.scenario.loadouts).toEqual([]);
  expect(exportedDoc.scenario.units[0].doctrine.grenades).toEqual(
    v2.scenario.units[0].doctrine.grenades,
  );
  expect(exportedDoc.scenario.units[0].doctrine.fireWhileMoving).toBe(false);
  // Stored IndexedDB record remains untouched v2 until an explicit save.
  const stored = await page.evaluate(
    () =>
      new Promise<{ document: unknown; updatedAt: string }>((resolve, reject) => {
        const request = indexedDB.open('2nd-hand-combat', 1);
        request.onerror = () => reject(request.error);
        request.onsuccess = () => {
          const db = request.result,
            tx = db.transaction('scenarios', 'readonly');
          const entry = tx.objectStore('scenarios').get('legacy-v2-record');
          tx.oncomplete = () => {
            db.close();
            resolve(entry.result);
          };
          tx.onerror = () => {
            db.close();
            reject(tx.error);
          };
        };
      }),
  );
  expect(stored.document).toEqual(v2);
  expect(stored.updatedAt).toBe('2026-02-01T00:00:00.000Z');
  // JSON import of v2 document also upgrades cleanly to v5.
  const importedV2 = structuredClone(v2);
  importedV2.name = 'Imported v2 JSON';
  await importFile(page, importedV2);
  const importedExport = await exported(page, info.outputPath('imported-v2-upgraded-v4.json'));
  expect(importedExport.schemaVersion).toBe(7);
  expect(importedExport.scenario.groups).toEqual([]);
  expect(importedExport.scenario.units[0].doctrine.grenades).toEqual(
    v2.scenario.units[0].doctrine.grenades,
  );
  expect(importedExport.scenario.units[0].doctrine.fireWhileMoving).toBe(false);
});

test('opening and importing v3 scenarios upgrades in memory to v5 without mutating stored records', async ({
  page,
}, info) => {
  await openMaker(page);
  const v3 = await upgradedV3(page, fixture('Legacy v3 scenario'));
  v3.scenario.factions[0].name = 'Vanguard';
  v3.scenario.units[0].doctrine.fireWhileMoving = true;
  v3.scenario.units[0].doctrine.engagementDistance = 10;
  await page.evaluate(
    (document) =>
      new Promise<void>((resolve, reject) => {
        const request = indexedDB.open('2nd-hand-combat', 1);
        request.onerror = () => reject(request.error);
        request.onsuccess = () => {
          const db = request.result,
            tx = db.transaction('scenarios', 'readwrite');
          tx.objectStore('scenarios').put({
            id: 'legacy-v3-record',
            updatedAt: '2026-03-01T00:00:00.000Z',
            document,
          });
          tx.oncomplete = () => {
            db.close();
            resolve();
          };
          tx.onerror = () => {
            db.close();
            reject(tx.error);
          };
        };
      }),
    v3,
  );
  await page.reload();
  await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
  await page
    .locator('.library-item')
    .filter({ hasText: v3.name })
    .getByRole('button', { name: 'Open', exact: true })
    .click();
  await page
    .getByRole('dialog', { name: 'Unsaved changes' })
    .getByRole('button', { name: 'Discard', exact: true })
    .click();
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue(v3.name);
  await expect(page.getByText('Unsaved changes', { exact: true })).toHaveCount(0);
  const exportedDoc = await exported(page, info.outputPath('legacy-v3-upgraded-v4.json'));
  expect(exportedDoc.schemaVersion).toBe(7);
  expect(exportedDoc.scenario.groups).toEqual([]);
  expect(exportedDoc.scenario.factions[0]).toMatchObject({
    id: 0,
    name: 'Vanguard',
    doctrine: {},
  });
  expect(exportedDoc.scenario.units[0].doctrine).toEqual(v3.scenario.units[0].doctrine);
  // Stored IndexedDB record remains untouched v3 until an explicit save.
  const stored = await page.evaluate(
    () =>
      new Promise<{ document: unknown; updatedAt: string }>((resolve, reject) => {
        const request = indexedDB.open('2nd-hand-combat', 1);
        request.onerror = () => reject(request.error);
        request.onsuccess = () => {
          const db = request.result,
            tx = db.transaction('scenarios', 'readonly');
          const entry = tx.objectStore('scenarios').get('legacy-v3-record');
          tx.oncomplete = () => {
            db.close();
            resolve(entry.result);
          };
          tx.onerror = () => {
            db.close();
            reject(tx.error);
          };
        };
      }),
  );
  expect(stored.document).toEqual(v3);
  expect(stored.updatedAt).toBe('2026-03-01T00:00:00.000Z');
  // JSON import of v3 document also upgrades cleanly to v5.
  const importedV3 = structuredClone(v3);
  importedV3.name = 'Imported v3 JSON';
  await importFile(page, importedV3);
  const importedExport = await exported(page, info.outputPath('imported-v3-upgraded-v4.json'));
  expect(importedExport.schemaVersion).toBe(7);
  expect(importedExport.scenario.groups).toEqual([]);
  expect(importedExport.scenario.units[0].doctrine).toEqual(v3.scenario.units[0].doctrine);
});

test('legacy upgrades preserve supplied valid inventory doctrine and fill only absent settings', async ({
  page,
}, info) => {
  await openMaker(page);
  const legacy = fixture('Partly extended legacy doctrine');
  const grenades = { policy: 'anySafeTarget', maxDistance: 4.5, minEnemies: 4, safetyMargin: 0.5 };
  Object.assign(legacy.scenario.units[0].doctrine, { grenades });
  await importFile(page, legacy);
  const document = await exported(page, info.outputPath('partly-extended-legacy.json'));
  const defaults = await upgraded(page, fixture());
  expect(document.schemaVersion).toBe(7);
  expect(document.scenario.units[0].doctrine.grenades).toEqual(grenades);
  expect(document.scenario.units[0].doctrine.medical).toEqual(
    defaults.scenario.units[0].doctrine.medical,
  );
  expect(document.scenario.units[0].doctrine.outOfAmmoBehavior).toBe(
    defaults.scenario.units[0].doctrine.outOfAmmoBehavior,
  );
  expect(document.scenario.units[0].doctrine.fireWhileMoving).toBe(false);
  expect(document.scenario.units[0].doctrine.engagementDistance).toBe(6);
});

test('maxShootersPerTarget provenance, reset to inherit, and v5 round trip work', async ({
  page,
}, info) => {
  await openMaker(page);
  await importFile(page, fixture('Fire distribution document'));
  await page.getByRole('button', { name: '#1 North', exact: true }).click();
  await expect(page.getByTestId('max-shooters')).toHaveValue('0');
  await expect(page.getByTestId('source-maxShootersPerTarget')).toHaveText('Game default');
  await page.getByTestId('max-shooters').fill('3');
  await expect(page.getByTestId('source-maxShootersPerTarget')).toHaveText('Soldier override');
  await expect(page.getByText('Ready to test', { exact: true })).toBeVisible();

  const savedDoc = await exported(page, info.outputPath('max-shooters-v5.json'));
  expect(savedDoc.schemaVersion).toBe(7);
  expect(savedDoc.scenario.units[0].doctrine.maxShootersPerTarget).toBe(3);

  await page.getByTestId('reset-maxShootersPerTarget').click();
  await expect(page.getByTestId('max-shooters')).toHaveValue('0');
  await expect(page.getByTestId('source-maxShootersPerTarget')).toHaveText('Game default');
  const resetDoc = await exported(page, info.outputPath('max-shooters-reset-v5.json'));
  expect(resetDoc.scenario.units[0].doctrine).not.toHaveProperty('maxShootersPerTarget');
});

test('opening a stored v4 library record upgrades in memory to v5 without mutating IndexedDB', async ({
  page,
}, info) => {
  await openMaker(page);
  const v5 = await upgraded(page, fixture('Legacy v4 scenario'));
  const v4 = {
    ...v5,
    schemaVersion: 4,
    scenario: {
      ...v5.scenario,
      factions: v5.scenario.factions.map((f: Record<string, unknown>, i: number) =>
        i === 0 ? { ...f, doctrine: { engagementDistance: 7 } } : f,
      ),
      groups: [
        {
          id: 1,
          name: 'Alpha Squad',
          faction: 0,
          leader: 1,
          doctrine: { fallbackHp: 25 },
        },
      ],
      units: v5.scenario.units.map((u: Record<string, unknown>, i: number) =>
        i === 0 ? { ...u, group: 1, doctrine: { fireWhileMoving: true } } : u,
      ),
    },
  };
  await page.evaluate(
    (document) =>
      new Promise<void>((resolve, reject) => {
        const request = indexedDB.open('2nd-hand-combat', 1);
        request.onerror = () => reject(request.error);
        request.onsuccess = () => {
          const db = request.result,
            tx = db.transaction('scenarios', 'readwrite');
          tx.objectStore('scenarios').put({
            id: 'legacy-v4-record',
            updatedAt: '2026-04-01T00:00:00.000Z',
            document,
          });
          tx.oncomplete = () => {
            db.close();
            resolve();
          };
          tx.onerror = () => {
            db.close();
            reject(tx.error);
          };
        };
      }),
    v4,
  );
  await page.reload();
  await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
  await page
    .locator('.library-item')
    .filter({ hasText: v4.name })
    .getByRole('button', { name: 'Open', exact: true })
    .click();
  await page
    .getByRole('dialog', { name: 'Unsaved changes' })
    .getByRole('button', { name: 'Discard', exact: true })
    .click();
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue(v4.name);
  await expect(page.getByText('Unsaved changes', { exact: true })).toHaveCount(0);

  const exportedDoc = await exported(page, info.outputPath('legacy-v4-upgraded-v5.json'));
  expect(exportedDoc).toEqual({ ...v4, schemaVersion: 7 });

  const stored = await page.evaluate(
    () =>
      new Promise<{ document: unknown; updatedAt: string }>((resolve, reject) => {
        const request = indexedDB.open('2nd-hand-combat', 1);
        request.onerror = () => reject(request.error);
        request.onsuccess = () => {
          const db = request.result,
            tx = db.transaction('scenarios', 'readonly');
          const entry = tx.objectStore('scenarios').get('legacy-v4-record');
          tx.oncomplete = () => {
            db.close();
            resolve(entry.result);
          };
          tx.onerror = () => {
            db.close();
            reject(tx.error);
          };
        };
      }),
  );
  expect(stored.document).toEqual(v4);
  expect(stored.updatedAt).toBe('2026-04-01T00:00:00.000Z');
});

test('renaming from a stale tab preserves newer saved edits and reports deleted records', async ({
  context,
  page,
}) => {
  await openMaker(page);
  await importFile(page, fixture('Shared tab scenario'));
  const tab1Item = page.locator('.library-item').filter({ hasText: 'Shared tab scenario' });
  await expect(tab1Item).toHaveCount(1);

  // Open a second tab so it caches the initial scenario record in memory.
  const tab2 = await context.newPage();
  await openMaker(tab2);
  const tab2Item = tab2.locator('.library-item').filter({ hasText: 'Shared tab scenario' });
  await expect(tab2Item).toHaveCount(1);

  // Tab 1 commits a newer description to IndexedDB.
  const desc = page.getByLabel('Description', { exact: true });
  await desc.fill('Newer edit committed by tab 1');
  await desc.blur();
  await expect(page.getByText('Unsaved changes', { exact: true })).toBeVisible();
  const saveButton = page.getByRole('button', { name: 'Save', exact: true });
  await expect(saveButton).toBeEnabled();
  await saveButton.click();
  await expect(page.getByText('Unsaved changes', { exact: true })).toHaveCount(0);

  // Tab 2 (still holding its stale cached list) renames the scenario.
  await tab2Item.getByRole('button', { name: 'Rename', exact: true }).click();
  const renameDialog = tab2.getByRole('dialog', { name: 'Rename scenario', exact: true });
  await renameDialog.getByRole('textbox', { name: 'Name', exact: true }).fill('Renamed from tab 2');
  await renameDialog.getByRole('button', { name: 'Rename', exact: true }).click();
  await expect(tab2.locator('.library-item').filter({ hasText: 'Renamed from tab 2' })).toHaveCount(
    1,
  );

  // IndexedDB must hold the new name AND tab 1's newer description.
  const stored = await page.evaluate(
    () =>
      new Promise<{ id: string; document: { name: string; description: string } }[]>(
        (resolve, reject) => {
          const req = indexedDB.open('2nd-hand-combat', 1);
          req.onerror = () => reject(req.error);
          req.onsuccess = () => {
            const db = req.result;
            const tx = db.transaction('scenarios', 'readonly');
            const getAll = tx.objectStore('scenarios').getAll();
            tx.oncomplete = () => {
              db.close();
              resolve(getAll.result);
            };
            tx.onerror = () => {
              db.close();
              reject(tx.error);
            };
          };
        },
      ),
  );
  const record = stored.find((e) => e.document.name === 'Renamed from tab 2');
  expect(record).toBeDefined();
  expect(record!.document.description).toBe('Newer edit committed by tab 1');

  // Delete the record in tab 1 while tab 2 still lists it, then try renaming in tab 2.
  await page.reload();
  await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
  await page
    .locator('.library-item')
    .filter({ hasText: 'Renamed from tab 2' })
    .getByRole('button', { name: 'Delete', exact: true })
    .click();
  await page
    .getByRole('dialog', { name: 'Delete scenario', exact: true })
    .getByRole('button', { name: 'Delete', exact: true })
    .click();
  await expect(page.locator('.library-item')).toHaveCount(0);

  await tab2
    .locator('.library-item')
    .filter({ hasText: 'Renamed from tab 2' })
    .getByRole('button', { name: 'Rename', exact: true })
    .click();
  const staleDialog = tab2.getByRole('dialog', { name: 'Rename scenario', exact: true });
  await staleDialog.getByRole('textbox', { name: 'Name', exact: true }).fill('Should fail');
  await staleDialog.getByRole('button', { name: 'Rename', exact: true }).click();
  await expect(tab2.getByRole('alert')).toContainText('no longer exists');
  await expect(tab2.locator('.library-item')).toHaveCount(0);
  await tab2.close();
});

test('opening a saved scenario does not overwrite edits or newer navigation made during validation', async ({
  page,
}) => {
  await page.addInitScript(() => {
    const win = window as unknown as {
      delayNextAnalyze?: boolean;
      releaseDelayedAnalyze?: (() => void) | null;
    };
    const RealWorker = window.Worker;
    window.Worker = class extends RealWorker {
      override postMessage(message: unknown) {
        const msg = message as { type?: string };
        if (win.delayNextAnalyze && msg?.type === 'analyze') {
          win.delayNextAnalyze = false;
          win.releaseDelayedAnalyze = () => {
            win.releaseDelayedAnalyze = null;
            super.postMessage(message);
          };
          return;
        }
        super.postMessage(message);
      }
    };
  });
  await openMaker(page);
  await importFile(page, fixture('First saved draft'));
  await expect(page.getByText('Unsaved changes', { exact: true })).toHaveCount(0);

  // Arm a single delayed Worker analyze for the next Open click while the current draft is clean.
  await page.evaluate(() => {
    (window as unknown as { delayNextAnalyze?: boolean }).delayNextAnalyze = true;
  });
  await page
    .locator('.library-item')
    .filter({ hasText: 'First saved draft' })
    .getByRole('button', { name: 'Open', exact: true })
    .click();

  // Edit the draft while Open validation is still in flight.
  const nameInput = page.getByLabel('Name', { exact: true });
  await nameInput.fill('Edited while Open pending');
  await nameInput.blur();
  await expect(page.getByText('Unsaved changes', { exact: true })).toBeVisible();

  // Release the delayed analyze reply; the unsaved-changes guard must appear instead of overwriting.
  await page.evaluate(() => {
    (
      window as unknown as { releaseDelayedAnalyze?: (() => void) | null }
    ).releaseDelayedAnalyze?.();
  });
  const guardDialog = page.getByRole('dialog', { name: 'Unsaved changes' });
  await expect(guardDialog).toBeVisible();
  await guardDialog.getByRole('button', { name: 'Cancel', exact: true }).click();
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue('Edited while Open pending');
});

test('importing a scenario with duplicate unit, group, or faction IDs preserves the active draft', async ({
  page,
}) => {
  await openMaker(page);
  await importFile(page, fixture('Keep this clean draft'));
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue('Keep this clean draft');

  const dupUnits = fixture('Duplicate unit IDs');
  dupUnits.scenario.units[1].id = dupUnits.scenario.units[0].id;
  await page.locator('input[type="file"]').setInputFiles({
    name: 'dup-units.json',
    mimeType: 'application/json',
    buffer: Buffer.from(JSON.stringify(dupUnits)),
  });
  await expect(page.getByRole('alert')).toContainText('Unit IDs must be unique');
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue('Keep this clean draft');
});

test('v5 library record upgrades in memory to v6 without mutating IndexedDB, and v6 objectives/officerMode round trip', async ({
  page,
}, info) => {
  await openMaker(page);
  const baseV6 = await upgraded(page, fixture('Legacy v5 scenario'));
  const rawScenario = structuredClone(baseV6.scenario) as Record<string, unknown>;
  delete rawScenario.objectiveZones;
  const v5Record = {
    format: baseV6.format,
    schemaVersion: 5,
    name: baseV6.name,
    description: baseV6.description,
    scenario: rawScenario,
  };
  await page.evaluate(
    (document) =>
      new Promise<void>((resolve, reject) => {
        const request = indexedDB.open('2nd-hand-combat', 1);
        request.onerror = () => reject(request.error);
        request.onsuccess = () => {
          const db = request.result,
            tx = db.transaction('scenarios', 'readwrite');
          tx.objectStore('scenarios').put({
            id: 'legacy-v5-record',
            updatedAt: '2026-12-01T00:00:00.000Z',
            document,
          });
          tx.oncomplete = () => {
            db.close();
            resolve();
          };
          tx.onerror = () => {
            db.close();
            reject(tx.error);
          };
        };
      }),
    v5Record,
  );
  await page.reload();
  await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
  await page
    .locator('.library-item')
    .filter({ hasText: 'Legacy v5 scenario' })
    .getByRole('button', { name: 'Open', exact: true })
    .click();
  await page
    .getByRole('dialog', { name: 'Unsaved changes' })
    .getByRole('button', { name: 'Discard', exact: true })
    .click();
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue('Legacy v5 scenario');
  await expect(page.getByText('Unsaved changes', { exact: true })).toHaveCount(0);

  // In-memory upgraded document is schema v6 with objectiveZones: [] and no officerMode injected.
  const upgradedExport = await exported(page, info.outputPath('legacy-v5-upgraded-v6.json'));
  expect(upgradedExport.schemaVersion).toBe(7);
  expect(upgradedExport.scenario.objectiveZones).toEqual([]);
  expect(upgradedExport.scenario).not.toHaveProperty('officerMode');

  // Stored IndexedDB record must stay untouched at schemaVersion 5.
  const storedVersion = await page.evaluate(
    () =>
      new Promise<number>((resolve, reject) => {
        const request = indexedDB.open('2nd-hand-combat', 1);
        request.onerror = () => reject(request.error);
        request.onsuccess = () => {
          const db = request.result,
            tx = db.transaction('scenarios', 'readonly');
          const entry = tx.objectStore('scenarios').get('legacy-v5-record');
          tx.oncomplete = () => {
            db.close();
            resolve(entry.result.document.schemaVersion);
          };
          tx.onerror = () => {
            db.close();
            reject(tx.error);
          };
        };
      }),
  );
  expect(storedVersion).toBe(5);

  // Import a full v6 document carrying 1914 squad doctrine, objectiveZones, and officerMode.
  const fullV6 = structuredClone(baseV6) as Record<string, unknown>;
  const sc = fullV6.scenario as Record<string, unknown>;
  fullV6.name = 'Full v6 round trip';
  sc.objectiveZones = [
    {
      id: 1,
      name: 'Village Square',
      shape: { kind: 'circle', center: { x: 4.5, y: 4.5 }, radius: 2 },
      holdSeconds: 15,
      initialOwner: 1,
    },
  ];
  sc.officerMode = {
    playerFaction: 0,
    commanderUnitId: 1,
    allowAllSeeingViewer: false,
  };
  await importFile(page, fullV6);
  await expect(page.getByText('Ready to test', { exact: true })).toBeVisible();
  const rt = await exported(page, info.outputPath('full-v6-roundtrip.json'));
  expect(rt).toEqual(fullV6);
});
