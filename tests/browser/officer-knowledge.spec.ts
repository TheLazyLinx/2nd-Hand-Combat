// What the Officer Mode player is told and what the briefing keeps (#217): unknown contacts and
// morale are never shown as "none" or "steady", squads show how they hold up as seen or reported,
// runners' contact reports stay readable, choosing the chosen squad keeps its plan, a reset brings
// the briefing back as it was, and "Auto" is the soldier the simulation puts in command.
import { expect, test, type Page } from '@playwright/test';
import { COMPACT_LAYOUT } from '../../apps/web/src/generated/sim-types';
import { CompactSnapshotView } from '../../apps/web/src/lib/compact-snapshot';
import { defaultCommanderForFaction } from '../../apps/web/src/lib/officer-setup';
import { contactFade } from '../../apps/web/src/lib/renderer/contacts-layer';
import { squadStatus } from '../../apps/web/src/lib/squad-status';
import type { MoraleStateKind, Scenario } from '../../apps/web/src/lib/types';
import { clickMap, latestFrame, observeWorkers } from './helpers';
import { fixture, importFile, openMaker } from './library-helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

const status = (page: Page) => page.getByTestId('officer-battle-status');

async function openOfficerMode(page: Page) {
  await page.goto('/');
  await page.getByTestId('open-officer-mode').click();
  await expect(status(page)).toHaveText('BRIEFING');
}

async function startPaused(page: Page) {
  await page.getByTestId('start-battle').click();
  await expect(status(page)).toHaveText('RUNNING');
  await page.getByTestId('pause-battle').click();
  await expect(page.locator('[data-testid^="squad-strip-state-"]').first()).toBeVisible();
}

/** A frame of soldiers 1, 2, ... whose own state is withheld, with the morale the viewer is told. */
function withheldFrame(morale: (MoraleStateKind | null)[]): CompactSnapshotView {
  const { unitBytes, offset, flag, moraleStates } = COMPACT_LAYOUT;
  const states: readonly (MoraleStateKind | null)[] = moraleStates;
  const buffer = new ArrayBuffer(unitBytes * morale.length);
  const view = new DataView(buffer);
  morale.forEach((state, i) => {
    view.setUint32(i * unitBytes + offset.id, i + 1, true);
    view.setUint8(i * unitBytes + offset.flags, flag.stateWithheld);
    view.setUint8(i * unitBytes + offset.morale, states.indexOf(state));
  });
  return new CompactSnapshotView(0, 0, morale.length, buffer, null);
}

test('a squad whose morale the viewer is not told never reads as steady', () => {
  const label = (morale: (MoraleStateKind | null)[]) =>
    squadStatus(
      withheldFrame(morale),
      morale.map((_, i) => i + 1),
    ).label;
  expect(label([null, null])).toBe('Morale unknown');
  expect(label(['steady', null])).toBe('Morale unknown');
  expect(label(['shaken', null])).toBe('Shaken');
  expect(label(['steady', 'steady'])).toBe('Steady');
  expect(label(['steady', 'wary'])).toBe('Wary');
});

test('a contact reported to the commander fades over the time he keeps it', () => {
  const told = { source: 'reported', ageSeconds: 45 } as const;
  expect(contactFade(told, true)).toBeCloseTo(0.5);
  expect(contactFade(told, false)).toBeCloseTo(0.18);
  expect(contactFade({ source: 'seen', ageSeconds: 5 }, true)).toBeCloseTo(0.5);
  expect(contactFade({ source: 'reported', ageSeconds: 200 }, true)).toBeCloseTo(0.18);
});

test("another soldier's contacts read as unknown, the commander's own are listed", async ({
  page,
}) => {
  await openOfficerMode(page);
  await startPaused(page);
  await expect(page.getByTestId('officer-battle-status')).toHaveText('PAUSED');
  const states = page.locator('[data-testid^="squad-strip-state-"]');
  await expect(states.filter({ hasText: 'Morale unknown' })).toHaveCount(0);
  const frame = (await latestFrame(page))!;
  const commander = await page.evaluate(() => {
    const sent = window.observedWorkers.at(-1)!.sent.findLast((m) => m.type === 'start');
    return sent?.type === 'start' ? sent.scenario.officerMode!.commanderUnitId! : 0;
  });
  const contacts = page.getByTestId('unit-contacts');
  const own = frame.units.find((u) => u.id === commander)!;
  await clickMap(page, own.position.x, own.position.y);
  await expect(contacts).toContainText(/Known contacts \(\d+\)/);

  const others = frame.units.filter(
    (u) =>
      u.faction === own.faction &&
      frame.units.every(
        (o) =>
          o.id === u.id ||
          Math.hypot(o.position.x - u.position.x, o.position.y - u.position.y) > 1.3,
      ),
  );
  const other = others.find((u) => u.id !== commander)!;
  await clickMap(page, other.position.x, other.position.y);
  await expect(contacts).toContainText('Not known to you');
  await expect(contacts).not.toContainText('No known contacts');
});

test('choosing the squad already chosen keeps the plan drafted for it', async ({ page }) => {
  await openOfficerMode(page);
  await startPaused(page);
  const squads = await page
    .locator('[data-testid^="squad-strip-order-"]')
    .evaluateAll((els) => els.map((el) => el.getAttribute('data-testid')!.split('-').at(-1)!));
  const strip = (id: string) => page.getByTestId(`squad-strip-${id}`);
  await strip(squads[0]).click();
  await page.getByTestId('plan-record-main').click();
  await page.getByTestId('order-move-advance').click();
  await clickMap(page, 140, 128);
  const steps = page.getByTestId('plan-step');
  await expect(steps).toHaveCount(1);

  await strip(squads[0]).click();
  await expect(steps).toHaveCount(1);
  await strip(squads[1]).click();
  await expect(steps).toHaveCount(0);
});

test('after a reset the briefing is as it was before the start', async ({ page }) => {
  await openOfficerMode(page);
  const experience = page.getByTestId('officer-experience-select');
  const authored = await experience.locator('option').first().textContent();
  expect(authored).toBe('As authored (Regular)');
  await experience.selectOption('master');
  await startPaused(page);
  await page.getByTestId('reset-battle').click();
  await expect(status(page)).toHaveText('BRIEFING');
  await expect(experience).toHaveValue('master');
  await expect(experience.locator('option').first()).toHaveText('As authored (Regular)');

  await experience.selectOption('');
  await startPaused(page);
  await expect
    .poll(async () => (await latestFrame(page))?.officer?.commanderExperience)
    .toBe('regular');
});

test('"Auto" gives the chosen experience to the soldier who takes command', async ({ page }) => {
  const document = fixture('Leaderless headquarters');
  const [own, enemy] = document.scenario.units;
  const man = (id: number, y: number, extra: object) => ({
    ...own,
    id,
    position: { x: 1.5, y },
    ...extra,
  });
  // Headquarters 2 names no leader, and an officer stands in no squad.
  const scenario = {
    ...document.scenario,
    groups: [{ id: 2, name: 'Headquarters', faction: 0, doctrine: {} }],
    units: [
      man(1, 1.5, { definitionId: 'fr-officer-1914' }),
      enemy,
      man(5, 2.5, { group: 2 }),
      man(4, 3.5, { group: 2 }),
    ],
    officerMode: { playerFaction: 0 },
  };
  expect(defaultCommanderForFaction(scenario as unknown as Scenario, 0)).toBe(4);

  await openMaker(page);
  await importFile(page, { ...document, scenario });
  await openOfficerMode(page);
  await page
    .getByTestId('officer-scenario-select')
    .selectOption({ label: 'Leaderless headquarters' });
  await page.getByTestId('officer-commander-select').selectOption('');
  await page.getByTestId('officer-experience-select').selectOption('master');
  await startPaused(page);
  await expect
    .poll(async () => {
      const officer = (await latestFrame(page))?.officer;
      return [officer?.activeCommanderId, officer?.commanderExperience];
    })
    .toEqual([4, 'master']);
});
