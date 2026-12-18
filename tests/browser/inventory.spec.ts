// Soldier inventory over the real Worker/WASM path: ammunition use, pause and reset, and grenade
// doctrine through a custom Map Maker loadout.

import { test, expect } from '@playwright/test';
import {
  expectNoFramesWhilePaused,
  type InspectedState,
  inspectedState,
  latestFrame,
  observeWorkers,
  openDoctrineSection,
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
      .poll(async () => (await latestFrame(page))?.units[0].shotsFired, { timeout: 10_000 })
      .toBeGreaterThan(0);
    await page.getByTestId('pause-battle').click();
    await expect(page.getByTestId('battle-status')).toHaveText('PAUSED');
    await page
      .getByTestId('faction-0')
      .getByRole('button', { name: /Infantry #1/ })
      .click();
    // Selecting him asks the Worker for his inventory and inspection; pausing published the
    // current frame, so all three describe the same tick.
    await expect.poll(() => inspectedState(page, 1)).not.toBeNull();
    const paused = await latestFrame(page);
    const { inventory, inspection } = (await inspectedState(page, 1))!;
    const unit = paused!.units[0];
    const carriedAmmo =
      inventory.entries.find((entry) => entry.itemId === 'rifle-ammo')?.quantity ?? 0;
    const loadedAmmo = inspection.weapon?.magazineLoaded ?? 0;
    expect(carriedAmmo + loadedAmmo).toBe(60 - unit.shotsFired);
    expect(inventory.uses.find((use) => use.itemId === 'rifle-ammo')?.count).toBe(unit.shotsFired);
    expect(inventory.weightGrams).toBe(9340 - 12 * (60 - carriedAmmo));
    expect(inventory.stowedVolumeMl).toBe(6200 - 15 * (60 - carriedAmmo));
    expect(inventory.leftHand).toBe(inventory.rightHand);
    expect(inventory.entries.find((entry) => entry.id === inventory.leftHand)).toMatchObject({
      itemId: 'rifle',
      quantity: 1,
    });
    // Real-time combat drain (INVENTORY.md): food 0.00145/s, water 0.0029/s.
    expect(inspection.sustainment!.nutrition).toBeCloseTo(100 - paused!.elapsed * 0.00145, 6);
    expect(inspection.sustainment!.hydration).toBeCloseTo(100 - paused!.elapsed * 0.0029, 6);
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
    expect(await latestFrame(page)).toEqual(paused);
    await page.getByTestId('reset-battle').click();
    await page
      .getByTestId('faction-0')
      .getByRole('button', { name: /Infantry #1/ })
      .click();
    await expect(page.getByTestId('inventory-load')).toContainText('9.34 / 20.00 kg');
    await expect(page.getByTestId('inventory-items')).toContainText('Rifle rounds: 60');
    // He stays selected when the battle starts, so the Worker inspects him from its first frames.
    await page.getByTestId('start-battle').click();
    // The first frame of the new battle that carries his inspection, with his inventory by then.
    // He walks about 36 m before his first shot, so it comes well before then.
    await expect.poll(() => inspectedState(page, 1, { battleId: 3 })).not.toBeNull();
    const reset = (await inspectedState(page, 1, { battleId: 3 }))!;
    expect(reset.frame.units[0].shotsFired).toBe(0);
    // Battle start fills the 8-round tube from carried ammunition (9,340 - 96 g, 6,200 - 120 mL).
    expect(reset.inventory).toMatchObject({ weightGrams: 9244, stowedVolumeMl: 6080 });
    expect(reset.inspection.weapon).toMatchObject({ magazineLoaded: 8, magazineCapacity: 8 });
    expect(reset.inventory.uses.every((use) => use.count === 0)).toBe(true);
    // Sustainment drains from the new battle's start, not from where the old battle left it.
    expect(reset.inspection.sustainment!.nutrition).toBeCloseTo(
      100 - reset.frame.elapsed * 0.00145,
      6,
    );
    expect(reset.inspection.sustainment!.hydration).toBeCloseTo(
      100 - reset.frame.elapsed * 0.0029,
      6,
    );
    expect(reset.inspection.sustainment!.needsFactor).toBe(1);
  },
);

test('grenade doctrine and cluster threshold change the first real Worker attack via custom Map Maker loadout', async ({
  page,
}) => {
  // Generic infantry carries no grenades by default; verify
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
      schemaVersion: 9,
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
  await openDoctrineSection(page, 'supplies');
  await page.getByTestId('selected-unit').getByText('Grenades', { exact: true }).click();
  await page.getByTestId('grenade-policy').selectOption('never');

  /**
   * Soldier 2's shots and inventory at the first frame of `battleId` that shows his opening
   * attack: a rifle shot or a grenade thrown. He lines up before either (ADR 0026), so the tick
   * varies with the attack; reading the first such frame keeps any later attack out of it.
   */
  const openingAttack = (battleId: number) =>
    page.evaluate((battleId) => {
      let inventory: InspectedState['inventory'] | null = null;
      for (const m of window.observedWorkers.at(-1)!.received) {
        if (!('battleId' in m) || m.battleId !== battleId) continue;
        if (m.type === 'unitInventory' && m.update.unitId === 2) inventory = m.update.inventory;
        if (m.type !== 'compactSnapshot') continue;
        if (m.inspectedInventory?.unitId === 2) inventory = m.inspectedInventory.inventory;
        const unit = window.decodeFrame(m)!.units.find((u) => u.id === 2);
        if (!unit || !inventory) continue;
        const grenades =
          inventory.entries.find((entry) => entry.itemId === 'frag-grenade')?.quantity ?? 0;
        if (unit.shotsFired > 0 || grenades < 2) return { shotsFired: unit.shotsFired, inventory };
      }
      return null;
    }, battleId);
  async function firstAttack(battleId: number) {
    // He was selected in setup and stays selected, so every frame carries his inspection.
    await page.getByTestId('start-battle').click();
    await expect.poll(() => openingAttack(battleId), { timeout: 10_000 }).not.toBeNull();
    await page.getByTestId('pause-battle').click();
    await expect(page.getByTestId('battle-status')).toHaveText('PAUSED');
    return (await openingAttack(battleId))!;
  }
  const never = await firstAttack(1);
  expect(never!.inventory.entries.find((entry) => entry.itemId === 'frag-grenade')?.quantity).toBe(
    2,
  );
  expect(never!.shotsFired).toBe(1);
  await page.getByTestId('reset-battle').click();
  await selectThrower();
  await openDoctrineSection(page, 'supplies');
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
  await openDoctrineSection(page, 'supplies');
  await page.getByTestId('selected-unit').getByText('Grenades', { exact: true }).click();
  await page.getByTestId('grenade-enemies').fill('2');
  await page.getByTestId('grenade-distance').focus();
  const two = await firstAttack(5);
  expect(two!.inventory.entries.find((entry) => entry.itemId === 'frag-grenade')?.quantity).toBe(1);
  expect(two!.shotsFired).toBe(0);
  expect(two!.inventory.leftHand).toBe(two!.inventory.rightHand);
});
