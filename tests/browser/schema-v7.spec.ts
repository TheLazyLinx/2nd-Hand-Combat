/**
 * Schema v7 browser coverage: Map Maker authoring of heavy MGs, soldier
 * training and condition, and group standing plans through export, the IndexedDB library and a
 * real WASM test battle; and the Officer Mode briefing choice of commander experience (ADR 0024 §1). Documents now export as the
 * current schema (v10, ADR 0033); the v8 and v9 fields have their own coverage in `schema-v8.spec.ts`
 * and `schema-v9.spec.ts`.
 */
import { expect, test, type Page } from '@playwright/test';
import { readFile } from 'node:fs/promises';
import { latestFrame, observeWorkers } from './helpers';
import { applyAt, makerTab, openFromLibrary } from './library-helpers';

async function openMaker(page: Page) {
  await page.goto('/');
  await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
  await expect(page.getByText(/Draft can be saved|Ready to test/)).toBeVisible();
}

async function exported(page: Page, path: string) {
  const downloaded = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Export', exact: true }).click();
  await (await downloaded).saveAs(path);
  return JSON.parse(await readFile(path, 'utf8'));
}

test.beforeEach(async ({ page }) => observeWorkers(page));

test('Map Maker authors a heavy MG, soldier condition and a squad standing plan in schema v7', async ({
  page,
}, info) => {
  await openMaker(page);
  await page.getByLabel('Name', { exact: true }).fill('MG post');

  // One soldier per side, then a North squad that soldier #1 joins.
  await page.getByRole('button', { name: 'Soldier', exact: true }).click();
  await page.getByLabel('Faction', { exact: true }).selectOption('0');
  await applyAt(page, 10, 10);
  await page.getByLabel('Faction', { exact: true }).selectOption('1');
  await applyAt(page, 40, 10);
  await makerTab(page, 'Forces');
  await page.getByTestId('add-group-0').click();
  await makerTab(page, 'Forces');
  await page.getByRole('button', { name: '#1 North', exact: true }).click();
  await page.getByTestId('unit-group').selectOption('1');

  // Training and starting condition for soldier #1.
  await page.getByTestId('unit-mg-training').selectOption('trained');
  await page.getByTestId('unit-starting-condition').fill('80');
  await page.getByTestId('unit-starting-condition').blur();
  await page.getByTestId('unit-illness').selectOption('exhausted');
  await page.getByTestId('unit-officer-experience').selectOption('veteran');

  // A North heavy MG, emplaced and crewed by the squad.
  await page.getByRole('button', { name: 'Crewed gun', exact: true }).click();
  await page.getByLabel('Faction', { exact: true }).selectOption('0');
  await applyAt(page, 12, 10);
  await expect(page.getByTestId('selected-emplaced-controls')).toBeVisible();
  await expect(page.getByLabel('Map editor')).toHaveAttribute('data-editor-mounts', '1');
  await page.getByTestId('emplaced-state').selectOption('emplaced');
  await page.getByTestId('emplaced-ammo').fill('500');
  await page.getByTestId('emplaced-ammo').blur();
  await page.getByTestId('emplaced-group').selectOption('1');

  // Standing plan: move then hold, with a Plan B fallback recorded by map coordinates.
  await makerTab(page, 'Forces');
  await page.getByTestId('select-group-1').click();
  await expect(page.getByTestId('group-standing-plan')).toBeVisible();
  await page.getByTestId('plan-record-main').click();
  await applyAt(page, 14, 10);
  await page.getByTestId('standing-plan-tool').selectOption('holdAtPoint');
  await applyAt(page, 16, 10);
  await page.getByTestId('plan-record-main').click();
  await page.getByTestId('plan-add-branch').click();
  await page.getByTestId('plan-branch-label').fill('Pull back');
  await page.getByTestId('standing-plan-tool').selectOption('fallBackRally');
  await page.getByTestId('plan-record-branch').click();
  await applyAt(page, 6, 10);
  await page.getByTestId('plan-record-branch').click();
  await expect(page.getByTestId('plan-step')).toHaveCount(3);
  await expect(page.getByLabel('Map editor')).toHaveAttribute('data-editor-plan-stops', '3');
  await expect(page.getByText('Ready to test', { exact: true })).toBeVisible();

  const doc = await exported(page, info.outputPath('mg-post-v7.json'));
  expect(doc.schemaVersion).toBe(10);
  expect(doc.scenario.emplacedWeapons).toEqual([
    {
      id: 1,
      definitionId: expect.any(String),
      position: { x: 12.5, y: 10.5 },
      facingRad: expect.any(Number),
      initialState: 'emplaced',
      rangedIn: true,
      ammoRounds: 500,
      initialFaction: 0,
      assignedGroup: 1,
    },
  ]);
  expect(doc.scenario.units[0]).toMatchObject({
    group: 1,
    proficiencies: ['heavyMg'],
    startingCondition: 80,
    nonBattleCondition: 'exhausted',
    officerExperience: 'veteran',
  });
  for (const field of [
    'proficiencies',
    'startingCondition',
    'nonBattleCondition',
    'officerExperience',
  ]) {
    expect(doc.scenario.units[1]).not.toHaveProperty(field);
  }
  expect(doc.scenario.groups[0].standingPlan).toEqual({
    steps: [
      {
        payload: { kind: 'moveAdvance', destination: { x: 14.5, y: 10.5 } },
        advanceWhen: { kind: 'onArrival', radiusM: 6 },
      },
      {
        payload: { kind: 'hold', position: { x: 16.5, y: 10.5 } },
        advanceWhen: { kind: 'immediate' },
      },
    ],
    contingencies: [
      {
        label: 'Pull back',
        trigger: { kind: 'pinnedForSeconds', seconds: 10 },
        steps: [
          {
            payload: { kind: 'fallBackRally', destination: { x: 6.5, y: 10.5 } },
            advanceWhen: { kind: 'onArrival', radiusM: 6 },
          },
        ],
      },
    ],
  });

  // The library round trip keeps every v7 field.
  await page.getByRole('button', { name: 'Save', exact: true }).first().click();
  await expect(page.getByText('Unsaved changes', { exact: true })).toHaveCount(0);
  await page.reload();
  await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
  await openFromLibrary(page, 'MG post');
  expect(await exported(page, info.outputPath('mg-post-reopened.json'))).toEqual(doc);

  // The real WASM battle receives the emplaced, squad-assigned gun.
  await expect(page.getByRole('button', { name: 'Test battle', exact: true })).toBeEnabled();
  await page.getByRole('button', { name: 'Test battle', exact: true }).click();
  await page.getByTestId('start-battle').click();
  await expect
    .poll(async () => {
      const mount = (await latestFrame(page))?.emplacedWeapons[0];
      return mount && { state: mount.state, faction: mount.faction, group: mount.assignedGroup };
    })
    .toEqual({ state: 'emplaced', faction: 0, group: 1 });
});

test('the Officer Mode briefing sets the starting commander experience and its plan capacity', async ({
  page,
}) => {
  await page.goto('/');
  await page.getByTestId('open-officer-mode').click();
  await expect(page.getByTestId('officer-battle-status')).toHaveText('BRIEFING');
  const experience = page.getByTestId('officer-experience-select');
  await expect(experience).toHaveValue('');
  await expect(experience.locator('option').first()).toHaveText('As authored (Regular)');
  await experience.selectOption('master');

  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('officer-battle-status')).toHaveText('RUNNING');
  await expect
    .poll(() =>
      page.evaluate(() => {
        const msgs = window.observedWorkers.at(-1)?.received ?? [];
        const snap = msgs.findLast((m) => m.type === 'compactSnapshot');
        const officer = snap?.type === 'compactSnapshot' ? snap.officer : undefined;
        return officer
          ? {
              experience: officer.commanderExperience,
              steps: officer.maxQueueSteps,
              branches: officer.maxContingencies,
            }
          : null;
      }),
    )
    .toEqual({ experience: 'master', steps: 4, branches: 2 });
  await expect(page.getByTestId('officer-plan-builder')).toContainText('STEPS 0/4');
});
