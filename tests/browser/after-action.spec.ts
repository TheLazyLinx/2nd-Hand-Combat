// After-action report over the real Worker/WASM path: collapsible squad rosters in a large 1914
// battle (chevrons, Expand/Collapse all, auto-collapse, auto-expand on a map click, double-click
// to centre the camera) and the after-action report modal (contents from Rust's result, focus
// trap, Esc, dismiss to inspect, the reopen pill, Reset) in Skirmish and Officer Mode. Its broken,
// shaken and rallied men (#311, #324) are checked as pure functions at the end.
import { expect, test, type Page } from '@playwright/test';
import { beatenNote, composition, moraleHistory } from '../../apps/web/src/lib/after-action';
import type { BattleResult, FactionResult } from '../../apps/web/src/lib/types';
import { clickMap, latestFrame, observeWorkers, openSkirmish } from './helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

const squadRows = (page: Page) =>
  page.getByTestId('faction-0').locator('.roster-squad:not(.unassigned) .roster-unit');
const toggles = (page: Page) =>
  page.getByTestId('faction-0').locator('[data-testid^="roster-squad-toggle-"]');

async function startBoisLeComte(page: Page) {
  await openSkirmish(page);
  await page.getByTestId('map-preset').selectOption('scenario:bois-le-comte-1914');
  await expect(page.getByTestId('start-battle')).toBeEnabled();
  // In setup every squad is open, however large the faction.
  await expect(squadRows(page).first()).toBeVisible();
  await page.getByTestId('start-battle').click();
  await expect.poll(async () => (await latestFrame(page))?.tick ?? 0).toBeGreaterThan(2);
  await page.getByTestId('pause-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('PAUSED');
}

/** The battle's result as the Worker sent it. */
async function workerResult(page: Page): Promise<BattleResult> {
  const result = await page.evaluate(() => {
    for (const message of [...(window.observedWorkers.at(-1)?.received ?? [])].reverse()) {
      if (message.type === 'result') return message.result;
      if (message.type === 'compactSnapshot' && message.result) return message.result;
    }
    return null;
  });
  if (!result) throw new Error('The Worker sent no battle result.');
  return result;
}

test('a large 1914 faction starts its battle with collapsible squads', async ({ page }) => {
  await startBoisLeComte(page);
  await expect(squadRows(page)).toHaveCount(0);
  const count = await toggles(page).count();
  expect(count).toBeGreaterThan(1);
  await expect(toggles(page).first()).toHaveAttribute('aria-expanded', 'false');

  // The chevron shows the squad's soldiers; the header beside it still only selects.
  await toggles(page).first().click();
  await expect(toggles(page).first()).toHaveAttribute('aria-expanded', 'true');
  await expect(squadRows(page).first()).toBeVisible();
  const second = toggles(page).nth(1);
  const secondId = (await second.getAttribute('data-testid'))!.replace('roster-squad-toggle-', '');
  await page.getByTestId(`roster-squad-${secondId}`).click();
  await expect(second).toHaveAttribute('aria-expanded', 'false');

  const all = page.getByTestId('roster-toggle-all-0');
  await expect(all).toHaveText('Collapse all');
  await all.click();
  await expect(squadRows(page)).toHaveCount(0);
  await expect(all).toHaveText('Expand all');
  await all.click();
  for (let i = 0; i < count; i++) {
    await expect(toggles(page).nth(i)).toHaveAttribute('aria-expanded', 'true');
  }
});

test('clicking a soldier on the map opens his squad; a double-click centres on a row', async ({
  page,
}) => {
  await startBoisLeComte(page);
  const frame = (await latestFrame(page))!;
  // The French soldier farthest from any other, so the click cannot pick a neighbour.
  const french = frame.units.filter((u) => u.faction === 0 && (u.hp ?? 1) > 0);
  const spacing = (u: (typeof french)[number]) =>
    Math.min(
      ...frame.units
        .filter((o) => o.id !== u.id)
        .map((o) => Math.hypot(o.position.x - u.position.x, o.position.y - u.position.y)),
    );
  const target = french.reduce((a, b) => (spacing(b) > spacing(a) ? b : a));
  await clickMap(page, target.position.x, target.position.y);

  const row = page.locator('.roster-unit.active', { hasText: `#${target.id}` });
  await expect(row).toBeVisible();

  // At 1× the whole map is in view; a double-click zooms in on the soldier.
  const field = page.getByTestId('battlefield');
  await expect(field).toHaveAttribute('data-culled-units', '0');
  await row.dblclick();
  await expect
    .poll(async () => Number(await field.getAttribute('data-culled-units')))
    .toBeGreaterThan(0);
  await expect
    .poll(async () => (await field.getAttribute('data-rendered-unit-ids'))?.split(','))
    .toContain(String(target.id));
});

test('the after-action report opens at the end, traps focus, and reopens', async ({ page }) => {
  await startBoisLeComte(page);
  await page.getByTestId('end-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('FINISHED');

  const modal = page.getByRole('dialog');
  await expect(modal).toBeVisible();
  await expect(modal).toHaveAccessibleName(/^(Draw|.+ wins)$/);
  await expect(modal).toHaveAttribute('aria-modal', 'true');
  await expect(modal.getByText('Battle ended early')).toBeVisible();
  const inspect = page.getByTestId('aar-inspect');
  const reset = page.getByTestId('reset-battle');
  await expect(inspect).toBeFocused();

  // Every figure is the Worker's.
  const result = await workerResult(page);
  for (const side of result.factions) {
    const count = (key: string) => page.getByTestId(`aar-${key}-${side.faction}`);
    const fit = side.survivors - side.broken - side.shaken;
    await expect(count('fit')).toContainText(`Fit ${fit}`);
    await expect(count('shaken')).toContainText(`Shaken ${side.shaken}`);
    await expect(count('broken')).toContainText(`Broken ${side.broken}`);
    await expect(count('surrendered')).toContainText(`Surrendered ${side.surrendered}`);
    await expect(page.getByTestId(`aar-totals-${side.faction}`)).toContainText(
      `Able to fight ${side.survivors - side.broken} · Unhurt ${side.survivors - side.walkingWounded} · Walking wounded ${side.walkingWounded}`,
    );
    // Every man once: the parts add up to the side as it started.
    const parts = [fit, side.shaken, side.broken, side.wia, side.kia, side.surrendered, side.fled];
    const started = side.survivors + side.casualties + side.fled;
    expect(parts.reduce((a, b) => a + b, 0)).toBe(started);
    await expect(page.getByTestId(`aar-headline-${side.faction}`)).toContainText(
      `${started === 1 ? '1 man' : `${started} men`}: ${side.survivors} on the field, ${side.casualties} casualties, ${side.fled} fled`,
    );
    await expect(count('kia')).toContainText(`KIA ${side.kia}`);
    await expect(count('wia')).toContainText(`WIA ${side.wia}`);
    await expect(count('fled')).toContainText(`Fled ${side.fled}`);
    await expect(page.getByTestId(`aar-shots-${side.faction}`)).toContainText(
      side.shotsFired === 0
        ? 'No shots fired'
        : `${side.shotsFired} shots fired · Shot hit rate ${Math.round((side.hitsLanded / side.shotsFired) * 100)}%`,
    );
  }

  // Tab and Shift+Tab stay inside the dialog.
  await page.keyboard.press('Tab');
  await expect(reset).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(inspect).toBeFocused();
  await page.keyboard.press('Shift+Tab');
  await expect(reset).toBeFocused();

  // Esc closes it and hands focus to the pill, which reopens it.
  await page.keyboard.press('Escape');
  await expect(modal).toBeHidden();
  const pill = page.getByTestId('aar-reopen');
  await expect(pill).toBeFocused();
  await pill.click();
  await expect(modal).toBeVisible();

  // Inspect battlefield leaves the final battlefield open to inspection.
  await inspect.click();
  await expect(modal).toBeHidden();
  await page.getByTestId('roster-toggle-all-0').click();
  const soldier = squadRows(page).first();
  await soldier.click();
  await expect(soldier).toHaveClass(/active/);

  await pill.click();
  await page.getByTestId('reset-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('SETUP');
  await expect(modal).toBeHidden();
  await expect(pill).toBeHidden();
});

test('Officer Mode shows the after-action report and resets from it', async ({ page }) => {
  await page.goto('/');
  await page.getByTestId('open-officer-mode').click();
  await page.getByTestId('start-battle').click();
  await expect.poll(async () => (await latestFrame(page))?.tick ?? 0).toBeGreaterThan(2);
  await page.getByTestId('end-battle').click();
  const modal = page.getByTestId('aar-modal');
  await expect(modal).toBeVisible();
  await expect(modal).toHaveAttribute('aria-labelledby', 'aar-heading');
  await page.getByTestId('aar-inspect').click();
  await expect(modal).toBeHidden();
  await page.getByTestId('aar-reopen').click();
  await page.getByTestId('reset-battle').click();
  await expect(page.getByTestId('aar-modal')).toBeHidden();
  await expect(page.getByTestId('start-battle')).toBeVisible();
});

/** A side of `n` men, all fit, changed by `edit`. */
function side(faction: number, edit: Partial<FactionResult> = {}): FactionResult {
  return {
    faction,
    survivors: 10,
    casualties: 0,
    surrendered: 0,
    fled: 0,
    kia: 0,
    wia: 0,
    walkingWounded: 0,
    shotsFired: 0,
    hitsLanded: 0,
    friendlyFireHits: 0,
    broken: 0,
    shaken: 0,
    rallied: 0,
    brokeDuring: 0,
    ralliedDuring: 0,
    ...edit,
  };
}

const counts = (entry: FactionResult) =>
  Object.fromEntries(composition(entry).map((part) => [part.key, part.count]));

test('a broken man is counted broken, a wounded one too, and every man once (#311)', () => {
  // One router left of a beaten side: broken, not fit; lightly wounded, still broken.
  const router = side(1, { survivors: 1, broken: 1, walkingWounded: 1, kia: 9, casualties: 9 });
  expect(counts(router)).toEqual({
    fit: 0,
    shaken: 0,
    broken: 1,
    wia: 0,
    kia: 9,
    surrendered: 0,
    fled: 0,
  });
  // Many broke and none ran off: they rallied, died, or gave up. The history says so.
  const held = side(0, {
    survivors: 22,
    shaken: 4,
    kia: 3,
    wia: 1,
    surrendered: 1,
    casualties: 5,
    brokeDuring: 26,
    ralliedDuring: 21,
  });
  const parts = composition(held).reduce((sum, part) => sum + part.count, 0);
  expect(parts).toBe(27);
  expect(counts(held).fit).toBe(18);
  expect(moraleHistory(held)).toBe('26 men broke during the battle; 21 rallied.');
  expect(moraleHistory(side(0))).toBeNull();
  expect(moraleHistory(side(0, { brokeDuring: 1 }))).toBe(
    '1 man broke during the battle; none rallied.',
  );
});

test('a side routed with men still able to fight is said to have given up (#324)', () => {
  const rout = (loser: FactionResult): BattleResult => ({
    winner: 0,
    reason: 'rout',
    elapsed: 600,
    factions: [side(0), loser],
  });
  // 33 men, all rallied and still shaken.
  const rallied = side(1, {
    survivors: 33,
    shaken: 33,
    rallied: 33,
    brokeDuring: 33,
    ralliedDuring: 33,
  });
  expect(beatenNote(rout(rallied), rallied)).toBe(
    'Its 33 remaining men were no longer willing to go on. 33 were shaken, 33 of them after breaking and rallying.',
  );
  // Shaken men left in peace, none of whom had broken.
  const shaken = side(1, { survivors: 5, shaken: 5 });
  expect(beatenNote(rout(shaken), shaken)).toBe(
    'Its 5 remaining men were no longer willing to go on. 5 were shaken.',
  );
  // An ordinary rout, where nobody is left able to fight, and the winner, need no word.
  const gone = side(1, { survivors: 2, broken: 2, fled: 8 });
  expect(beatenNote(rout(gone), gone)).toBeNull();
  expect(beatenNote(rout(gone), side(0))).toBeNull();
  const timeout: BattleResult = { ...rout(shaken), reason: 'timeout', winner: null };
  expect(beatenNote(timeout, shaken)).toBeNull();
});
