// Skirmish fog of war: shared Seen and Reported contacts and the viewer selector.
import { test, expect } from '@playwright/test';
import { observeWorkers } from './helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

test('grouped contact sharing exposes Seen and Reported contacts in live UI and compact snapshots', async ({
  page,
}) => {
  await page.goto('/');
  await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
  await expect(page.getByText(/Draft can be saved|Ready to test/)).toBeVisible();

  // Build a v4 grouped scenario: #1 sees enemy #3 directly, #2 is behind a full wall within voice range.
  const doc = await page.evaluate(() => {
    const ready = window.observedWorkers.at(-1)!.received.find((m) => m.type === 'ready');
    if (!ready || ready.type !== 'ready') throw new Error('Catalog unavailable');
    const width = 24;
    const height = 14;
    return {
      format: '2nd-hand-combat-scenario',
      schemaVersion: 4,
      name: 'Contact sharing UI test',
      description: 'Verifies Seen vs Reported contact inspection',
      scenario: {
        seed: 7,
        timeLimit: 180,
        factions: ready.catalog.defaultFactions,
        groups: [{ id: 1, name: 'Alpha Section', faction: 0, leader: 1, doctrine: {} }],
        loadouts: [],
        map: {
          width,
          height,
          surfaces: Array(width * height).fill('open'),
          elevations: Array((width + 1) * (height + 1)).fill(0),
          obstacles: [{ x: 8, y: 0, width: 1, height: 14, heightMetres: 2.4 }],
          patrol: [],
        },
        units: [
          {
            id: 1,
            faction: 0,
            definitionId: 'infantry',
            position: { x: 11.5, y: 7.5 },
            group: 1,
            doctrine: { fallbackHp: 0 },
            loadout: { kind: 'inline', entries: [] },
          },
          {
            id: 2,
            faction: 0,
            definitionId: 'infantry',
            position: { x: 4.5, y: 7.5 },
            group: 1,
            doctrine: { fallbackHp: 0 },
            loadout: { kind: 'inline', entries: [] },
          },
          {
            id: 3,
            faction: 1,
            definitionId: 'infantry',
            position: { x: 18.5, y: 7.5 },
            doctrine: { fallbackHp: 0 },
            loadout: { kind: 'inline', entries: [] },
          },
        ],
      },
    };
  });

  await page.locator('input[type=file]').setInputFiles({
    name: 'contact-sharing.json',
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
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('RUNNING');

  // Inspect #1 (direct observer): should report Enemy #3 as Seen.
  await page
    .getByTestId('faction-0')
    .getByRole('button', { name: /Infantry #1/ })
    .click();
  await expect(page.getByTestId('contact-source-3')).toHaveText('Seen', { timeout: 10_000 });

  // Inspect #2 (behind wall, within voice range of #1): should receive Reported (1 hop, ±1.5 m).
  await page
    .getByTestId('faction-0')
    .getByRole('button', { name: /Infantry #2/ })
    .click();
  await expect(page.getByTestId('contact-source-3')).toHaveText('Reported (1 hop, ±1.5 m)', {
    timeout: 10_000,
  });
  await expect(page.getByTestId('contact-3')).toContainText('s ago');

  // Verify compact snapshot mode also delivers inspectedContacts for #2 through the real Worker.
  const compactContacts = await page.evaluate(async (scenario) => {
    const { worker } = window.observedWorkers.at(-1)!;
    const battleId = 400;
    return await new Promise<
      { enemyId: number; source: string; hops: number; errorRadius: number }[]
    >((resolve, reject) => {
      const timeout = setTimeout(
        () => reject(new Error('Compact contact inspection timed out')),
        12_000,
      );
      function onMessage(event: MessageEvent) {
        const msg = event.data;
        if (msg.battleId !== battleId) return;
        if (msg.type === 'error') {
          clearTimeout(timeout);
          worker.removeEventListener('message', onMessage);
          reject(new Error(msg.message));
          return;
        }
        if (msg.type === 'compactSnapshot' && msg.inspectedContacts?.unitId === 2) {
          const reported = msg.inspectedContacts.contacts.filter(
            (c: { source: string }) => c.source === 'reported',
          );
          if (reported.length > 0) {
            clearTimeout(timeout);
            worker.removeEventListener('message', onMessage);
            worker.postMessage({ type: 'reset', battleId: battleId + 1 });
            resolve(reported);
          }
        }
      }
      worker.addEventListener('message', onMessage);
      worker.postMessage({ type: 'start', battleId, scenario, compact: true });
      worker.postMessage({ type: 'inspect', battleId, unitId: 2 });
    });
  }, doc.scenario);

  expect(compactContacts).toEqual(
    expect.arrayContaining([
      expect.objectContaining({
        enemyId: 3,
        source: 'reported',
        hops: 1,
        errorRadius: 1.5,
      }),
    ]),
  );
});

test(
  'fog-of-war viewer hides unseen enemy from faction snapshot and field and shows it in All-seeing',
  { tag: '@smoke' },
  async ({ page }) => {
    await page.goto('/');
    await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
    await expect(page.getByText(/Draft can be saved|Ready to test/)).toBeVisible();

    // Wall at x=10 splits the map:
    // - #1 (North, Group 1 "Alpha") at (4.5, 10.5): behind wall, sees NO enemies.
    // - #2 (North, Group 2 "Beta") at (13.5, 4.5): east of wall, sees #3 at (19.5, 4.5), NOT #4 behind south wall.
    // - #3 (South) at (19.5, 4.5): visible to #2 (Beta), hidden from #1 (Alpha).
    // - #4 (South) at (19.5, 11.5): behind horizontal wall at y=8, hidden from ALL North units!
    const doc = await page.evaluate(() => {
      const ready = window.observedWorkers.at(-1)!.received.find((m) => m.type === 'ready');
      if (!ready || ready.type !== 'ready') throw new Error('Catalog unavailable');
      const width = 26;
      const height = 16;
      return {
        format: '2nd-hand-combat-scenario',
        schemaVersion: 4,
        name: 'Fog of war E2E',
        description: 'Verifies faction/group fog of war and All-seeing toggle',
        scenario: {
          seed: 9,
          timeLimit: 180,
          factions: ready.catalog.defaultFactions,
          groups: [
            { id: 1, name: 'Alpha', faction: 0, leader: 1, doctrine: {} },
            { id: 2, name: 'Beta', faction: 0, leader: 2, doctrine: {} },
          ],
          loadouts: [],
          map: {
            width,
            height,
            surfaces: Array(width * height).fill('open'),
            elevations: Array((width + 1) * (height + 1)).fill(0),
            obstacles: [
              { x: 10, y: 0, width: 1, height: 16, heightMetres: 2.4 },
              { x: 11, y: 8, width: 15, height: 1, heightMetres: 2.4 },
            ],
            patrol: [],
          },
          units: [
            {
              id: 1,
              faction: 0,
              definitionId: 'infantry',
              position: { x: 4.5, y: 10.5 },
              group: 1,
              doctrine: { fallbackHp: 0 },
              loadout: { kind: 'inline', entries: [] },
            },
            {
              id: 2,
              faction: 0,
              definitionId: 'infantry',
              position: { x: 13.5, y: 4.5 },
              group: 2,
              doctrine: { fallbackHp: 0 },
              loadout: { kind: 'inline', entries: [] },
            },
            {
              id: 3,
              faction: 1,
              definitionId: 'infantry',
              position: { x: 19.5, y: 4.5 },
              doctrine: { fallbackHp: 0 },
              loadout: { kind: 'inline', entries: [] },
            },
            {
              id: 4,
              faction: 1,
              definitionId: 'infantry',
              position: { x: 19.5, y: 11.5 },
              doctrine: { fallbackHp: 0 },
              loadout: { kind: 'inline', entries: [] },
            },
          ],
        },
      };
    });

    await page.locator('input[type=file]').setInputFiles({
      name: 'fog-of-war.json',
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
    await page.getByTestId('start-battle').click();
    await expect(page.getByTestId('battle-status')).toHaveText('RUNNING');

    const battlefield = page.getByTestId('battlefield');
    const latestSnapshotIds = () =>
      page.evaluate(() => {
        const snaps = window.observedWorkers.at(-1)!.received.filter((m) => m.type === 'snapshot');
        const last = snaps.at(-1);
        return last && last.type === 'snapshot' ? last.snapshot.units.map((u) => u.id) : [];
      });

    // Wait for perception to run (tick >= 1) in default All-seeing mode: all 4 units present.
    await expect.poll(latestSnapshotIds, { timeout: 10_000 }).toEqual([1, 2, 3, 4]);
    await expect(battlefield).toHaveAttribute('data-rendered-unit-ids', '1,2,3,4');

    // Switch mid-battle to Faction 0 (North): hidden enemy #4 behind the wall must vanish from BOTH
    // the Worker snapshot payload AND the rendered battlefield, while seen enemy #3 remains.
    await page.getByTestId('viewer-select').selectOption('faction:0');
    await expect.poll(latestSnapshotIds, { timeout: 10_000 }).toEqual([1, 2, 3]);
    await expect(battlefield).toHaveAttribute('data-rendered-unit-ids', '1,2,3');
    await expect(page.getByTestId('faction-1')).toContainText('Not spotted');

    // Switch mid-battle to Group 1 (Alpha, behind wall): BOTH enemies #3 and #4 vanish!
    await page.getByTestId('viewer-select').selectOption('group:1');
    await expect.poll(latestSnapshotIds, { timeout: 10_000 }).toEqual([1, 2]);
    await expect(battlefield).toHaveAttribute('data-rendered-unit-ids', '1,2');

    // Switch back to All-seeing: hidden enemies #3 and #4 immediately reappear on snapshot and field.
    await page.getByTestId('viewer-select').selectOption('all');
    await expect.poll(latestSnapshotIds, { timeout: 10_000 }).toEqual([1, 2, 3, 4]);
    await expect(battlefield).toHaveAttribute('data-rendered-unit-ids', '1,2,3,4');
  },
);
