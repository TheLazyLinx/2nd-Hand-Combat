// Officer Mode UI over the real Worker/WASM path, on the default Bois-le-Comte scenario: the
// clickable squad strip (click = recipient kept in step with the Recipient select, Shift-click =
// one order per chosen squad, double-click = centre the map), the tabbed right dock (WAI-ARIA tabs
// with arrow keys, Inspect opening on a map pick, the Events unread badge), keys 1–7 / Esc / `?`,
// the fog-respecting hover card and the terrain readout.
import { expect, test, type Page } from '@playwright/test';
import { clickMap, latestFrame, mapPosition, observeWorkers } from './helpers';
import { followableGroups } from '../../apps/web/src/lib/officer-setup';
import type { GroupSnapshot, OrderInput, Scenario } from '../../apps/web/src/lib/types';

test.beforeEach(async ({ page }) => observeWorkers(page));

/** Opens Officer Mode, starts Bois-le-Comte, pauses, and waits for the squad strip. */
async function startPaused(page: Page) {
  await page.goto('/');
  await page.getByTestId('open-officer-mode').click();
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('officer-battle-status')).toHaveText('RUNNING');
  await page.getByTestId('pause-battle').click();
  await expect(page.locator('[data-testid^="squad-strip-state-"]').first()).toBeVisible();
}

/** The squad group ids in the strip, in strip order. */
async function stripGroups(page: Page): Promise<number[]> {
  const ids = await page
    .locator('[data-testid^="squad-strip-order-"]')
    .evaluateAll((els) => els.map((el) => el.getAttribute('data-testid') ?? ''));
  return ids.map((id) => Number(id.replace('squad-strip-order-', '')));
}

/** The scenario the page started, as sent to the Worker. */
async function startedScenario(page: Page): Promise<Scenario> {
  const scenario = await page.evaluate(() => {
    const sent = window.observedWorkers.at(-1)?.sent ?? [];
    const start = sent.findLast((m) => m.type === 'start');
    return start?.type === 'start' ? start.scenario : null;
  });
  if (!scenario) throw new Error('no start message sent to the Worker');
  return scenario;
}

/** Every order the page has sent the Worker. */
async function sentOrders(page: Page): Promise<OrderInput[]> {
  return page.evaluate(() =>
    (window.observedWorkers.at(-1)?.sent ?? []).flatMap((m) =>
      m.type === 'issueOrder' ? [m.order] : [],
    ),
  );
}

async function blur(page: Page) {
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
}

test('the squad strip picks recipients in step with the select and orders several squads', async ({
  page,
}) => {
  test.setTimeout(90_000);
  await startPaused(page);
  const [first, second] = await stripGroups(page);
  expect(second).toBeDefined();
  const select = page.getByTestId('officer-target-select');

  // Every squad shows fit/total with a word beside its colour, and an order line.
  await expect(page.getByTestId(`squad-strip-state-${first}`)).toHaveText(
    /^\d+\/\d+ · (Steady|Shaken|Pinned|Broken)$/,
  );
  await expect(page.getByTestId(`squad-strip-order-${first}`)).not.toBeEmpty();

  // Strip click → select; select → strip.
  await page.getByTestId(`squad-strip-${first}`).click();
  await expect(select).toHaveValue(`group:${first}`);
  await expect(page.getByTestId(`squad-strip-${first}`)).toHaveAttribute('aria-pressed', 'true');
  await select.selectOption(`group:${second}`);
  await expect(page.getByTestId(`squad-strip-${second}`)).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByTestId(`squad-strip-${first}`)).toHaveAttribute('aria-pressed', 'false');
  await page.getByTestId('squad-strip-nearby').click();
  await expect(select).toHaveValue('nearby');

  // Click one squad, Shift-click another: one Move order reaches each.
  await page.getByTestId(`squad-strip-${first}`).click();
  await page.getByTestId(`squad-strip-${second}`).click({ modifiers: ['Shift'] });
  await expect(page.getByTestId(`squad-strip-${second}`)).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByTestId(`squad-strip-${first}`)).toHaveAttribute('aria-pressed', 'true');
  const before = (await sentOrders(page)).length;
  await page.getByTestId('order-move-advance').click();
  await clickMap(page, 140, 128);
  await expect.poll(async () => (await sentOrders(page)).length).toBe(before + 2);
  const orders = (await sentOrders(page)).slice(before);
  expect(orders.map((o) => (o.target.kind === 'group' ? o.target.groupId : null))).toEqual([
    first,
    second,
  ]);
  expect(orders.every((o) => o.payload.kind === 'moveAdvance')).toBe(true);
  // The order line follows the officer snapshot, so the battle must run a step.
  await page.getByTestId('resume-battle').click();
  await expect(page.getByTestId(`squad-strip-order-${second}`)).toContainText('Order on its way');

  // A double-click centres the map on the squad, zoomed in.
  const camera = async () => page.getByTestId('battlefield').getAttribute('data-camera');
  const was = await camera();
  await page.getByTestId(`squad-strip-${second}`).dblclick();
  await expect.poll(camera).not.toBe(was);
  await expect.poll(async () => Number((await camera())?.split(',')[2])).toBeGreaterThanOrEqual(2);
});

test('the right dock is a keyboard tablist and a map pick opens Inspect', async ({ page }) => {
  test.setTimeout(90_000);
  await startPaused(page);
  const tab = (id: string) => page.getByTestId(`dock-tab-${id}`);

  await expect(page.getByRole('tablist', { name: 'Plans and reports' })).toBeVisible();
  await expect(tab('plan')).toHaveAttribute('aria-selected', 'true');
  await expect(page.getByTestId('officer-plan-builder')).toBeVisible();

  await tab('plan').focus();
  await page.keyboard.press('ArrowRight');
  await expect(tab('events')).toBeFocused();
  await expect(tab('events')).toHaveAttribute('aria-selected', 'true');
  await expect(tab('events')).toHaveAttribute('tabindex', '0');
  await expect(tab('plan')).toHaveAttribute('tabindex', '-1');
  await expect(page.getByRole('tabpanel')).toHaveAttribute('aria-labelledby', 'officer-tab-events');
  await expect(page.getByTestId('officer-event-log')).toBeVisible();
  await page.keyboard.press('End');
  await expect(tab('inspect')).toBeFocused();
  await expect(page.getByTestId('inspect-empty')).toBeVisible();
  await page.keyboard.press('ArrowRight');
  await expect(tab('plan')).toHaveAttribute('aria-selected', 'true');
  await page.keyboard.press('ArrowLeft');
  await expect(tab('inspect')).toHaveAttribute('aria-selected', 'true');
  await page.keyboard.press('Home');
  await expect(tab('plan')).toHaveAttribute('aria-selected', 'true');

  // Clicking one of your soldiers on the map opens his live status on the Inspect tab.
  const frame = await latestFrame(page);
  const officerId = frame?.officer?.activeCommanderId;
  const scenario = await startedScenario(page);
  const soldier = scenario.units.find(
    (u) => u.faction === 0 && u.id !== officerId && u.group !== undefined,
  );
  const at = frame?.units.find((u) => u.id === soldier?.id)?.position;
  if (!at) throw new Error('no French rifleman in the live frame');
  await clickMap(page, at.x, at.y);
  await expect(tab('inspect')).toHaveAttribute('aria-selected', 'true');
  await expect(page.getByTestId('unit-terrain-status')).toBeVisible();
});

test('keys 1–7 arm the order tools, Esc returns to Inspect and ? opens the sheet', async ({
  page,
}) => {
  test.setTimeout(60_000);
  await startPaused(page);
  await blur(page);
  const armed = (id: string) => expect(page.getByTestId(id)).toHaveClass(/active-tool/);
  const tools = [
    ['1', 'tool-commander-move'],
    ['2', 'tool-inspect-unit'],
    ['3', 'order-move-advance'],
    ['4', 'order-hold-point'],
    ['5', 'order-assault-charge'],
    ['6', 'order-fallback-rally'],
    ['7', 'order-beaten-zone'],
  ] as const;
  for (const [key, id] of tools) {
    await page.keyboard.press(key);
    await armed(id);
  }
  await page.keyboard.press('Escape');
  await armed('tool-inspect-unit');
  await expect(page.getByTestId('order-beaten-zone')).not.toHaveClass(/active-tool/);

  // `?` opens the Officer Mode sheet; while it is open digits arm nothing; Esc closes it.
  await page.keyboard.press('Shift+Slash');
  const sheet = page.getByTestId('shortcut-sheet');
  await expect(sheet).toBeVisible();
  await expect(sheet).toContainText('Arm Fire Beaten Zone');
  await page.keyboard.press('3');
  await armed('tool-inspect-unit');
  await page.keyboard.press('Escape');
  await expect(sheet).toHaveCount(0);
  await page.getByTestId('open-shortcuts').click();
  await expect(sheet).toBeVisible();
});

test('a stray click on open ground does not move the officer; key 1 and a click do', async ({
  page,
}) => {
  test.setTimeout(60_000);
  await startPaused(page);
  await blur(page);
  const sent = () =>
    page.evaluate(() =>
      window.observedWorkers
        .at(-1)!
        .sent.flatMap((m) => (m.type === 'issueOrder' ? [m.order.payload.kind] : [])),
    );
  const inspect = page.getByTestId('tool-inspect-unit');
  await expect(inspect).toHaveClass(/active-tool/);
  await clickMap(page, 140, 128);
  await expect(inspect).toHaveClass(/active-tool/);
  expect(await sent()).toEqual([]);

  await page.keyboard.press('1');
  await clickMap(page, 140, 128);
  await expect(page.getByTestId('officer-order-notice')).toContainText('dispatched');
  // One click, one move: the next stray click is harmless again.
  await expect(inspect).toHaveClass(/active-tool/);
  await clickMap(page, 150, 128);
  // Empty ground clears the recipient. The hotkey must respect the disabled Move button.
  await expect(page.getByTestId('officer-target-select')).toHaveValue('none');
  await expect(page.getByTestId('order-move-advance')).toBeDisabled();
  await page.keyboard.press('3');
  await expect(inspect).toHaveClass(/active-tool/);
  await clickMap(page, 140, 128);
  expect(await sent()).toEqual(['commanderMove']);

  // After explicitly selecting a squad, one click still gives exactly one move.
  const [first] = await stripGroups(page);
  await page.getByTestId(`squad-strip-${first}`).click();
  await page.keyboard.press('3');
  await clickMap(page, 140, 128);
  await clickMap(page, 150, 128);
  await expect.poll(sent).toEqual(['commanderMove', 'moveAdvance']);
});

test('the hover card respects Commander fog and the top bar reads the terrain', async ({
  page,
}) => {
  test.setTimeout(60_000);
  await startPaused(page);
  const card = page.getByTestId('hover-card');
  const readout = page.getByTestId('officer-terrain-readout');
  const frame = await latestFrame(page);
  const scenario = await startedScenario(page);
  const visible = new Set(frame?.units.map((u) => u.id));

  const hover = async (x: number, y: number) => {
    const { page: pt } = await mapPosition(page, x, y);
    await page.mouse.move(pt.x, pt.y);
  };

  // A German soldier the commander cannot see: no card, though the readout names his ground.
  const hidden = scenario.units.find((u) => u.faction === 1 && !visible.has(u.id));
  if (!hidden) throw new Error('every German is visible at the start of Bois-le-Comte');
  await hover(hidden.position.x, hidden.position.y);
  await expect(readout).toContainText(/\d/);
  await expect(card).toHaveCount(0);

  // One of his own soldiers: the card shows.
  const own = frame?.units.find((u) => u.id === frame.officer?.activeCommanderId);
  if (!own) throw new Error('commander missing from the live frame');
  await hover(own.position.x, own.position.y);
  await expect(card).toBeVisible();
  const ownReadout = await readout.textContent();
  await hover(own.position.x + 60, own.position.y);
  await expect(readout).not.toHaveText(ownReadout ?? '');
});

test('a report arriving off the Events tab shows an unread badge until the tab is opened', async ({
  page,
}) => {
  test.setTimeout(150_000);
  await page.goto('/');
  await page.getByTestId('open-officer-mode').click();
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('officer-battle-status')).toHaveText('RUNNING');
  await expect(page.getByTestId('dock-tab-plan')).toHaveAttribute('aria-selected', 'true');
  await expect(page.getByTestId('events-unread')).toHaveCount(0);

  // A beaten zone on the officer's own HQ: calm riflemen refuse it (ADR 0024 §4), a report.
  const readHq = async () => {
    const frame = await latestFrame(page);
    return frame?.units.find((u) => u.id === frame.officer?.activeCommanderId)?.position ?? null;
  };
  await expect.poll(readHq).not.toBeNull();
  const hq = (await readHq())!;
  await expect(page.locator('[data-testid^="squad-strip-state-"]').first()).toBeVisible();
  const [, squad] = await stripGroups(page);
  await page.getByTestId(`squad-strip-${squad}`).click();
  await page.getByTestId('order-beaten-zone').click();
  await clickMap(page, hq.x, hq.y);
  await expect(page.getByTestId('officer-order-notice')).toContainText('dispatched');

  const badge = page.getByTestId('events-unread');
  await expect(badge).toHaveText(/^\s*[1-9]\d*\s*$/, { timeout: 120_000 });
  await expect(page.getByTestId('dock-tab-plan')).toHaveAttribute('aria-selected', 'true');
  await page.getByTestId('dock-tab-events').click();
  await expect(badge).toHaveCount(0);
  await expect(page.getByTestId('officer-event-line').first()).toContainText('refused to fire');
});

test('the officer is not offered the group he leads to follow, and follows another (#335)', async ({
  page,
}) => {
  await startPaused(page);
  const scenario = await startedScenario(page);
  const officer = (await latestFrame(page))?.officer?.activeCommanderId;
  const own = scenario.units.find((u) => u.id === officer)?.group;
  expect(own).toBeDefined();
  const follow = page.getByTestId('officer-follow-group');
  const offered = await follow
    .locator('option:not([disabled])')
    .evaluateAll((els) => els.map((el) => Number((el as HTMLOptionElement).value)));
  expect(offered.length).toBeGreaterThan(0);
  expect(offered).not.toContain(own);
  await expect(follow).toHaveValue(String(offered[0]));
  await page.getByTestId('cmd-self-follow').click();
  await expect
    .poll(async () => (await sentOrders(page)).at(-1)?.payload)
    .toEqual({
      kind: 'commanderFollow',
      groupId: offered[0],
      distanceM: expect.any(Number),
    });
});

test('the officer may follow his own group while someone else leads it (#335)', () => {
  // Officer 1 in squad 10, listed under its sergeant 2; squad 20 led by 3.
  const scenario = {
    groups: [
      { id: 10, name: 'Squad', faction: 0, leader: 2, doctrine: {} },
      { id: 20, name: 'Other', faction: 0, doctrine: {} },
    ],
    units: [
      { id: 1, faction: 0, group: 10 },
      { id: 2, faction: 0, group: 10 },
      { id: 3, faction: 0, group: 20 },
    ],
  } as unknown as Scenario;
  const offered = (cues: GroupSnapshot[] | null) =>
    followableGroups(scenario, 0, 1, cues).map(({ group }) => group.id);
  expect(offered(null)).toEqual([10, 20]);
  // Once he is known to lead it, say after the sergeant fell, it is no longer offered.
  const cue = (groupId: number, leaderId: number | null) =>
    ({ groupId, leaderId }) as GroupSnapshot;
  expect(offered([cue(10, 1), cue(20, 3)])).toEqual([20]);
  expect(offered([cue(10, 2), cue(20, 1)])).toEqual([10]);
  // Unlisted, the lowest-ID man leads: here the officer himself.
  scenario.groups[0].leader = undefined;
  expect(offered(null)).toEqual([20]);
});
