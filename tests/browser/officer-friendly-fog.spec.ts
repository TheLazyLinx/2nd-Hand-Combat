// Friendly fog in Officer Mode's Commander view (ADR 0021 section 8): squads out of the officer's
// sight show as last reported, with the report's age, and faded on the map; the All-seeing view
// shows them live. Real Worker/WASM path on La Ferté, where a squad starts out of his sight, then the
// age on synthetic frames.
import { expect, test } from '@playwright/test';
import { COMPACT_LAYOUT } from '../../apps/web/src/generated/sim-types';
import { CompactSnapshotView } from '../../apps/web/src/lib/compact-snapshot';
import { reportAgeText } from '../../apps/web/src/lib/report-age';
import { squadStatus } from '../../apps/web/src/lib/squad-status';
import { observeWorkers } from './helpers';

test('squads out of the officer’s sight carry the age of their last report', async ({ page }) => {
  await observeWorkers(page);
  await page.goto('/');
  await page.getByTestId('open-officer-mode').click();
  await page.getByTestId('officer-scenario-select').selectOption('scenario:la-ferte-1914');
  await page.getByTestId('officer-allow-all-seeing').check();
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('officer-battle-status')).toHaveText('RUNNING');

  const ages = page.locator('[data-testid^="squad-strip-age-"]');
  await expect(ages.first()).toHaveText(/^\d+ s ago$/);
  const field = page.getByTestId('battlefield');
  await expect(field).toHaveAttribute('data-reported-units', /^[1-9]\d*$/);

  await page.getByTestId('officer-viewer-select').selectOption('allSeeing');
  await expect(ages).toHaveCount(0);
  await expect(field).toHaveAttribute('data-reported-units', '0');
});

test('a squad’s status is as old as the oldest word of its soldiers', () => {
  const O = COMPACT_LAYOUT.offset;
  const buffer = new ArrayBuffer(COMPACT_LAYOUT.unitBytes * 3);
  const view = new DataView(buffer);
  // Seen now, 10 s ago, and dead when last reported 90 s ago.
  [
    { knownTick: 2000, behavior: 0 },
    { knownTick: 1800, behavior: 0 },
    { knownTick: 200, behavior: 6 },
  ].forEach((unit, i) => {
    const base = i * COMPACT_LAYOUT.unitBytes;
    view.setUint32(base + O.id, i + 1, true);
    view.setUint8(base + O.behavior, unit.behavior);
    view.setUint32(base + O.knownTick, unit.knownTick, true);
  });
  const frame = new CompactSnapshotView(2000, 100, 3, buffer, null);
  expect(squadStatus(frame, [1]).reportAge).toBeNull();
  expect(squadStatus(frame, [1, 2]).reportAge).toBeCloseTo(10);
  expect(squadStatus(frame, [1, 2, 3])).toMatchObject({ fit: 2, total: 3 });
  expect(squadStatus(frame, [1, 2, 3]).reportAge).toBeCloseTo(90);
  expect([0.4, 59.9, 60, 185].map(reportAgeText)).toEqual([
    '0 s ago',
    '59 s ago',
    '1 min ago',
    '3 min ago',
  ]);
});
