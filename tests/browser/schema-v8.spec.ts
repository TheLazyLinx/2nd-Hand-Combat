/**
 * Schema v8 (ADR 0026 §7, Sprint G Phase 41) browser coverage: doctrine `fireTempo` and
 * `tempoLatitude` and the heavy MG "ranged in" flag authored in Map Maker, through export, the
 * IndexedDB library and the real Worker start command; the v7 -> v8 in-memory upgrade that gives
 * each gun `rangedIn` from its starting state, leaves doctrine to inherit, and leaves stored
 * records alone; and the plan builder's "another squad's step" condition (ADR 0024 §2a).
 */
import { expect, test, type Page } from '@playwright/test';
import { observeWorkers } from './helpers';
import {
  applyAt,
  exported,
  importFile,
  openFromLibrary,
  openMaker,
  storedSchemaVersion,
  storeRecord,
} from './library-helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

/** One soldier per side: #1 North at (10, 10), #2 South at (40, 10). */
async function placeOpposingSoldiers(page: Page) {
  await page.getByRole('button', { name: 'soldier', exact: true }).click();
  await page.getByLabel('Faction', { exact: true }).selectOption('0');
  await applyAt(page, 10, 10);
  await page.getByLabel('Faction', { exact: true }).selectOption('1');
  await applyAt(page, 40, 10);
}

/** A North heavy MG at (`column`, 10), selected for editing. */
async function placeGun(page: Page, column: number) {
  await page.getByRole('button', { name: 'emplaced', exact: true }).click();
  await page.getByLabel('Faction', { exact: true }).selectOption('0');
  await applyAt(page, column, 10);
  await expect(page.getByTestId('selected-emplaced-controls')).toBeVisible();
}

test('fire tempo, tempo latitude and a ranged-in gun survive export and the library and reach the Worker', async ({
  page,
}, info) => {
  await openMaker(page);
  await page.getByLabel('Name', { exact: true }).fill('Tempo and ranging');
  await placeOpposingSoldiers(page);

  // North fires deliberately; soldier #1 inherits it and takes free latitude for himself.
  await page.getByTestId('edit-faction-doctrine-0').click();
  await page.getByTestId('faction-squad-doctrine-section').locator('summary').click();
  await expect(page.getByTestId('faction-fire-tempo')).toHaveValue('aimed');
  await page.getByTestId('faction-fire-tempo').selectOption('deliberate');
  await page.getByRole('button', { name: '#1 North', exact: true }).click();
  await page.getByTestId('squad-doctrine-section').locator('summary').click();
  await expect(page.getByTestId('fire-tempo')).toHaveValue('deliberate');
  await expect(page.getByTestId('source-fireTempo')).toHaveText('Faction: North');
  await expect(page.getByTestId('tempo-latitude')).toHaveValue('limited');
  await expect(page.getByTestId('source-tempoLatitude')).toHaveText('Game default');
  await page.getByTestId('tempo-latitude').selectOption('free');
  await expect(page.getByTestId('source-tempoLatitude')).toHaveText('Soldier override');

  // A placed gun starts packed and not ranged in; emplacing it ranges it in, and the author can
  // still clear the flag (an emplaced gun that has not ranged its ground).
  await placeGun(page, 12);
  const rangedIn = page.getByTestId('emplaced-ranged-in');
  await expect(rangedIn).not.toBeChecked();
  await page.getByTestId('emplaced-state').selectOption('emplaced');
  await expect(rangedIn).toBeChecked();
  await rangedIn.uncheck();
  await expect(page.getByText('Ready to test', { exact: true })).toBeVisible();

  const doc = await exported(page, info.outputPath('tempo-ranging-v8.json'));
  expect(doc.schemaVersion).toBe(8);
  expect(doc.scenario.factions[0].doctrine.fireTempo).toBe('deliberate');
  expect(doc.scenario.units[0].doctrine).toMatchObject({ tempoLatitude: 'free' });
  expect(doc.scenario.units[0].doctrine).not.toHaveProperty('fireTempo');
  expect(doc.scenario.units[1].doctrine).toEqual({});
  expect(doc.scenario.emplacedWeapons).toMatchObject([
    { initialState: 'emplaced', rangedIn: false },
  ]);

  // The library round trip keeps every v8 field.
  await page.getByRole('button', { name: 'Save', exact: true }).first().click();
  await expect(page.getByText('Unsaved changes', { exact: true })).toHaveCount(0);
  await page.reload();
  await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
  await openFromLibrary(page, 'Tempo and ranging');
  expect(await exported(page, info.outputPath('tempo-ranging-reopened.json'))).toEqual(doc);

  // The Worker's start command carries them to the simulation.
  await page.getByRole('button', { name: 'Test battle', exact: true }).click();
  await page.getByTestId('start-battle').click();
  await expect
    .poll(() =>
      page.evaluate(() => {
        const start = (window.observedWorkers.at(-1)?.sent ?? []).findLast(
          (m) => m.type === 'start',
        );
        if (start?.type !== 'start') return null;
        return {
          fireTempo: start.scenario.factions[0].doctrine.fireTempo,
          tempoLatitude: start.scenario.units[0].doctrine.tempoLatitude,
          rangedIn: start.scenario.emplacedWeapons?.[0]?.rangedIn,
        };
      }),
    )
    .toEqual({ fireTempo: 'deliberate', tempoLatitude: 'free', rangedIn: false });
});

test('a v7 record and a v7 file open as v8 with rangedIn from each gun and doctrine left to inherit', async ({
  page,
}, info) => {
  await openMaker(page);
  await page.getByLabel('Name', { exact: true }).fill('Legacy v7 scenario');
  await placeOpposingSoldiers(page);
  await placeGun(page, 12);
  await page.getByTestId('emplaced-state').selectOption('emplaced');
  await placeGun(page, 14);
  await expect(page.getByText('Ready to test', { exact: true })).toBeVisible();
  const current = await exported(page, info.outputPath('current.json'));

  // A v7 document has no v8 fields at all.
  const v7 = structuredClone(current);
  v7.schemaVersion = 7;
  for (const mount of v7.scenario.emplacedWeapons) delete mount.rangedIn;
  expect(v7.scenario.emplacedWeapons.map((m: { initialState: string }) => m.initialState)).toEqual([
    'emplaced',
    'packed',
  ]);
  await storeRecord(page, 'legacy-v7-record', v7, '2026-12-06T00:00:00.000Z');
  await page.reload();
  await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
  await openFromLibrary(page, 'Legacy v7 scenario');
  await expect(page.getByText('Unsaved changes', { exact: true })).toHaveCount(0);

  // The emplaced gun is ranged in and the packed one is not; nothing else is injected.
  const upgraded = structuredClone(v7);
  upgraded.schemaVersion = 8;
  upgraded.scenario.emplacedWeapons[0].rangedIn = true;
  upgraded.scenario.emplacedWeapons[1].rangedIn = false;
  expect(await exported(page, info.outputPath('v7-record-upgraded.json'))).toEqual(upgraded);
  expect(await storedSchemaVersion(page, 'legacy-v7-record')).toBe(7);

  // Doctrine without the new fields inherits the game defaults.
  await page.getByRole('button', { name: '#1 North', exact: true }).click();
  await page.getByTestId('squad-doctrine-section').locator('summary').click();
  await expect(page.getByTestId('fire-tempo')).toHaveValue('aimed');
  await expect(page.getByTestId('tempo-latitude')).toHaveValue('limited');
  await expect(page.getByTestId('source-fireTempo')).toHaveText('Game default');

  // The same document imported as a v7 file upgrades the same way.
  const file = { ...v7, name: 'Imported v7 scenario' };
  await importFile(page, file);
  expect(await exported(page, info.outputPath('v7-file-upgraded.json'))).toEqual({
    ...upgraded,
    name: file.name,
  });
});

test("a standing plan waits for another squad's step, and Rust checks the step exists", async ({
  page,
}, info) => {
  await openMaker(page);
  await page.getByLabel('Name', { exact: true }).fill('Fire and manoeuvre');
  await placeOpposingSoldiers(page);
  await page.getByRole('button', { name: 'soldier', exact: true }).click();
  await page.getByLabel('Faction', { exact: true }).selectOption('0');
  await applyAt(page, 10, 14);

  // Two North squads: #1 North leads squad 1, #3 North leads squad 2.
  await page.getByTestId('add-group-0').click();
  await page.getByTestId('add-group-0').click();
  await page.getByRole('button', { name: '#1 North', exact: true }).click();
  await page.getByTestId('unit-group').selectOption('1');
  await page.getByRole('button', { name: '#3 North', exact: true }).click();
  await page.getByTestId('unit-group').selectOption('2');

  // Squad 2 bounds forward in one step.
  await page.getByTestId('select-group-2').click();
  await page.getByTestId('plan-record-main').click();
  await applyAt(page, 16, 14);
  await page.getByTestId('plan-record-main').click();

  // Squad 1 moves once squad 2 has finished its step, and falls back if squad 2's step is done
  // while it is still waiting.
  await page.getByTestId('select-group-1').click();
  await page.getByTestId('plan-record-main').click();
  await applyAt(page, 16, 10);
  await page.getByTestId('plan-record-main').click();
  await page.getByTestId('plan-step-completion').selectOption('onGroupStepCompleted');
  const squad = page.getByTestId('plan-condition-group');
  const step = page.getByTestId('plan-condition-step');
  await expect(squad).toHaveValue('2');
  await expect(step).toHaveValue('1');
  await expect(page.getByText('Ready to test', { exact: true })).toBeVisible();

  // Squad 2 has no second step: Rust refuses the wait until it names one that exists.
  await step.fill('2');
  await expect(page.getByText('Draft can be saved; resolve issues to test.')).toBeVisible();
  await step.fill('1');
  await expect(page.getByText('Ready to test', { exact: true })).toBeVisible();

  await page.getByTestId('plan-add-branch').click();
  await page.getByTestId('plan-branch-trigger').selectOption('groupStepCompleted');
  await expect(page.getByTestId('plan-condition-group')).toHaveCount(2);
  await page.getByTestId('standing-plan-tool').selectOption('fallBackRally');
  await page.getByTestId('plan-record-branch').click();
  await applyAt(page, 6, 10);
  await page.getByTestId('plan-record-branch').click();
  await expect(page.getByText('Ready to test', { exact: true })).toBeVisible();

  const doc = await exported(page, info.outputPath('wait-for-squad.json'));
  const plan = doc.scenario.groups.find((g: { id: number }) => g.id === 1).standingPlan;
  expect(plan.steps[0].advanceWhen).toEqual({
    kind: 'onGroupStepCompleted',
    groupId: 2,
    stepIndex: 0,
  });
  expect(plan.contingencies[0].trigger).toEqual({
    kind: 'groupStepCompleted',
    groupId: 2,
    stepIndex: 0,
  });
});
