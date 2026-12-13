// UI_IMPROVEMENTS U2 over the real Worker/WASM path: `mm:ss` battle clocks in Skirmish and
// Officer Mode, the structured live soldier inspector (meters, badges, posture, rifle-pit work),
// and the clickable heavy-MG inspector in La Ferté Ridge, All-seeing and under fog of war.
import { expect, test, type Page } from '@playwright/test';
import { clickMap, inspectedState, latestFrame, observeWorkers, openSkirmish } from './helpers';
import { fixture, importFile, openMaker } from './library-helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

async function startLaFerte(page: Page) {
  await openSkirmish(page);
  await page.getByTestId('map-preset').selectOption('scenario:la-ferte-1914');
  await expect(page.getByTestId('start-battle')).toBeEnabled();
  await page.getByTestId('start-battle').click();
  await expect.poll(async () => (await latestFrame(page))?.emplacedWeapons.length).toBe(3);
}

test('battle clocks read mm:ss against the time limit in Skirmish and Officer Mode', async ({
  page,
}) => {
  await startLaFerte(page);
  const clock = page.getByTestId('battle-clock');
  await expect(clock).toContainText(/LIVE VIEW \/ \d{2}:\d{2} \/\s+(\d{2}:\d{2}|NO LIMIT)/);
  await expect(clock).toContainText(/LIVE VIEW \/ 00:0[1-9]/, { timeout: 15_000 });
  await expect(clock).not.toContainText(/\d\.\ds/);

  await page.goto('/');
  await page.getByTestId('open-officer-mode').click();
  await page.getByTestId('start-battle').click();
  const officerClock = page.getByTestId('officer-clock');
  await expect(officerClock).toHaveText(/^\d{2}:\d{2} \/ (\d{2}:\d{2}|NO LIMIT)$/);
  await expect(officerClock).toHaveText(/^00:0[1-9]/, { timeout: 15_000 });
});

test('the live soldier inspector shows his meters, badges, posture and ground', async ({
  page,
}) => {
  await startLaFerte(page);
  await page.getByTestId('pause-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('PAUSED');
  // A large 1914 roster starts the battle collapsed (U3).
  await page.getByTestId('roster-toggle-all-0').click();

  const row = page
    .getByTestId('faction-0')
    .locator('.roster-squad:not(.unassigned) .roster-unit')
    .nth(1);
  await row.click();
  const id = Number((await row.textContent())?.match(/#(\d+)/)?.[1]);
  await expect.poll(async () => (await inspectedState(page, id)) !== null).toBe(true);
  const { inspection } = (await inspectedState(page, id))!;

  await expect(page.getByTestId('unit-behavior')).toContainText('Status:');
  await expect(page.getByTestId('unit-squad')).not.toBeEmpty();
  await expect(page.getByTestId('unit-injury')).toHaveText(/Healthy|Walking wounded|WIA|KIA/);
  await expect(page.getByTestId('unit-posture')).toContainText(
    /Standing|Kneeling|Crouched|Ducked|Prone/,
  );
  await expect(page.getByTestId('unit-terrain')).toContainText(/ · -?\d+(\.\d)? m · ×\d\.\d\d/);

  // Each meter's bar carries the Worker's own reading, and its text says the same in words.
  const morale = inspection.morale!;
  const meter = (testid: string) => page.getByTestId(testid).getByRole('meter');
  await expect(meter('unit-morale')).toHaveAttribute(
    'aria-valuenow',
    `${Math.round(morale.morale)}`,
  );
  await expect(meter('unit-suppression')).toHaveAttribute(
    'aria-valuenow',
    `${Math.round(morale.suppression)}`,
  );
  await expect(meter('unit-exertion')).toHaveAttribute(
    'aria-valuenow',
    `${Math.round(morale.exertion)}`,
  );
  await expect(page.getByTestId('unit-morale')).toContainText(
    new RegExp(
      `Morale: (Steady|Shaken|Pinned down|Broken|Surrendered) · ${Math.round(morale.morale)}`,
    ),
  );
  await expect(page.getByTestId('unit-vitals')).toContainText(
    `Condition: ${Math.max(1, Math.round(inspection.vitals!.condition))}%`,
  );
});

test('clicking a heavy MG opens its live status; its crew list inspects the gunner', async ({
  page,
}) => {
  await startLaFerte(page);
  await page.getByTestId('pause-battle').click();
  const frame = (await latestFrame(page))!;
  const french = frame.emplacedWeapons.find((m) => m.faction === 0)!;
  const german = frame.emplacedWeapons.find((m) => m.faction === 1)!;

  for (const [gun, name, feed] of [
    [french, 'St-Étienne', 24],
    [german, 'MG 08', 250],
  ] as const) {
    await clickMap(page, gun.position.x, gun.position.y);
    const card = page.getByTestId('live-gun-status');
    await expect(card).toContainText(name);
    await expect(page.getByTestId('gun-state')).toHaveText('Emplaced');
    await expect(page.getByTestId('gun-ammo')).toContainText(
      new RegExp(`${gun.loadedRounds} / ${feed} loaded · ${gun.reserveRounds} in reserve`),
    );
    await expect(page.getByTestId('gun-heat').getByRole('meter')).toBeVisible();
    await expect(page.getByTestId('gun-internals-hidden')).toHaveCount(0);
    await expect(page.getByTestId('gun-crew-list')).toContainText(`Crew (${gun.crewIds.length})`);
  }

  // The roster lists the guns each side holds during the battle too.
  await page.getByTestId(`roster-gun-${french.id}`).click();
  await expect(page.getByTestId('live-gun-status')).toContainText('St-Étienne');
  const gunner = french.gunnerId!;
  await expect(page.getByTestId('gun-crew-list')).toContainText('Gunner');
  await page.getByTestId(`gun-crew-${gunner}`).click();
  await expect(page.getByTestId('live-gun-status')).toHaveCount(0);
  await expect(page.getByTestId('unit-terrain-status')).toContainText(`#${gunner}`);
});

test('under fog of war a spotted enemy MG hides its rounds and heat', async ({ page }) => {
  test.setTimeout(90_000);
  await startLaFerte(page);
  await page.getByTestId('speed-4').click();
  await page.getByTestId('viewer-select').selectOption('faction:0');

  // Pause once the French see a German gun. A gun may be seen only for a moment, so if the paused
  // frame no longer holds it, resume and wait for the next sighting.
  const germanGun = async () =>
    (await latestFrame(page))?.emplacedWeapons.find((m) => m.faction === 1) ?? null;
  const spotted: { at: { x: number; y: number } | null } = { at: null };
  await expect(async () => {
    if ((await page.getByTestId('battle-status').textContent())?.includes('PAUSED')) {
      await page.getByTestId('resume-battle').click();
    }
    await expect.poll(germanGun, { timeout: 30_000 }).not.toBeNull();
    await page.getByTestId('pause-battle').click();
    await expect(page.getByTestId('battle-status')).toHaveText('PAUSED');
    const gun = await germanGun();
    expect(gun).not.toBeNull();
    // Fog of war masks its internals in the French frame.
    expect([gun!.loadedRounds, gun!.reserveRounds, gun!.heat]).toEqual([null, null, null]);
    spotted.at = gun!.position;
  }).toPass({ timeout: 75_000 });

  await clickMap(page, spotted.at!.x, spotted.at!.y);
  await expect(page.getByTestId('live-gun-status')).toContainText('MG 08');
  await expect(page.getByTestId('gun-state')).toBeVisible();
  await expect(page.getByTestId('gun-internals-hidden')).toHaveText(
    'Internal status hidden by fog of war.',
  );
  await expect(page.getByTestId('gun-ammo')).toHaveCount(0);
  await expect(page.getByTestId('gun-heat')).toHaveCount(0);
});

test('the live soldier inspector shows a holding rifleman digging in', async ({ page }) => {
  // A French rifleman (who carries an entrenching tool) holds on open ground; the German is
  // sealed behind a wall, so nothing interrupts the work (ADR 0031 §5).
  const doc = fixture('Digging in');
  doc.scenario.map = {
    width: 40,
    height: 20,
    surfaces: Array(800).fill('open'),
    elevations: Array(41 * 21).fill(0),
    obstacles: [{ x: 20, y: 0, width: 1, height: 20, heightMetres: 3 }],
    patrol: [{ x: 10.5, y: 10.5 }],
  };
  doc.scenario.units = [
    { faction: 0, definitionId: 'fr-infantry-1914', x: 5.5 },
    { faction: 1, definitionId: 'de-infantry-1914', x: 35.5 },
  ].map(({ faction, definitionId, x }) => ({
    id: faction + 1,
    faction,
    definitionId,
    position: { x, y: 10.5 },
    doctrine: { mission: 'hold' },
  }));
  await openMaker(page);
  await importFile(page, doc);
  await page.getByRole('button', { name: 'Test battle', exact: true }).click();
  await page.getByTestId('faction-0').locator('.roster-unit').first().click();
  await page.getByTestId('start-battle').click();
  await page.getByTestId('speed-4').click();

  const work = page.getByTestId('unit-fieldwork');
  await expect(work).toContainText('WorkDigging in', { timeout: 15_000 });
  const share = async () => Number((await work.locator('.tag').textContent())?.match(/\d+/)?.[0]);
  const first = await share();
  await expect.poll(share, { timeout: 15_000 }).toBeGreaterThan(first);
  const state = await inspectedState(page, 1);
  expect(state?.inspection.fieldwork?.task).toBe('digging');
});
