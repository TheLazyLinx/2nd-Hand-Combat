// What Shift adds an order after (#276): a waypoint stays until the squad's leader is known to be
// there, not when a straggler or a routing man is (#310), and a section's order wipes what its
// squads were told before (#334). The first tests are pure; the last runs over the real Worker.
import { expect, test, type Page } from '@playwright/test';
import { COMPACT_LAYOUT } from '../../apps/web/src/generated/sim-types';
import { CompactSnapshotView } from '../../apps/web/src/lib/compact-snapshot';
import { stackedStep, stepsInHand, type GivenOrder } from '../../apps/web/src/lib/order-queue';
import { placesAbreast, type MarchContext } from '../../apps/web/src/lib/squad-march';
import type {
  ActiveGroupOrderSnapshot,
  Behavior,
  Doctrine,
  GroupSnapshot,
  MoraleStateKind,
  OfficerSnapshot,
  OrderInput,
  Point,
  Scenario,
  WorkerCommand,
} from '../../apps/web/src/lib/types';
import { mapPosition, observeWorkers } from './helpers';

interface Man {
  id: number;
  group: number;
  at: Point;
  behavior?: Behavior;
  morale?: MoraleStateKind;
}

const DOCTRINE = { formation: 'line', formationSpacing: 0 } as unknown as Doctrine;

/** The battle `men` are in, as the viewer's frame shows it, with `leaders` leading their groups. */
function march(men: Man[], groups: [id: number, parent: number | null][], leaders: number[][]) {
  const O = COMPACT_LAYOUT.offset;
  const buffer = new ArrayBuffer(COMPACT_LAYOUT.unitBytes * men.length);
  const view = new DataView(buffer);
  men.forEach((man, i) => {
    const base = i * COMPACT_LAYOUT.unitBytes;
    view.setFloat64(base + O.x, man.at.x, true);
    view.setFloat64(base + O.y, man.at.y, true);
    view.setFloat64(base + O.hp, 100, true);
    view.setUint32(base + O.id, man.id, true);
    view.setUint8(base + O.behavior, COMPACT_LAYOUT.behaviors.indexOf(man.behavior ?? 'defending'));
    view.setUint8(base + O.morale, COMPACT_LAYOUT.moraleStates.indexOf(man.morale ?? 'steady'));
  });
  const cues = leaders.map(
    ([groupId, leaderId]) => ({ groupId, leaderId, formation: 'line' }) as GroupSnapshot,
  );
  const frame = new CompactSnapshotView(100, 5, men.length, buffer, null, [], [], [], null, cues);
  const scenario = {
    map: { width: 200, height: 200 },
    factions: [{ id: 0, name: 'France', doctrine: {} }],
    groups: groups.map(([id, parent]) => ({
      id,
      parent,
      faction: 0,
      name: `#${id}`,
      doctrine: {},
    })),
    units: men.map(({ id, group, at }) => ({ id, group, faction: 0, position: at })),
  } as unknown as Scenario;
  return { scenario, frame, defaultDoctrine: DOCTRINE } satisfies MarchContext;
}

const MOVE = stackedStep({ kind: 'moveAdvance', destination: { x: 50, y: 50 } });
const given: GivenOrder = { steps: [MOVE], contingencies: [], tick: 0 };
const HOME = { x: 20, y: 50 };
const THERE = { x: 50, y: 50 };

/** The steps still in hand for squad 1, given one move to (50, 50). */
const inHand = (ctx: MarchContext, officer: OfficerSnapshot | null = null) =>
  stepsInHand(ctx, officer, 1, given).length;

test('a routing man or a straggler at the waypoint does not finish it (#310)', () => {
  const squad = (follower: Partial<Man>, second: Point = HOME) =>
    march(
      [
        { id: 1, group: 1, at: HOME },
        { id: 2, group: 1, at: second },
        { id: 3, group: 1, at: THERE, ...follower },
      ],
      [[1, null]],
      [[1, 1]],
    );
  expect(inHand(squad({ behavior: 'routing', morale: 'broken' }))).toBe(1);
  // A steady straggler there is no sign that the squad is.
  expect(inHand(squad({}))).toBe(1);
  // Nor is one who fled or died.
  expect(inHand(squad({ behavior: 'fled' }))).toBe(1);
  expect(inHand(squad({ behavior: 'dead' }))).toBe(1);
  // Its leader is: then the waypoint is done.
  const arrived = march(
    [
      { id: 1, group: 1, at: THERE },
      { id: 2, group: 1, at: HOME },
    ],
    [[1, null]],
    [[1, 1]],
  );
  expect(inHand(arrived)).toBe(0);
  // A squad with no leader able to lead has not arrived.
  const leaderless = march(
    [{ id: 1, group: 1, at: THERE, morale: 'broken' }],
    [[1, null]],
    [[1, 1]],
  );
  expect(inHand(leaderless)).toBe(1);
});

test('a reported arrival finishes the waypoint, a single order once given does not (#310)', () => {
  const away = march([{ id: 1, group: 1, at: HOME }], [[1, null]], [[1, 1]]);
  const reported = (lastStepDone: boolean, step = MOVE): OfficerSnapshot =>
    ({
      inTransitOrders: [],
      activeGroupOrders: [
        {
          groupId: 1,
          knownTick: 80,
          deliveredTick: 10,
          activeStepIndex: 0,
          totalSteps: 1,
          remainingSteps: [step],
          lastStepDone,
        } as Partial<ActiveGroupOrderSnapshot>,
      ],
    }) as unknown as OfficerSnapshot;
  expect(inHand(away, reported(false))).toBe(1);
  expect(inHand(away, reported(true))).toBe(0);
  // Rust carries a single manoeuvre out at once: "done" then says nothing of where the squad is.
  expect(inHand(away, reported(true, { ...MOVE, advanceWhen: { kind: 'immediate' } }))).toBe(1);
});

test('a platoon has arrived when the middle of its squad leaders has (#310)', () => {
  // Officer 1 alone in group 10, over squads 11–13 of two men each.
  const platoon = (xs: number[], routing = false) =>
    march(
      [
        { id: 1, group: 10, at: HOME },
        ...xs.flatMap((x, i) => [
          { id: 10 * (i + 1), group: 11 + i, at: { x, y: 50 } },
          { id: 10 * (i + 1) + 1, group: 11 + i, at: { x: 5, y: 50 } },
        ]),
        ...(routing ? [{ id: 99, group: 11, at: THERE, behavior: 'routing' as const }] : []),
      ],
      [
        [10, null],
        [11, 10],
        [12, 10],
        [13, 10],
      ],
      [
        [10, 1],
        [11, 10],
        [12, 20],
        [13, 30],
      ],
    );
  const left = (ctx: MarchContext) => stepsInHand(ctx, null, 10, given).length;
  expect(left(platoon([40, 50, 60]))).toBe(0);
  expect(left(platoon([10, 15, 20], true))).toBe(1);
});

test('squads are lined up by their men who can fight, not by those running off (#310)', () => {
  const ctx = march(
    [
      { id: 1, group: 1, at: { x: 20, y: 20 } },
      { id: 2, group: 1, at: { x: 20, y: 20 } },
      { id: 3, group: 1, at: { x: 20, y: 100 }, behavior: 'routing', morale: 'broken' },
      { id: 4, group: 2, at: { x: 20, y: 40 } },
    ],
    [
      [1, null],
      [2, null],
    ],
    [
      [1, 1],
      [2, 4],
    ],
  );
  const places = placesAbreast(ctx, [1, 2], { x: 80, y: 30 });
  expect(places.get(1)!.y).toBeLessThan(places.get(2)!.y);
});

test.describe('over the Worker', () => {
  test.use({ viewport: { width: 1280, height: 720 } });
  test.beforeEach(async ({ page }) => observeWorkers(page));

  const orders = (page: Page) =>
    page.evaluate(() =>
      window.observedWorkers
        .at(-1)!
        .sent.flatMap((m: WorkerCommand) => (m.type === 'issueOrder' ? [m.order] : [])),
    ) as Promise<OrderInput[]>;

  async function rightClick(page: Page, x: number, y: number, modifiers: 'Shift'[] = []) {
    const { position } = await mapPosition(page, x, y);
    const canvas = page.getByTestId('battlefield').locator('canvas');
    await canvas.click({ position, button: 'right', modifiers });
  }

  /** Lets the battle run until squad 2's order line matches `line`, then pauses it. */
  async function runUntil(page: Page, line: RegExp) {
    await page.keyboard.press('Space');
    await expect(page.getByTestId('squad-strip-order-2')).toHaveText(line, { timeout: 30_000 });
    await page.keyboard.press('Space');
    await expect(page.getByTestId('officer-battle-status')).toHaveText('PAUSED');
  }

  test('Shift after a section revoked its orders sends a squad only the new step (#334)', async ({
    page,
  }) => {
    await page.goto('/');
    await page.getByTestId('featured-officer').click();
    await page.getByTestId('start-battle').click();
    await page.getByTestId('pause-battle').click();
    await expect(page.getByTestId('officer-battle-status')).toHaveText('PAUSED');

    await page.getByTestId('squad-strip-2').click();
    await rightClick(page, 145, 128);
    await expect.poll(async () => (await orders(page)).length).toBe(1);
    await runUntil(page, /^Move/);

    await page.getByTestId('squad-strip-1').click();
    await page.getByTestId('order-cancel').click();
    await expect.poll(async () => (await orders(page)).length).toBe(2);
    expect((await orders(page))[1].target).toEqual({ kind: 'group', groupId: 1 });
    await runUntil(page, /Own doctrine/);

    await page.getByTestId('squad-strip-2').click();
    await page.keyboard.down('Shift');
    await rightClick(page, 180, 128, ['Shift']);
    await page.keyboard.up('Shift');
    await expect.poll(async () => (await orders(page)).length).toBe(3);
    const queued = (await orders(page))[2];
    expect(queued.target).toEqual({ kind: 'group', groupId: 2 });
    const steps = queued.plan?.steps ?? [];
    expect(steps).toHaveLength(1);
    const to = steps[0].payload.kind === 'moveAdvance' ? steps[0].payload.destination : null;
    expect(Math.hypot(to!.x - 180, to!.y - 128)).toBeLessThan(0.5);
    expect(queued.plan?.contingencies).toEqual([]);
  });
});
