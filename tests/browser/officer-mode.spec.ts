import { expect, test } from '@playwright/test';
import { clickMap, observeWorkers } from './helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

test(
  'Officer Mode defaults to locked Commander POV, moves commander, and dispatches delayed squad orders',
  { tag: '@smoke' },
  async ({ page }) => {
    await page.goto('/');
    await page.getByTestId('open-officer-mode').click();
    await expect(page.getByTestId('officer-battle-status')).toHaveText('BRIEFING');
    await expect(page.getByTestId('battlefield').locator('canvas')).toBeVisible();

    // All-seeing viewer opt-in must default unchecked (ADR 0021 §12).
    await expect(page.getByTestId('officer-allow-all-seeing')).not.toBeChecked();

    await page.getByTestId('start-battle').click();
    await expect(page.getByTestId('officer-battle-status')).toHaveText('RUNNING');
    await expect(page.getByTestId('officer-viewer-locked')).toBeVisible();
    await expect(page.getByTestId('officer-viewer-select')).toHaveCount(0);

    // Wait for first live Officer Mode compact snapshot and confirm Commander POV hides distant enemies.
    await expect
      .poll(async () =>
        page.evaluate(() => {
          const msgs = window.observedWorkers.at(-1)?.received ?? [];
          const snap = msgs.findLast((m) => m.type === 'compactSnapshot' || m.type === 'snapshot');
          if (!snap) return null;
          const unitCount =
            snap.type === 'compactSnapshot' ? snap.unitCount : snap.snapshot.units.length;
          const officer = snap.type === 'compactSnapshot' ? snap.officer : snap.snapshot.officer;
          return {
            unitCount,
            activeCommanderId: officer?.activeCommanderId ?? null,
            allowAll: officer?.allowAllSeeingViewer ?? null,
          };
        }),
      )
      .toEqual(
        expect.objectContaining({
          allowAll: false,
          activeCommanderId: expect.any(Number),
        }),
      );

    // Bois-le-Comte has 82 total soldiers (49 French + 33 German); at tick 0 under Commander POV
    // only the 49 French soldiers are visible (zero unseen German units leak on start).
    const firstSnap = await page.evaluate(() => {
      const msgs = window.observedWorkers.at(-1)?.received ?? [];
      const snap = msgs.find((m) => m.type === 'compactSnapshot' || m.type === 'snapshot');
      if (!snap) return null;
      return snap.type === 'compactSnapshot'
        ? { tick: snap.tick, unitCount: snap.unitCount }
        : { tick: snap.snapshot.tick, unitCount: snap.snapshot.units.length };
    });
    expect(firstSnap).toEqual({ tick: 0, unitCount: 49 });

    // Default armed tool is Commander Move (zero delay): click map east of French HQ.
    await clickMap(page, 52, 128);
    await expect(page.getByTestId('officer-order-notice')).toContainText('Order #1 dispatched');
    await expect(page.getByTestId('officer-status')).toContainText('Moving to');
    await expect(page.getByTestId('officer-order-error')).toHaveCount(0);

    // Dispatch a squad Move / Advance order to a subordinate group and confirm real Worker ack + transit/delivery.
    const targetOptions = await page
      .getByTestId('officer-target-select')
      .locator('option')
      .evaluateAll((opts) => opts.map((o) => (o as HTMLOptionElement).value));
    const squadOption =
      targetOptions.find((v) => v.startsWith('group:') && v !== targetOptions[0]) ??
      targetOptions[0];
    await page.getByTestId('officer-target-select').selectOption(squadOption);
    await page.getByTestId('order-move-advance').click();
    await clickMap(page, 140, 128);
    await expect(page.getByTestId('officer-order-notice')).toContainText('Order #2 dispatched');
    await expect(page.getByTestId('officer-order-error')).toHaveCount(0);

    await expect
      .poll(async () =>
        page.evaluate(() => {
          const msgs = window.observedWorkers.at(-1)?.received ?? [];
          return msgs.some((m) => {
            const off =
              m.type === 'compactSnapshot'
                ? m.officer
                : m.type === 'snapshot'
                  ? m.snapshot.officer
                  : null;
            return (
              !!off &&
              (off.inTransitOrders.some((o) => o.seq === 2) || off.activeGroupOrders.length > 0)
            );
          });
        }),
      )
      .toBe(true);
  },
);

test('Officer Mode exposes All-seeing viewer toggle only when explicitly opted in before start', async ({
  page,
}) => {
  await page.goto('/');
  await page.getByTestId('open-officer-mode').click();
  await expect(page.getByTestId('officer-battle-status')).toHaveText('BRIEFING');

  await page.getByTestId('officer-allow-all-seeing').check();
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('officer-battle-status')).toHaveText('RUNNING');
  await expect(page.getByTestId('officer-viewer-select')).toBeVisible();

  await page.getByTestId('officer-viewer-select').selectOption('allSeeing');
  await expect
    .poll(async () =>
      page.evaluate(() => {
        const msgs = window.observedWorkers.at(-1)?.received ?? [];
        const snap = msgs.findLast((m) => m.type === 'compactSnapshot' || m.type === 'snapshot');
        return snap?.type === 'compactSnapshot'
          ? snap.unitCount
          : snap?.type === 'snapshot'
            ? snap.snapshot.units.length
            : 0;
      }),
    )
    .toBe(82);

  await page.getByTestId('officer-viewer-select').selectOption('commander');
  await expect
    .poll(async () =>
      page.evaluate(() => {
        const msgs = window.observedWorkers.at(-1)?.received ?? [];
        const snap = msgs.findLast((m) => m.type === 'compactSnapshot' || m.type === 'snapshot');
        return snap?.type === 'compactSnapshot'
          ? snap.unitCount
          : snap?.type === 'snapshot'
            ? snap.snapshot.units.length
            : 0;
      }),
    )
    .toBeLessThan(82);
});

test('1914 Encounter Battle (Vaux-sur-Semois) runs in Officer Mode with fog of war and bridge objective', async ({
  page,
}) => {
  await page.goto('/');
  await page.getByTestId('open-officer-mode').click();
  await expect(page.getByTestId('officer-battle-status')).toHaveText('BRIEFING');

  await page.getByTestId('officer-scenario-select').selectOption('scenario:encounter-1914');
  const field = page.getByTestId('battlefield');
  await expect(field).toHaveAttribute('data-rendered-objectives', '1');

  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('officer-battle-status')).toHaveText('RUNNING');

  // 31 French vs 31 German separated by twin crests: tick 0 Commander POV sees only the 31 French.
  await expect
    .poll(async () =>
      page.evaluate(() => {
        const msgs = window.observedWorkers.at(-1)?.received ?? [];
        const snap = msgs.find((m) => m.type === 'compactSnapshot' || m.type === 'snapshot');
        if (!snap) return null;
        return snap.type === 'compactSnapshot'
          ? { tick: snap.tick, unitCount: snap.unitCount }
          : { tick: snap.snapshot.tick, unitCount: snap.snapshot.units.length };
      }),
    )
    .toEqual({ tick: 0, unitCount: 31 });

  await expect
    .poll(async () =>
      field.evaluate((el) => ({
        objectives: Number(el.dataset.renderedObjectives ?? 0),
        groupLinks: Number(el.dataset.renderedGroupLinks ?? 0),
        formationCues: Number(el.dataset.renderedFormationCues ?? 0),
      })),
    )
    .toEqual(
      expect.objectContaining({
        objectives: 1,
      }),
    );
  await expect
    .poll(async () => field.evaluate((el) => Number(el.dataset.renderedGroupLinks ?? 0)))
    .toBeGreaterThan(0);
  await expect
    .poll(async () => field.evaluate((el) => Number(el.dataset.renderedFormationCues ?? 0)))
    .toBeGreaterThanOrEqual(3);
});
