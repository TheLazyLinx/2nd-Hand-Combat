// Map Maker over the real Worker/WASM path: resizing, coordinate placement and test battles,
// contours, factions, group trees with doctrine provenance, presets, objective zones, and
// Officer Mode defaults.

import { test, expect } from '@playwright/test';
import { readFile } from 'node:fs/promises';
import { observeWorkers, openDoctrineSection } from './helpers';

test.beforeEach(async ({ page }) => {
  await observeWorkers(page);
  await page.goto('/');
  await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
  await expect(page.getByText(/Draft can be saved|Ready to test/)).toBeVisible();
});

test('resize preserves the northwest corner and undo restores the map', async ({ page }) => {
  await page.getByLabel('Width', { exact: true }).fill('4');
  await page.getByLabel('Height', { exact: true }).fill('3');
  await page.getByRole('button', { name: 'Preview resize' }).click();
  await expect(page.getByText(/Northwest anchor/)).toBeVisible();
  await page.getByRole('button', { name: 'Apply resize' }).click();
  await expect(page.getByText('4 × 3', { exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Undo', exact: true }).click();
  await expect(page.getByText('128 × 80', { exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Redo', exact: true }).click();
  await expect(page.getByText('4 × 3', { exact: true })).toBeVisible();
});

test(
  'coordinate placements enable a test battle and return preserves the editor',
  { tag: '@smoke' },
  async ({ page }) => {
    await page.getByRole('button', { name: 'Soldier', exact: true }).click();
    await page.getByLabel('Edit column').fill('2');
    await page.getByLabel('Edit row').fill('2');
    await page.getByRole('button', { name: 'Apply at coordinates' }).click();
    await page.getByLabel('Faction', { exact: true }).selectOption('1');
    await page.getByLabel('Edit column').fill('28');
    await page.getByLabel('Edit row').fill('17');
    await page.getByRole('button', { name: 'Apply at coordinates' }).click();
    await expect(page.getByRole('button', { name: 'Test battle' })).toBeEnabled();
    await page.getByRole('button', { name: 'Test battle' }).click();
    await expect(page.getByTestId('battle-status')).toBeVisible();
    await page.getByRole('button', { name: /MapMaker/i }).click();
    await page.getByRole('tab', { name: 'Forces' }).click();
    await expect(page.getByRole('button', { name: '#1 North' })).toBeVisible();
    await expect(page.getByRole('button', { name: '#2 South' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Undo', exact: true })).toBeEnabled();
  },
);

test('editor contours, legend and resize preview fit wide and narrow viewports', async ({
  page,
}, info) => {
  await page.getByRole('tab', { name: 'Library' }).click();
  await page.getByRole('combobox', { name: /Copy built-in/ }).selectOption('ridge');
  await page
    .getByRole('dialog', { name: 'Unsaved changes', exact: true })
    .getByRole('button', { name: 'Discard', exact: true })
    .click();
  await page.getByRole('tab', { name: 'Scenario' }).click();
  await expect(page.getByLabel('Name', { exact: true })).toHaveValue('Ridge and Hollow');
  await expect(page.getByRole('button', { name: 'Export', exact: true })).toBeEnabled();
  await expect(page.getByLabel('Terrain legend', { exact: true })).toContainText('Woodland');
  for (const width of [1440, 900]) {
    await page.setViewportSize({ width, height: 1000 });
    await expect
      .poll(() => page.evaluate(() => document.documentElement.scrollWidth <= innerWidth))
      .toBe(true);
    await page.screenshot({ path: info.outputPath(`editor-ridge-${width}.png`), fullPage: true });
  }
  await page.getByLabel('Width', { exact: true }).fill('16');
  await page.getByRole('button', { name: 'Preview resize', exact: true }).click();
  await page.screenshot({ path: info.outputPath('resize-preview.png'), fullPage: true });
  await page.getByRole('button', { name: 'Cancel resize', exact: true }).click();
  await page.getByRole('checkbox', { name: 'Elevation overlay' }).uncheck();
  await expect(page.getByRole('checkbox', { name: 'Elevation overlay' })).not.toBeChecked();
});

test(
  'extreme valid terrain remains editable with bounded contour rendering',
  { tag: '@stress' },
  async ({ page }, info) => {
    const document = await page.evaluate(() => {
      const ready = window.observedWorkers[0].received.find((message) => message.type === 'ready');
      if (!ready || ready.type !== 'ready') throw new Error('Catalog unavailable');
      const width = 128,
        height = 128;
      return {
        format: '2nd-hand-combat-scenario',
        schemaVersion: 10,
        name: 'Extreme cliffs',
        description: '',
        scenario: {
          seed: 1,
          timeLimit: 180,
          factions: ready.catalog.defaultFactions,
          units: [],
          map: {
            width,
            height,
            surfaces: Array(width * height).fill('open'),
            elevations: Array.from({ length: (width + 1) * (height + 1) }, (_, i) =>
              i % 2 ? -100 : 100,
            ),
            obstacles: [],
            patrol: [],
          },
        },
      };
    });
    await page.locator('input[type=file]').setInputFiles({
      name: 'extreme.json',
      mimeType: 'application/json',
      buffer: Buffer.from(JSON.stringify(document)),
    });
    await expect(async () => {
      const guard = page.getByRole('dialog', { name: 'Unsaved changes', exact: true });
      if (await guard.isVisible())
        await guard.getByRole('button', { name: 'Discard', exact: true }).click();
      await expect(page.getByLabel('Name', { exact: true })).toHaveValue('Extreme cliffs');
    }).toPass({ timeout: 15000 });
    await expect(page.getByRole('button', { name: 'Export', exact: true })).toBeEnabled();
    const gaps = await page.evaluate(
      () =>
        new Promise<number[]>((resolve) => {
          const gaps: number[] = [];
          let previous = 0;
          const start = performance.now();
          function frame(now: number) {
            if (previous) gaps.push(now - previous);
            previous = now;
            if (now - start < 1500) requestAnimationFrame(frame);
            else resolve(gaps);
          }
          requestAnimationFrame(frame);
        }),
    );
    gaps.sort((a, b) => a - b);
    await info.attach('extreme-terrain-frames', {
      body: JSON.stringify({ p95: gaps[Math.floor(gaps.length * 0.95)], max: Math.max(...gaps) }),
      contentType: 'application/json',
    });
    expect(gaps[Math.floor(gaps.length * 0.95)]).toBeLessThan(100);
    expect(Math.max(...gaps)).toBeLessThan(750);
    await page.getByRole('button', { name: 'Zoom in', exact: true }).click();
    await page.screenshot({ path: info.outputPath('extreme-terrain.png') });
  },
);

test('Map Maker can add and remove factions and test a three-faction battle in Skirmish', async ({
  page,
}) => {
  await page.getByRole('tab', { name: 'Forces' }).click();
  await page.getByRole('button', { name: 'Add faction', exact: true }).click();
  await expect(page.getByTestId('editor-faction-2')).toBeVisible();
  await page.getByLabel('Faction 2 name', { exact: true }).fill('East');
  await page.getByLabel('Faction 2 name', { exact: true }).press('Tab');
  await page.getByRole('button', { name: 'Soldier', exact: true }).click();
  for (const [factionId, col, row] of [
    ['0', '4', '4'],
    ['1', '8', '4'],
    ['2', '6', '7'],
  ] as const) {
    await page.getByLabel('Faction', { exact: true }).selectOption(factionId);
    await page.getByLabel('Edit column').fill(col);
    await page.getByLabel('Edit row').fill(row);
    await page.getByRole('button', { name: 'Apply at coordinates' }).click();
  }
  await page.getByRole('tab', { name: 'Forces' }).click();
  await expect(page.getByRole('button', { name: '#3 East', exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Test battle' })).toBeEnabled();
  await page.getByRole('button', { name: 'Test battle' }).click();
  await expect(page.getByTestId('faction-0')).toContainText('North');
  await expect(page.getByTestId('faction-1')).toContainText('South');
  await expect(page.getByTestId('faction-2')).toContainText('East');
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('RUNNING');
  await page.getByRole('button', { name: /MapMaker/i }).click();
  await page.getByRole('tab', { name: 'Forces' }).click();
  await page
    .getByTestId('editor-faction-2')
    .getByRole('button', { name: 'Remove', exact: true })
    .click();
  await expect(page.getByTestId('editor-faction-2')).toHaveCount(0);
  await expect(page.getByRole('button', { name: '#3 East', exact: true })).toHaveCount(0);
  await page.getByRole('button', { name: 'Undo', exact: true }).click();
  await expect(page.getByTestId('editor-faction-2')).toBeVisible();
});

test('Map Maker builds a two-level group tree, overrides doctrine with provenance, and tests effective doctrine in Skirmish', async ({
  page,
}, info) => {
  // Place two North soldiers (#1, #2) and one South soldier (#3).
  await page.getByRole('button', { name: 'Soldier', exact: true }).click();
  for (const [factionId, col, row] of [
    ['0', '3', '4'],
    ['0', '3', '6'],
    ['1', '24', '5'],
  ] as const) {
    await page.getByLabel('Faction', { exact: true }).selectOption(factionId);
    await page.getByLabel('Edit column').fill(col);
    await page.getByLabel('Edit row').fill(row);
    await page.getByRole('button', { name: 'Apply at coordinates' }).click();
  }

  // Override faction-level route preference for North.
  await page.getByRole('tab', { name: 'Forces' }).click();
  await page.getByTestId('edit-faction-doctrine-0').click();
  await expect(page.getByTestId('faction-doctrine-editor')).toBeVisible();
  await page.getByTestId('faction-route-preference').selectOption('protected');
  await expect(page.getByTestId('faction-source-routePreference')).toHaveText('Faction: North');

  // Create root group "1st Platoon" and override engagement distance to 4.
  await page.getByRole('tab', { name: 'Forces' }).click();
  await page.getByTestId('add-group-0').click();
  await page.getByTestId('group-name').fill('1st Platoon');
  await page.getByTestId('group-name').press('Tab');
  await page.getByTestId('group-engagement-distance').fill('4');
  await expect(page.getByTestId('group-source-engagementDistance')).toHaveText(
    'Group: 1st Platoon',
  );
  await expect(page.getByTestId('group-source-routePreference')).toHaveText('Faction: North');

  // Create child group "Alpha Section" under 1st Platoon and verify inherited values/sources.
  await page.getByRole('tab', { name: 'Forces' }).click();
  await page.getByTestId('add-group-0').click();
  await page.getByTestId('group-name').fill('Alpha Section');
  await page.getByTestId('group-name').press('Tab');
  await page.getByTestId('group-parent').selectOption('1');
  await expect(page.getByTestId('group-engagement-distance')).toHaveValue('4');
  await expect(page.getByTestId('group-source-engagementDistance')).toHaveText(
    'Group: 1st Platoon',
  );
  await expect(page.getByTestId('group-source-routePreference')).toHaveText('Faction: North');

  // Assign soldiers #1 and #2 to Alpha Section.
  for (const label of ['#1 North', '#2 North']) {
    await page.getByRole('tab', { name: 'Forces' }).click();
    await page.getByRole('button', { name: label, exact: true }).click();
    await page.getByTestId('unit-group').selectOption('2');
  }

  // Set Soldier #1 as designated leader of Alpha Section.
  await page.getByRole('tab', { name: 'Forces' }).click();
  await page.getByTestId('select-group-2').click();
  await page.getByTestId('group-leader').selectOption('1');
  await page.getByRole('tab', { name: 'Forces' }).click();
  await expect(page.getByTestId('select-group-2')).toContainText('2u · L#1');

  // Inspect Soldier #1: verify inherited sources, soldier override, and Inherit reset.
  await page.getByRole('button', { name: '#1 North', exact: true }).click();
  await expect(page.getByTestId('engagement-distance')).toHaveValue('4');
  await expect(page.getByTestId('source-engagementDistance')).toHaveText('Group: 1st Platoon');
  await expect(page.getByTestId('route-preference')).toHaveValue('protected');
  await expect(page.getByTestId('source-routePreference')).toHaveText('Faction: North');
  await expect(page.getByTestId('source-fallbackHp')).toHaveText('Game default');

  await page.getByTestId('fallback-hp').fill('60');
  await expect(page.getByTestId('source-fallbackHp')).toHaveText('Soldier override');
  await page.getByTestId('reset-fallbackHp').click();
  await expect(page.getByTestId('fallback-hp')).toHaveValue('50');
  await expect(page.getByTestId('source-fallbackHp')).toHaveText('Game default');

  // Apply a soldier-level fallback override while leaving other fields inherited.
  await page.getByTestId('fallback-hp').fill('55');
  await expect(page.getByTestId('source-fallbackHp')).toHaveText('Soldier override');

  // Export JSON (schema v6) and verify partial overrides and group hierarchy.
  const downloaded = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Export', exact: true }).click();
  const path = info.outputPath('grouped-v4.json');
  await (await downloaded).saveAs(path);
  const exportedDoc = JSON.parse(await readFile(path, 'utf8'));
  expect(exportedDoc.schemaVersion).toBe(10);
  expect(exportedDoc.scenario.factions[0].doctrine).toEqual({ routePreference: 'protected' });
  expect(exportedDoc.scenario.groups).toEqual([
    { id: 1, name: '1st Platoon', faction: 0, doctrine: { engagementDistance: 4 } },
    { id: 2, name: 'Alpha Section', faction: 0, parent: 1, leader: 1, doctrine: {} },
  ]);
  expect(exportedDoc.scenario.units[0].group).toBe(2);
  expect(exportedDoc.scenario.units[0].doctrine).toEqual({ fallbackHp: 55 });
  expect(exportedDoc.scenario.units[1].group).toBe(2);
  expect(exportedDoc.scenario.units[1].doctrine).toEqual({});

  // Test battle in Skirmish: verify effective doctrine, provenance, and real WASM execution.
  await expect(page.getByRole('button', { name: 'Test battle', exact: true })).toBeEnabled();
  await page.getByRole('button', { name: 'Test battle', exact: true }).click();
  await expect(page.getByTestId('faction-0')).toContainText('Alpha Section');
  await page
    .getByTestId('faction-0')
    .getByRole('button', { name: /Infantry #1/ })
    .click();
  await expect(page.getByTestId('engagement-distance')).toHaveValue('4');
  await expect(page.getByTestId('source-engagementDistance')).toHaveText('Group: 1st Platoon');
  await expect(page.getByTestId('route-preference')).toHaveValue('protected');
  await expect(page.getByTestId('source-routePreference')).toHaveText('Faction: North');
  await expect(page.getByTestId('fallback-hp')).toHaveValue('55');
  await expect(page.getByTestId('source-fallbackHp')).toHaveText('Soldier override');

  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('RUNNING');
});

test('Map Maker authors doctrine presets, objective zones, and Officer Mode defaults in schema v6', async ({
  page,
}, info) => {
  // Place one soldier on each side.
  await page.getByRole('button', { name: 'Soldier', exact: true }).click();
  await page.getByLabel('Faction', { exact: true }).selectOption('0');
  await page.getByLabel('Edit column', { exact: true }).fill('10');
  await page.getByLabel('Edit row', { exact: true }).fill('10');
  await page.getByRole('button', { name: 'Apply at coordinates', exact: true }).click();

  await page.getByLabel('Faction', { exact: true }).selectOption('1');
  await page.getByLabel('Edit column', { exact: true }).fill('30');
  await page.getByLabel('Edit row', { exact: true }).fill('10');
  await page.getByRole('button', { name: 'Apply at coordinates', exact: true }).click();

  // Apply a 1914 doctrine preset to Faction 0.
  await page.getByRole('tab', { name: 'Forces' }).click();
  await page.getByTestId('edit-faction-doctrine-0').click();
  await page.getByTestId('faction-doctrine-preset').selectOption('1914-close-order');
  await page.getByTestId('faction-apply-doctrine-preset').click();
  await openDoctrineSection(page, 'formation', 'faction-');
  await openDoctrineSection(page, 'fire', 'faction-');
  await expect(page.getByTestId('faction-formation')).toHaveValue('line');
  await expect(page.getByTestId('faction-fire-discipline')).toHaveValue('volley');

  // Place and configure an objective zone using the objective tool.
  await page.getByRole('button', { name: 'Objective', exact: true }).click();
  await page.getByLabel('Edit column', { exact: true }).fill('20');
  await page.getByLabel('Edit row', { exact: true }).fill('10');
  await page.getByRole('button', { name: 'Apply at coordinates', exact: true }).click();
  await expect(page.getByTestId('selected-objective-controls')).toBeVisible();
  await page.getByTestId('objective-name').fill('Bridgehead');
  await page.getByTestId('objective-name').blur();
  await page.getByTestId('objective-hold-seconds').fill('25');
  await page.getByTestId('objective-hold-seconds').blur();
  await page.getByTestId('objective-owner').selectOption('1');

  // Enable Officer Mode defaults on the Scenario tab (Allow All-seeing defaults unchecked).
  await page.getByRole('tab', { name: 'Scenario' }).click();
  await page.getByTestId('maker-officer-enabled').check();
  await expect(page.getByTestId('maker-officer-allow-all-seeing')).not.toBeChecked();
  await page.getByTestId('maker-officer-commander').selectOption('1');

  await expect(page.getByText('Ready to test', { exact: true })).toBeVisible();
  const downloaded = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Export', exact: true }).click();
  const path = info.outputPath('v6-authored.json');
  await (await downloaded).saveAs(path);
  const doc = JSON.parse(await readFile(path, 'utf8'));
  expect(doc.schemaVersion).toBe(10);
  expect(doc.scenario.factions[0].doctrine).toMatchObject({
    formation: 'line',
    fireDiscipline: 'volley',
    initiative: 'low',
  });
  expect(doc.scenario.objectiveZones).toEqual([
    expect.objectContaining({
      id: 1,
      name: 'Bridgehead',
      holdSeconds: 25,
      initialOwner: 1,
    }),
  ]);
  expect(doc.scenario.officerMode).toEqual({
    playerFaction: 0,
    commanderUnitId: 1,
    allowAllSeeingViewer: false,
  });
});

test('an objective hold shorter than the capture floor is kept and noted', async ({ page }) => {
  await page.getByRole('button', { name: 'Objective', exact: true }).click();
  await page.getByLabel('Edit column', { exact: true }).fill('20');
  await page.getByLabel('Edit row', { exact: true }).fill('10');
  await page.getByRole('button', { name: 'Apply at coordinates', exact: true }).click();
  const hold = page.getByTestId('objective-hold-seconds');
  const floor = page.getByTestId('objective-hold-floor');
  await hold.fill('25');
  await hold.blur();
  await expect(hold).toHaveValue('25');
  await expect(floor).toHaveText('Capture takes at least 45 s in battle');
  await hold.fill('60');
  await hold.blur();
  await expect(floor).toHaveCount(0);
});

test('a scenario authored with Officer Mode defaults runs in Skirmish as a Vanilla battle', async ({
  page,
}) => {
  // BUG-1: Skirmish starts All-seeing, which an Officer Mode battle refuses; the run drops the
  // Officer Mode block, while the setup keeps it for Reset.
  await page.getByRole('button', { name: 'Soldier', exact: true }).click();
  for (const [factionId, col] of [
    ['0', '10'],
    ['1', '30'],
  ] as const) {
    await page.getByLabel('Faction', { exact: true }).selectOption(factionId);
    await page.getByLabel('Edit column', { exact: true }).fill(col);
    await page.getByLabel('Edit row', { exact: true }).fill('10');
    await page.getByRole('button', { name: 'Apply at coordinates', exact: true }).click();
  }
  await page.getByRole('tab', { name: 'Scenario' }).click();
  await page.getByTestId('maker-officer-enabled').check();
  await expect(page.getByTestId('maker-officer-allow-all-seeing')).not.toBeChecked();
  await page.getByTestId('maker-officer-commander').selectOption('1');

  await page.getByRole('button', { name: 'Test battle' }).click();
  await expect(page.getByTestId('start-battle')).toBeEnabled();
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('RUNNING');
  await page.getByTestId('viewer-select').selectOption('faction:1');
  await expect(page.getByTestId('battle-status')).toHaveText('RUNNING');

  await page.getByTestId('reset-battle').click();
  await expect(page.getByTestId('start-battle')).toBeEnabled();
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('RUNNING');
});
