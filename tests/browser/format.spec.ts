// Shared number formatting (apps/web/src/lib/format.ts) and float-safe UI readouts:
// simulation math keeps full f64 precision while the roster, hover card, and inspector show
// whole numbers or 1–2 decimals with zero raw IEEE-754 noise.
import { expect, test } from '@playwright/test';
import { COMPACT_LAYOUT } from '../../apps/web/src/generated/sim-types';
import { CompactSnapshotView } from '../../apps/web/src/lib/compact-snapshot';
import {
  formatDecimal,
  formatDuration,
  formatFixed,
  formatHp,
  formatWhole,
} from '../../apps/web/src/lib/format';
import { hoverCard } from '../../apps/web/src/lib/hover-card';
import type { Catalog, Scenario } from '../../apps/web/src/lib/types';
import { latestFrame, mapPosition, observeWorkers, openSkirmish, place } from './helpers';

test(
  'format helpers round simulation floats cleanly without -0 or NaN leaks',
  { tag: '@smoke' },
  () => {
    expect(formatWhole(73.7482916450123)).toBe('74');
    expect(formatWhole(-0.0001)).toBe('0');
    expect(formatWhole(Number.NaN)).toBe('—');
    expect(formatWhole(Number.POSITIVE_INFINITY)).toBe('—');

    expect(formatHp(100)).toBe('100');
    expect(formatHp(63.7482916450123)).toBe('64');
    expect(formatHp(0.3)).toBe('1');
    expect(formatHp(0)).toBe('0');
    expect(formatHp(-4.2)).toBe('0');
    expect(formatHp(Number.NaN)).toBe('—');

    expect(formatFixed(9.341, 2)).toBe('9.34');
    expect(formatFixed(0.7, 2)).toBe('0.70');
    expect(formatFixed(-0.004, 2)).toBe('0.00');
    expect(formatFixed(-0.04, 1)).toBe('0.0');
    expect(formatFixed(Number.NEGATIVE_INFINITY, 1)).toBe('—');

    expect(formatDecimal(100.0, 1)).toBe('100');
    expect(formatDecimal(2.5, 2)).toBe('2.5');
    expect(formatDecimal(1.25, 2)).toBe('1.25');
    expect(formatDecimal(1.4000000001, 2)).toBe('1.4');
    expect(formatDecimal(9.999, 2)).toBe('10');
    expect(formatDecimal(-0.004, 2)).toBe('0');
    expect(formatDecimal(Number.NaN, 1)).toBe('—');
  },
);

test('formatDuration truncates battle time to mm:ss', { tag: '@smoke' }, () => {
  expect(formatDuration(0)).toBe('00:00');
  expect(formatDuration(12.6)).toBe('00:12');
  expect(formatDuration(59.99)).toBe('00:59');
  expect(formatDuration(182)).toBe('03:02');
  expect(formatDuration(1800)).toBe('30:00');
  expect(formatDuration(6000)).toBe('100:00');
  expect(formatDuration(-3)).toBe('00:00');
  expect(formatDuration(Number.NaN)).toBe('—');
});

test('hoverCard formats fractional live HP as whole numbers', { tag: '@smoke' }, () => {
  const O = COMPACT_LAYOUT.offset;
  const buf = new ArrayBuffer(COMPACT_LAYOUT.unitBytes * 2);
  const view = new DataView(buf);
  const writeUnit = (index: number, id: number, x: number, y: number, hp: number) => {
    const base = index * COMPACT_LAYOUT.unitBytes;
    view.setFloat64(base + O.x, x, true);
    view.setFloat64(base + O.y, y, true);
    view.setFloat64(base + O.hp, hp, true);
    view.setUint32(base + O.id, id, true);
    view.setUint32(base + O.faction, 0, true);
    view.setUint32(base + O.shotsFired, 0, true);
    view.setUint32(base + O.targetId, 0, true);
    view.setUint8(base + O.behavior, 3); // engaging
    view.setUint8(base + O.flags, 0);
    view.setUint8(base + O.morale, 1); // steady
  };
  writeUnit(0, 1, 10.5, 10.5, 63.7482916450123);
  writeUnit(1, 2, 20.5, 10.5, 0.3);

  const frame = new CompactSnapshotView(10, 0.5, 2, buf, null);
  const scenario = {
    factions: [{ id: 0, name: 'France', color: 0x3b5ba5 }],
    groups: [],
    units: [
      { id: 1, faction: 0, definitionId: 'fr-infantry-1914', position: { x: 10.5, y: 10.5 } },
      { id: 2, faction: 0, definitionId: 'fr-infantry-1914', position: { x: 20.5, y: 10.5 } },
    ],
  } as unknown as Scenario;
  const catalog = {
    units: [{ id: 'fr-infantry-1914', name: 'French infantry (1914)', maxHp: 100 }],
    emplacedWeapons: [],
  } as unknown as Catalog;

  const wounded = hoverCard(scenario, catalog, frame, { x: 10.5, y: 10.5 });
  expect(wounded?.lines[1]).toContain('64/100 HP');
  expect(wounded?.lines[1]).not.toMatch(/\d+\.\d+/);

  const nearDeath = hoverCard(scenario, catalog, frame, { x: 20.5, y: 10.5 });
  expect(nearDeath?.lines[1]).toContain('1/100 HP');
});

test('wounded soldiers with fractional simulation HP display whole numbers in roster, inspector, and hover card', async ({
  page,
}) => {
  await observeWorkers(page);
  await openSkirmish(page);
  await place(page, 0, 20, 38);
  await page.getByTestId('fallback-hp').press('Home');
  await place(page, 0, 20, 42);
  await page.getByTestId('fallback-hp').press('Home');
  await place(page, 1, 35, 38);
  await page.getByTestId('fallback-hp').press('Home');
  await place(page, 1, 35, 42);
  await page.getByTestId('fallback-hp').press('Home');

  await page.getByTestId('speed-4').click();
  await page.getByTestId('start-battle').click();

  // Wait until the real Rust wound model produces a fractional float HP on a wounded soldier.
  await expect
    .poll(
      async () => {
        const frame = await latestFrame(page);
        return frame?.units.some(
          (u) => u.hp !== null && u.hp > 0 && u.hp < 100 && !Number.isInteger(u.hp),
        );
      },
      { timeout: 20_000 },
    )
    .toBe(true);

  await page.getByTestId('pause-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('PAUSED');

  const frame = await latestFrame(page);
  const wounded = frame!.units.find(
    (u) => u.hp !== null && u.hp > 0 && u.hp < 100 && !Number.isInteger(u.hp),
  )!;
  expect(wounded).toBeDefined();

  // Roster HP must be a whole number (no raw float decimals).
  const hpBadges = await page.locator('.roster-unit .unit-hp').allTextContents();
  for (const text of hpBadges) {
    expect(text.trim()).toMatch(/^\d+ HP$/);
  }

  // Hover card over the wounded soldier must show whole HP/maxHp.
  const { page: pt } = await mapPosition(page, wounded.position.x, wounded.position.y);
  await page.mouse.move(pt.x, pt.y);
  const card = page.getByTestId('hover-card');
  await expect(card).toBeVisible();
  await expect(card).toContainText(new RegExp(`${formatHp(wounded.hp!)}/100 HP`));
  await expect(card).not.toContainText(/\d+\.\d+\/100 HP/);

  // Live inspector must match the same whole condition percentage.
  await page
    .getByTestId(`faction-${wounded.faction}`)
    .locator('.roster-unit', { hasText: `#${wounded.id}` })
    .click();
  await expect(page.getByTestId('unit-vitals')).toContainText(
    `Condition: ${formatHp(wounded.hp!)}%`,
  );
});
