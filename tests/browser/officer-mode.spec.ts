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

test('Officer Mode event log reports a squad refusing beaten-zone fire onto its own HQ', async ({
  page,
}) => {
  test.setTimeout(150_000);
  await page.goto('/');
  await page.getByTestId('open-officer-mode').click();
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('officer-battle-status')).toHaveText('RUNNING');
  await expect(page.getByTestId('officer-event-log')).toContainText(
    'No disobedience or plan changes reported.',
  );

  // Live commander position, decoded from the real Worker's compact frame (72-byte records:
  // f64 x at 0, f64 y at 8, u32 id at 24, little-endian).
  const readHq = () =>
    page.evaluate(() => {
      const msgs = window.observedWorkers.at(-1)?.received ?? [];
      const snap = msgs.findLast((m) => m.type === 'compactSnapshot');
      const id = snap?.type === 'compactSnapshot' ? snap.officer?.activeCommanderId : null;
      if (snap?.type !== 'compactSnapshot' || id == null) return null;
      const view = new DataView(snap.buffer);
      for (let i = 0; i < snap.unitCount; i += 1) {
        if (view.getUint32(i * 72 + 24, true) === id) {
          return { x: view.getFloat64(i * 72, true), y: view.getFloat64(i * 72 + 8, true) };
        }
      }
      return null;
    });
  await expect.poll(readHq).not.toBeNull();
  const hq = await readHq();
  if (!hq) throw new Error('commander missing from the live compact frame');

  // Order a subordinate squad to fire a beaten zone centred on the HQ: a known friendly stands in
  // the zone, so calm riflemen must refuse (ADR 0024 §4) and the refusal reaches the log.
  const targetOptions = await page
    .getByTestId('officer-target-select')
    .locator('option')
    .evaluateAll((opts) => opts.map((o) => (o as HTMLOptionElement).value));
  const squadOption =
    targetOptions.find((v) => v.startsWith('group:') && v !== targetOptions[0]) ?? targetOptions[0];
  await page.getByTestId('officer-target-select').selectOption(squadOption);
  await page.getByTestId('order-beaten-zone').click();
  await clickMap(page, hq.x, hq.y);
  await expect(page.getByTestId('officer-order-notice')).toContainText('dispatched');

  await expect
    .poll(
      async () =>
        page.evaluate(() => {
          const msgs = window.observedWorkers.at(-1)?.received ?? [];
          const snap = msgs.findLast((m) => m.type === 'compactSnapshot');
          return snap?.type === 'compactSnapshot'
            ? (snap.officer?.recentCompliance ?? []).map((e) => e.kind)
            : [];
        }),
      { timeout: 120_000 },
    )
    .toContain('refusedDangerCloseFire');
  await expect(page.getByTestId('officer-event-line').first()).toContainText(
    'refused to fire: friendlies in the beaten zone',
  );
});

test('Officer Mode v2 builds a two-step plan with a Plan B and draws its route chain', async ({
  page,
}) => {
  test.setTimeout(120_000);
  await page.goto('/');
  await page.getByTestId('open-officer-mode').click();
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('officer-battle-status')).toHaveText('RUNNING');
  // Squad recipients appear with the first live officer snapshot.
  await expect(
    page.getByTestId('officer-target-select').locator('option[value^="group:"]').first(),
  ).toBeAttached();
  // Plan while paused so the commander (and with it the plan capacity) cannot change mid-build.
  await page.getByTestId('pause-battle').click();
  await expect(page.getByTestId('officer-battle-status')).toHaveText('PAUSED');

  const targetOptions = await page
    .getByTestId('officer-target-select')
    .locator('option')
    .evaluateAll((opts) => opts.map((o) => (o as HTMLOptionElement).value));
  const squadOption =
    targetOptions.find((v) => v.startsWith('group:') && v !== targetOptions[0]) ?? targetOptions[0];
  const groupId = Number(squadOption.slice('group:'.length));
  await page.getByTestId('officer-target-select').selectOption(squadOption);

  // The built-in commander is Regular (ADR 0024 §1): two queued steps and one contingency.
  const builder = page.getByTestId('officer-plan-builder');
  await expect(builder).toContainText('STEPS 0/2');
  await expect(builder).toContainText('CONTINGENCIES 0/1');
  await expect(page.getByTestId('plan-issues')).toContainText('Add at least one step.');
  await expect(page.getByTestId('plan-send')).toBeDisabled();

  // Record the main queue on the map: advance, then hold at a second point.
  await page.getByTestId('plan-record-main').click();
  await page.getByTestId('order-move-advance').click();
  await clickMap(page, 140, 128);
  await page.getByTestId('order-hold-point').click();
  await clickMap(page, 160, 128);
  await expect(page.getByTestId('plan-step')).toHaveCount(2);
  await expect(page.getByTestId('plan-step').first()).toContainText('Move / Advance');
  await expect(page.getByTestId('plan-step').nth(1)).toContainText('Hold Position');
  // Recording never dispatches: no order has left the HQ yet.
  await expect(page.getByTestId('officer-order-notice')).toHaveCount(0);
  await page.getByTestId('plan-record-main').click();

  // Plan B: fall back to a rally point if casualties pass 20 %.
  await page.getByTestId('plan-add-branch').click();
  await expect(page.getByTestId('plan-add-branch')).toBeDisabled();
  await page.getByTestId('plan-branch-label').fill('Pull back to the lane');
  await page.getByTestId('plan-branch-trigger').selectOption('casualtiesExceedPercent');
  await page.getByTestId('plan-branch').getByTestId('plan-condition-value').fill('20');
  await expect(page.getByTestId('plan-issues')).toContainText('needs 1–2 steps');
  await page.getByTestId('plan-record-branch').click();
  await page.getByTestId('order-fallback-rally').click();
  await clickMap(page, 60, 128);
  await page.getByTestId('plan-record-branch').click();
  await expect(page.getByTestId('plan-branch').getByTestId('plan-step')).toHaveCount(1);

  // The draft's route is previewed on the map before it is sent.
  const field = page.getByTestId('battlefield');
  await expect
    .poll(async () => field.evaluate((el) => Number(el.dataset.planPreviewPoints ?? 0)))
    .toBe(3);
  // Every stop carries its step number on the map (1, 2 and B1).
  await expect
    .poll(async () => field.evaluate((el) => Number(el.dataset.routeStepLabels ?? 0)))
    .toBe(3);

  await expect(page.getByTestId('plan-issues')).toHaveCount(0);
  await page.getByTestId('plan-send').click();
  await expect(page.getByTestId('officer-order-notice')).toContainText('dispatched');
  await expect(page.getByTestId('officer-order-error')).toHaveCount(0);
  await expect(page.getByTestId('plan-step')).toHaveCount(0);
  await page.getByTestId('resume-battle').click();

  // The real Worker received the plan exactly as built.
  const sentPlan = await page.evaluate(() => {
    const cmd = (window.observedWorkers.at(-1)?.sent ?? []).findLast(
      (m) => m.type === 'issueOrder',
    );
    return cmd?.type === 'issueOrder' ? cmd.order : null;
  });
  // Map clicks resolve to within half a metre of the aimed point.
  const near = (x: number, y: number) => ({ x: expect.closeTo(x, 0), y: expect.closeTo(y, 0) });
  expect(sentPlan).toEqual({
    target: { kind: 'group', groupId },
    payload: { kind: 'moveAdvance', destination: near(140, 128) },
    plan: {
      steps: [
        {
          payload: { kind: 'moveAdvance', destination: near(140, 128) },
          advanceWhen: { kind: 'onArrival', radiusM: 6 },
        },
        {
          payload: { kind: 'hold', position: near(160, 128) },
          advanceWhen: { kind: 'immediate' },
        },
      ],
      contingencies: [
        {
          label: 'Pull back to the lane',
          trigger: { kind: 'casualtiesExceedPercent', percent: 20 },
          steps: [
            {
              payload: { kind: 'fallBackRally', destination: near(60, 128) },
              advanceWhen: { kind: 'onArrival', radiusM: 6 },
            },
          ],
        },
      ],
    },
  });

  // Once delivered, the squad runs the two-step plan and its route chain is drawn.
  await expect
    .poll(
      async () =>
        page.evaluate((gid) => {
          const msgs = window.observedWorkers.at(-1)?.received ?? [];
          const snap = msgs.findLast((m) => m.type === 'compactSnapshot');
          const active =
            snap?.type === 'compactSnapshot'
              ? snap.officer?.activeGroupOrders.find((a) => a.groupId === gid)
              : undefined;
          return active ? { total: active.totalSteps, index: active.activeStepIndex } : null;
        }, groupId),
      { timeout: 60_000 },
    )
    .toEqual({ total: 2, index: 0 });
  await expect
    .poll(async () => field.evaluate((el) => Number(el.dataset.routeChains ?? 0)))
    .toBeGreaterThan(0);
  await expect
    .poll(async () => field.evaluate((el) => Number(el.dataset.routeStepLabels ?? 0)))
    .toBeGreaterThanOrEqual(2);
});
