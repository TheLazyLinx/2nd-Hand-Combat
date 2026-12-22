// The Officer Mode briefing map (#136): it keeps to the player's own side unless the player allows
// the All-seeing viewer, and the map label says which. Real Worker/WASM path.
import { expect, test, type Page } from '@playwright/test';
import { withoutEnemyDeployment } from '../../apps/web/src/lib/officer-setup';
import type { Scenario } from '../../apps/web/src/lib/types';
import { observeWorkers } from './helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

/** Every soldier's id in a built-in scenario, by faction, from the Worker's own catalog. */
function unitIds(page: Page, scenarioId: string): Promise<Record<number, number[]>> {
  return page.evaluate((id) => {
    const ready = window.observedWorkers.at(-1)!.received.find((m) => m.type === 'ready');
    if (ready?.type !== 'ready') throw new Error('Catalog unavailable');
    const { scenario } = ready.catalog.scenarios.find((s) => s.id === id)!;
    const ids: Record<number, number[]> = {};
    for (const u of scenario.units) (ids[u.faction] ??= []).push(u.id);
    return ids;
  }, scenarioId);
}

const sorted = (ids: number[]) => [...ids].sort((a, b) => a - b).join(',');

test('the briefing map shows the enemy only when the All-seeing viewer is allowed', async ({
  page,
}) => {
  await page.goto('/');
  await page.getByTestId('open-officer-mode').click();
  await expect(page.getByTestId('officer-battle-status')).toHaveText('BRIEFING');
  const ids = await unitIds(page, 'bois-le-comte-1914');
  const field = page.getByTestId('battlefield');
  const label = page.getByTestId('officer-pov-label');
  const faction = page.getByTestId('officer-faction-select');
  await faction.selectOption('0');
  await expect(field).toHaveAttribute('data-rendered-unit-ids', sorted(ids[0]));
  await expect(label).toHaveText('COMMANDER POV (FOG OF WAR)');
  await faction.selectOption('1');
  await expect(field).toHaveAttribute('data-rendered-unit-ids', sorted(ids[1]));

  const allow = page.getByTestId('officer-allow-all-seeing');
  await allow.check();
  await expect(field).toHaveAttribute('data-rendered-unit-ids', sorted([...ids[0], ...ids[1]]));
  await expect(label).toHaveText('ALL-SEEING VIEWER');
  await allow.uncheck();
  await expect(field).toHaveAttribute('data-rendered-unit-ids', sorted(ids[1]));

  // The battle itself still has both sides, and a reset hides the enemy again.
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('officer-battle-status')).toHaveText('RUNNING');
  const sent = await page.evaluate(() => {
    const start = window.observedWorkers.at(-1)!.sent.findLast((m) => m.type === 'start');
    return start?.type === 'start' ? start.scenario.units.length : 0;
  });
  expect(sent).toBe(ids[0].length + ids[1].length);
  await page.getByTestId('reset-battle').click();
  await expect(field).toHaveAttribute('data-rendered-unit-ids', sorted(ids[1]));
});

test('the briefing leaves out enemy guns, by side or by crew, and keeps abandoned ones', () => {
  const scenario = {
    officerMode: { playerFaction: 0, allowAllSeeingViewer: false },
    groups: [
      { id: 10, faction: 0 },
      { id: 20, faction: 1 },
    ],
    units: [
      { id: 1, faction: 0 },
      { id: 2, faction: 1 },
    ],
    emplacedWeapons: [
      { id: 1, initialFaction: 0, assignedGroup: 10 },
      { id: 2, initialFaction: 1 },
      { id: 3, assignedGroup: 20 },
      { id: 4 },
    ],
  } as unknown as Scenario;
  const shown = withoutEnemyDeployment(scenario);
  expect(shown.units.map((u) => u.id)).toEqual([1]);
  expect(shown.emplacedWeapons?.map((m) => m.id)).toEqual([1, 4]);
});
