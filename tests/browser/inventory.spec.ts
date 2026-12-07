import { test, expect } from '@playwright/test';
import {
  expectNoFramesWhilePaused,
  latestSnapshot,
  observeWorkers,
  openSkirmish,
  place,
} from './helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

test(
  'real Worker inventory consumes ammunition, freezes on pause and restores on reset',
  { tag: '@smoke' },
  async ({ page }, info) => {
    await openSkirmish(page);
    await place(page, 0, 3.5, 2.5);
    await expect(page.getByTestId('inventory-load')).toContainText('9.34 / 20.00 kg');
    await expect(page.getByTestId('inventory-load')).toContainText('6.20 / 15.00 L');
    await expect(page.getByTestId('inventory-hands')).toContainText('Left hand: Rifle');
    await expect(page.getByTestId('inventory-hands')).toContainText('Right hand: Rifle');
    await page.getByTestId('fallback-hp').fill('0');
    // Place enemy at 40 m with a short engagement distance so unit 0 fires cleanly without dying before pause.
    await place(page, 1, 43.5, 2.5);
    await page.getByTestId('engagement-distance').fill('4');
    await page.getByTestId('fallback-hp').fill('0');
    await page.getByTestId('start-battle').click();
    await expect
      .poll(async () => (await latestSnapshot(page))?.units[0].shotsFired, { timeout: 10_000 })
      .toBeGreaterThan(0);
    await page.getByTestId('pause-battle').click();
    await expect(page.getByTestId('battle-status')).toHaveText('PAUSED');
    await page
      .getByTestId('faction-0')
      .getByRole('button', { name: /Infantry #1/ })
      .click();
    const paused = await latestSnapshot(page);
    const unit = paused!.units[0];
    const carriedAmmo =
      unit.inventory.entries.find((entry) => entry.itemId === 'rifle-ammo')?.quantity ?? 0;
    const loadedAmmo = unit.weapon?.magazineLoaded ?? 0;
    expect(carriedAmmo + loadedAmmo).toBe(60 - unit.shotsFired);
    expect(unit.inventory.uses.find((use) => use.itemId === 'rifle-ammo')?.count).toBe(
      unit.shotsFired,
    );
    expect(unit.inventory.weightGrams).toBe(9340 - 12 * (60 - carriedAmmo));
    expect(unit.inventory.stowedVolumeMl).toBe(6200 - 15 * (60 - carriedAmmo));
    expect(unit.inventory.leftHand).toBe(unit.inventory.rightHand);
    expect(
      unit.inventory.entries.find((entry) => entry.id === unit.inventory.leftHand),
    ).toMatchObject({ itemId: 'rifle', quantity: 1 });
    expect(unit.sustainment.nutrition).toBeCloseTo(100 - paused!.elapsed * 0.5, 6);
    expect(unit.sustainment.hydration).toBeCloseTo(100 - paused!.elapsed, 6);
    await expect(page.getByTestId('inventory-items')).toContainText(`Rifle rounds: ${carriedAmmo}`);
    await expect(page.getByTestId('unit-weapon-status')).toContainText(
      `Magazine: ${loadedAmmo} / 8`,
    );
    await expect(page.getByTestId('inventory-needs')).toContainText('Combined mobility');
    for (const width of [1440, 900]) {
      await page.setViewportSize({ width, height: 1000 });
      await expect
        .poll(() => page.evaluate(() => document.documentElement.scrollWidth <= innerWidth))
        .toBe(true);
      await page.screenshot({ path: info.outputPath(`inventory-${width}.png`), fullPage: true });
    }
    await expectNoFramesWhilePaused(page);
    expect(await latestSnapshot(page)).toEqual(paused);
    await page.getByTestId('reset-battle').click();
    await page
      .getByTestId('faction-0')
      .getByRole('button', { name: /Infantry #1/ })
      .click();
    await expect(page.getByTestId('inventory-load')).toContainText('9.34 / 20.00 kg');
    await expect(page.getByTestId('inventory-items')).toContainText('Rifle rounds: 60');
    await page.getByTestId('start-battle').click();
    await expect
      .poll(() =>
        page.evaluate(() =>
          window.observedWorkers
            .at(-1)!
            .received.some(
              (message) =>
                message.type === 'snapshot' &&
                message.battleId === 3 &&
                message.snapshot.tick === 0,
            ),
        ),
      )
      .toBe(true);
    const reset = await page.evaluate(() => {
      const message = window.observedWorkers
        .at(-1)!
        .received.find(
          (message) =>
            message.type === 'snapshot' && message.battleId === 3 && message.snapshot.tick === 0,
        );
      return message?.type === 'snapshot' ? message.snapshot.units[0] : null;
    });
    // Battle start fills the 8-round tube from carried ammunition (9,340 - 96 g, 6,200 - 120 mL).
    expect(reset!.inventory).toMatchObject({ weightGrams: 9244, stowedVolumeMl: 6080 });
    expect(reset!.weapon).toMatchObject({ magazineLoaded: 8, magazineCapacity: 8 });
    expect(reset!.inventory.uses.every((use) => use.count === 0)).toBe(true);
    expect(reset!.sustainment).toMatchObject({ nutrition: 100, hydration: 100, needsFactor: 1 });
  },
);

test('grenade doctrine and cluster threshold change the first real Worker attack via custom Map Maker loadout', async ({
  page,
}) => {
  // Generic infantry carries no grenades by default (Sprint E Phase 21a, decision E9); verify
  // grenade doctrine remains fully usable through Map Maker custom loadouts and real Worker runs.
  await page.goto('/');
  await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
  await expect(page.getByText(/Draft can be saved|Ready to test/)).toBeVisible();

  const doc = await page.evaluate(() => {
    const ready = window.observedWorkers.at(-1)!.received.find((m) => m.type === 'ready');
    if (!ready || ready.type !== 'ready') throw new Error('Catalog unavailable');
    const training = ready.catalog.maps.find((m) => m.id === 'training')!;
    const grenadierLoadout = {
      name: 'Grenadier',
      entries: [
        { itemId: 'rifle', quantity: 1 },
        { itemId: 'rifle-ammo', quantity: 60 },
        { itemId: 'bayonet', quantity: 1 },
        { itemId: 'frag-grenade', quantity: 2 },
        { itemId: 'entrenching-tool', quantity: 1 },
        { itemId: 'medical-supply', quantity: 2 },
        { itemId: 'ration', quantity: 2 },
        { itemId: 'water', quantity: 2 },
      ],
    };
    return {
      format: '2nd-hand-combat-scenario',
      schemaVersion: 5,
      name: 'Grenade custom loadout E2E',
      description: 'Verifies grenade doctrine and cluster threshold via custom scenario loadout',
      scenario: {
        seed: 1,
        timeLimit: 600,
        factions: ready.catalog.defaultFactions,
        groups: [],
        loadouts: [grenadierLoadout],
        map: training.map,
        // Place thrower as #2 (stagger tick 6) between targets #1 (tick 13) and #3 (tick 19)
        // so the thrower always resolves the opening attack first; keep a distant North reserve #4
        // behind the central wall so #2 dying at 1.0 s does not finish the battle before pause.
        units: [
          {
            id: 1,
            faction: 1,
            definitionId: 'infantry',
            position: { x: 7.5, y: 2.5 },
            doctrine: {},
          },
          {
            id: 2,
            faction: 0,
            definitionId: 'infantry',
            position: { x: 3.5, y: 2.5 },
            doctrine: { fallbackHp: 0 },
            loadout: { kind: 'named', name: 'Grenadier' },
          },
          {
            id: 3,
            faction: 1,
            definitionId: 'infantry',
            position: { x: 7.5, y: 3.5 },
            doctrine: {},
          },
          {
            id: 4,
            faction: 0,
            definitionId: 'infantry',
            position: { x: 110.5, y: 50.5 },
            doctrine: {},
          },
        ],
      },
    };
  });

  await page.locator('input[type=file]').setInputFiles({
    name: 'grenade-custom-loadout.json',
    mimeType: 'application/json',
    buffer: Buffer.from(JSON.stringify(doc)),
  });
  await expect(async () => {
    const guard = page.getByRole('dialog', { name: 'Unsaved changes' });
    if (await guard.isVisible())
      await guard.getByRole('button', { name: 'Discard', exact: true }).click();
    await expect(page.getByLabel('Name', { exact: true })).toHaveValue(doc.name);
  }).toPass({ timeout: 10_000 });
  await expect(page.getByRole('button', { name: 'Test battle', exact: true })).toBeEnabled();
  await page.getByRole('button', { name: 'Test battle', exact: true }).click();

  const selectThrower = () =>
    page
      .getByTestId('faction-0')
      .getByRole('button', { name: /Infantry #2/ })
      .click();
  await selectThrower();
  await page.getByTestId('selected-unit').getByText('Grenades', { exact: true }).click();
  await page.getByTestId('grenade-policy').selectOption('never');

  async function firstAttack(battleId: number) {
    await page.getByTestId('start-battle').click();
    await expect
      .poll(
        () =>
          page.evaluate(
            (id) =>
              window.observedWorkers
                .at(-1)!
                .received.some(
                  (message) =>
                    message.type === 'snapshot' &&
                    message.battleId === id &&
                    message.snapshot.tick >= 8,
                ),
            battleId,
          ),
        { timeout: 10_000 },
      )
      .toBe(true);
    await page.getByTestId('pause-battle').click();
    await expect(page.getByTestId('battle-status')).toHaveText('PAUSED');
    return page.evaluate((id) => {
      const message = window.observedWorkers
        .at(-1)!
        .received.find(
          (message) =>
            message.type === 'snapshot' && message.battleId === id && message.snapshot.tick >= 8,
        );
      return message?.type === 'snapshot'
        ? (message.snapshot.units.find((u) => u.id === 2) ?? null)
        : null;
    }, battleId);
  }
  const never = await firstAttack(1);
  expect(never!.inventory.entries.find((entry) => entry.itemId === 'frag-grenade')?.quantity).toBe(
    2,
  );
  expect(never!.shotsFired).toBe(1);
  await page.getByTestId('reset-battle').click();
  await selectThrower();
  await page.getByTestId('selected-unit').getByText('Grenades', { exact: true }).click();
  await page.getByTestId('grenade-policy').selectOption('clusters');
  await page.getByTestId('grenade-enemies').fill('3');
  await page.getByTestId('grenade-distance').focus();
  const three = await firstAttack(3);
  expect(three!.inventory.entries.find((entry) => entry.itemId === 'frag-grenade')?.quantity).toBe(
    2,
  );
  expect(three!.shotsFired).toBe(1);
  await page.getByTestId('reset-battle').click();
  await selectThrower();
  await page.getByTestId('selected-unit').getByText('Grenades', { exact: true }).click();
  await page.getByTestId('grenade-enemies').fill('2');
  await page.getByTestId('grenade-distance').focus();
  const two = await firstAttack(5);
  expect(two!.inventory.entries.find((entry) => entry.itemId === 'frag-grenade')?.quantity).toBe(1);
  expect(two!.shotsFired).toBe(0);
  expect(two!.inventory.leftHand).toBe(two!.inventory.rightHand);
});
