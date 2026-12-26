/**
 * Doctrine Editor overhaul: the preset picker previews a preset's description before
 * it is applied; each collapsible section counts its local overrides, marks overridden fields and
 * resets them all in one edit; and Skirmish setup edits a faction's doctrine, which its squads
 * inherit in Rust analysis and which the battle starts with.
 */
import { expect, test } from '@playwright/test';
import {
  analyzed,
  clickMap,
  observeWorkers,
  openDoctrineSection,
  openSkirmish,
  place,
  squadNamed,
} from './helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

test('approach distance allows Hold to fire while Patrol closes on the same enemy', async ({
  page,
}) => {
  await openSkirmish(page);
  await place(page, 0, 20.5, 40.5);
  const slider = page.getByTestId('engagement-distance');
  await expect(slider).toHaveAccessibleName(/Approach distance/);
  await expect(slider).toHaveAccessibleDescription(
    /5 m approach, Hold can fire .*60 m .*Patrol may move closer/,
  );

  const [hold, patrol] = await page.evaluate(async () => {
    const original = window.observedWorkers.at(-1)!;
    const run = async (mission: 'hold' | 'patrol') => {
      const worker = new Worker(original.url, { type: 'module' });
      try {
        return await new Promise<{ x: number; shots: number }>((resolve, reject) => {
          worker.onmessage = ({ data }) => {
            if (data.type === 'error') reject(new Error(data.message));
            if (data.type === 'ready') {
              const positions = [20.5, 80.5].map((x) => ({ x, y: 40.5 }));
              const scenario = {
                seed: 42,
                timeLimit: 10,
                factions: data.catalog.defaultFactions,
                groups: [],
                loadouts: [],
                objectiveZones: [],
                map: {
                  width: 100,
                  height: 80,
                  surfaces: Array(8000).fill('open'),
                  elevations: Array(101 * 81).fill(0),
                  obstacles: [],
                  patrol: positions,
                },
                units: positions.map((position, faction) => ({
                  id: faction + 1,
                  faction,
                  position,
                  definitionId: 'infantry',
                  doctrine: { mission, engagementDistance: 5, chargeDistance: 0 },
                })),
              };
              worker.postMessage({ type: 'start', battleId: 1, scenario, speed: 4 });
            }
            const frame = window.decodeFrame(data);
            if (frame && (frame.elapsed >= 10 || frame.result)) {
              const soldier = frame.units[0];
              resolve({ x: soldier.position.x, shots: soldier.shotsFired });
            }
          };
          worker.postMessage({ type: 'initialize' });
        });
      } finally {
        worker.terminate();
      }
    };
    return Promise.all([run('hold'), run('patrol')]);
  });
  expect(hold.x).toBe(20.5);
  expect(hold.shots).toBeGreaterThan(0);
  expect(patrol.x).toBeGreaterThan(20.5);
  expect(patrol.shots).toBe(0);
});

test('a preset previews its description, and each section counts, marks and resets its overrides', async ({
  page,
}) => {
  await openSkirmish(page);
  await place(page, 1, 100.5, 40.5);
  await place(page, 0, 20.5, 40.5);
  const editor = page.getByTestId('selected-unit');

  // Only Engagement & Movement starts open; nothing is overridden yet.
  await expect(page.getByTestId('engagement-section')).toHaveAttribute('open', '');
  for (const id of ['fire', 'formation', 'supplies'])
    await expect(page.getByTestId(`${id}-section`)).not.toHaveAttribute('open', '');
  await expect(editor.locator('.override-badge')).toHaveCount(0);

  // Choosing a preset shows what it is before anything changes.
  await page.getByTestId('doctrine-preset').selectOption('1906-german-drill');
  await expect(page.getByTestId('doctrine-preset-description')).toContainText('Exerzier-Reglement');
  await expect(page.getByTestId('charge-trigger')).toHaveValue('distance');
  await expect(editor.locator('.override-badge')).toHaveCount(0);

  await page.getByTestId('apply-doctrine-preset').click();
  await expect(page.getByTestId('charge-trigger')).toHaveValue('enemySuppressed');
  await expect(page.getByTestId('source-chargeTrigger')).toHaveText('Soldier override');
  // The badges show on closed sections too.
  await expect(page.getByTestId('engagement-overrides')).toHaveText('4 overrides');
  await expect(page.getByTestId('fire-overrides')).toHaveText('4 overrides');
  await expect(page.getByTestId('formation-overrides')).toHaveText('3 overrides');
  await expect(page.getByTestId('supplies-overrides')).toHaveText('1 override');
  await expect(page.getByTestId('field-chargeTrigger')).toHaveAttribute('data-overridden', 'true');
  await expect(page.getByTestId('field-mission')).toHaveAttribute('data-overridden', 'false');

  // Reset all clears only that section's overrides, in one edit sent to Rust.
  await page.getByTestId('fire-reset-all').click();
  await expect(page.getByTestId('fire-overrides')).toHaveCount(0);
  await expect(page.getByTestId('fire-reset-all')).toHaveCount(0);
  await expect(page.getByTestId('engagement-overrides')).toHaveText('4 overrides');
  await expect(page.getByTestId('fire-section')).not.toHaveAttribute('open', '');
  await openDoctrineSection(page, 'fire');
  await expect(page.getByTestId('source-fireTempo')).toHaveText('Game default');
  await expect(page.getByTestId('field-maxShootersPerTarget')).toHaveAttribute(
    'data-overridden',
    'false',
  );
  await expect
    .poll(async () => {
      const unit = (await analyzed(page))?.units.find((u) => u.faction === 0);
      return unit && Object.keys(unit.doctrine).sort();
    })
    .toEqual([
      'chargeDistance',
      'chargeTrigger',
      'engagementDistance',
      'entrenchOnHold',
      'formation',
      'formationOverCover',
      'initiative',
      'positionPreference',
    ]);
});

test('a new preset replaces what is left of the old one and keeps settings made by hand', async ({
  page,
}) => {
  await openSkirmish(page);
  await place(page, 0, 20.5, 40.5);
  const applied = async (preset: string) => {
    await page.getByTestId('faction-doctrine-preset').selectOption(preset);
    await page.getByTestId('faction-apply-doctrine-preset').click();
  };
  const doctrine = async () => (await analyzed(page))?.factions[0].doctrine;
  const marchColumn = {
    formation: 'column',
    routePreference: 'fastest',
    fireWhileMoving: false,
    initiative: 'low',
    deploymentInertia: 1,
    chargeDistance: 0,
  };

  // A few settings made by hand are no preset, even where one has the same.
  await page.getByTestId('faction-doctrine-button-0').click();
  await openDoctrineSection(page, 'supplies', 'faction-');
  await page.getByTestId('faction-field-grenades').locator('summary').click();
  await page.getByTestId('faction-grenade-policy').selectOption('never');
  await applied('1906-german-drill');
  await expect.poll(doctrine).toMatchObject({
    chargeTrigger: 'enemySuppressed',
    grenades: { policy: 'never' },
  });

  // The tempo is changed by hand after the preset; the rest of the preset gives way to the next.
  await openDoctrineSection(page, 'fire', 'faction-');
  await page.getByTestId('faction-fire-tempo').selectOption('rapid');
  await applied('1914-march-column');
  await expect.poll(async () => (await doctrine())?.formation).toBe('column');
  const { grenades, ...rest } = (await doctrine())!;
  expect(grenades).toMatchObject({ policy: 'never' });
  expect(rest).toEqual({ ...marchColumn, fireTempo: 'rapid' });
});

test('a faction preset set in Skirmish setup is inherited by its squads and starts the battle', async ({
  page,
}) => {
  await openSkirmish(page);
  await page.getByTestId('deploy-squad-fr-escouade-1914').click();
  await clickMap(page, 12.5, 40);
  await expect
    .poll(async () => squadNamed(await analyzed(page), 'Escouade 1')?.units.length)
    .toBe(15);
  await page.getByTestId('add-soldier-1').click();
  await page.getByTestId('deploy-squad-de-gruppe-1914').click();
  await clickMap(page, 110.5, 40);

  // The faction header opens the faction's doctrine in the detail pane.
  await page.getByTestId('faction-doctrine-button-0').click();
  const factionEditor = page.getByTestId('faction-doctrine-editor');
  await expect(factionEditor).toContainText('FACTION DOCTRINE');
  await expect(page.getByTestId('faction-doctrine-button-0')).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  await page.getByTestId('faction-doctrine-preset').selectOption('1914-french-drill');
  await expect(page.getByTestId('faction-doctrine-preset-description')).toContainText(
    'Règlement de manœuvre',
  );
  await page.getByTestId('faction-apply-doctrine-preset').click();
  await expect(page.getByTestId('faction-supplies-overrides')).toHaveText('1 override');
  await expect
    .poll(async () => (await analyzed(page))?.factions[0].doctrine)
    .toMatchObject({ chargeTrigger: 'distance', entrenchOnHold: false, initiative: 'low' });

  // A soldier of the escouade inherits the faction's spade order through Rust's resolution.
  const squad = squadNamed(await analyzed(page), 'Escouade 1')!;
  const rifleman = squad.units.find((u) => u.id !== squad.group.leader)!;
  await page
    .getByTestId('faction-0')
    .getByRole('button', { name: new RegExp(`#${rifleman.id}\\b`) })
    .click();
  await expect(factionEditor).toHaveCount(0);
  await openDoctrineSection(page, 'supplies');
  await expect(page.getByTestId('entrench-on-hold')).not.toBeChecked();
  await expect(page.getByTestId('source-entrenchOnHold')).toHaveText(/^Faction: /);

  // The battle starts with the faction's doctrine.
  await expect(page.getByTestId('start-battle')).toBeEnabled();
  await page.getByTestId('start-battle').click();
  await expect
    .poll(() =>
      page.evaluate(() => {
        const start = (window.observedWorkers.at(-1)?.sent ?? []).findLast(
          (m) => m.type === 'start',
        );
        return start?.type === 'start' ? start.scenario.factions[0].doctrine : null;
      }),
    )
    .toMatchObject({ chargeTrigger: 'distance', entrenchOnHold: false, initiative: 'low' });
  await expect(page.getByTestId('faction-doctrine-button-0')).toHaveCount(0);
});

test('a soldier is offered only the settings that count for him', async ({ page }) => {
  await openSkirmish(page);
  await page.getByTestId('deploy-squad-fr-escouade-1914').click();
  await clickMap(page, 12.5, 40);
  await expect
    .poll(async () => squadNamed(await analyzed(page), 'Escouade 1')?.units.length)
    .toBe(15);
  const squad = squadNamed(await analyzed(page), 'Escouade 1')!;
  const leader = squad.group.leader!;
  const rifleman = squad.units.find((u) => u.id !== leader)!.id;
  const select = (id: number) =>
    page
      .getByTestId('faction-0')
      .getByRole('button', { name: new RegExp(`#${id}\\b`) })
      .click();
  await page.getByTestId('faction-doctrine-button-0').click();
  await openDoctrineSection(page, 'formation', 'faction-');
  await page.getByTestId('faction-initiative').selectOption('low');

  // He keeps with his leader, in the squad's formation; only the leader has a mission.
  await select(rifleman);
  await openDoctrineSection(page, 'formation');
  await expect(page.getByTestId('mission-from-leader')).toBeVisible();
  await expect(page.getByTestId('mission')).toHaveCount(0);
  await expect(page.getByTestId('formation-from-squad')).toBeVisible();
  await expect(page.getByTestId('formation')).toHaveCount(0);
  await expect(page.getByTestId('deployment-inertia')).toHaveCount(0);
  await expect(page.getByTestId('initiative')).toHaveValue('low');
  await select(leader);
  await expect(page.getByTestId('mission')).toBeVisible();
  await expect(page.getByTestId('deployment-inertia')).toBeVisible();

  // The fall-back slider goes from never straight to the lowest line that has an effect.
  const doctrine = async () =>
    (await analyzed(page))?.units.find((u) => u.id === leader)?.doctrine.fallbackHp;
  await page.getByTestId('fallback-hp').press('Home');
  await expect.poll(doctrine).toBe(0);
  await expect(page.getByTestId('field-fallbackHp')).toContainText('Never');
  await page.getByTestId('fallback-hp').press('ArrowRight');
  await expect.poll(doctrine).toBe(16);

  // Whether he bandages others is set apart from his own wounds.
  await openDoctrineSection(page, 'supplies');
  await page.getByTestId('field-medical').locator('summary').click();
  await page.getByTestId('medical-policy').selectOption('never');
  await expect(page.getByTestId('medical-aid')).toBeChecked();
  await page.getByTestId('medical-aid').uncheck();
  await expect
    .poll(async () => (await analyzed(page))?.units.find((u) => u.id === leader)?.doctrine.medical)
    .toMatchObject({ policy: 'never', aidComrades: false });
});
