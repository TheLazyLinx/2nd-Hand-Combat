/**
 * Two linked battles in the real simulation Worker (#240): the second one starts from the finished
 * first one, a refused deployment can be corrected, stale and repeated commands do nothing, and a
 * restricted viewer learns nothing of the enemy between the battles.
 */
import { expect, test, type Page } from '@playwright/test';
import type {
  Catalog,
  Deployment,
  OperationSetup,
  Scenario,
  UnitPlacement,
  Viewer,
  WorkerCommand,
  WorkerReply,
} from '../../apps/web/src/lib/types';
import { observeWorkers, openSkirmish } from './helpers';

/** The Germans of the second battle, whom nothing in the break may give away. */
const RESERVE = { group: 7001, name: 'Hidden reserve', men: [7101, 7102, 7103] };
const FRENCH = [1, 2, 3, 4, 5, 6, 7, 8];
const AS_FRENCH: Viewer = { kind: 'faction', factionId: 0 };

type Reply<T extends WorkerReply['type']> = Extract<WorkerReply, { type: T }>;

declare global {
  interface Window {
    operationWorker: { worker: Worker; received: WorkerReply[] };
  }
}

/** Eight Frenchmen hold a post for ten seconds against a German close by, then against three more. */
function operation(factions: Catalog['defaultFactions']): OperationSetup {
  const man = (id: number, faction: number, group: number, x: number, y: number): UnitPlacement =>
    ({
      id,
      faction,
      group,
      position: { x, y },
      definitionId: faction === 0 ? 'fr-infantry-1914' : 'de-infantry-1914',
      doctrine: {},
    }) as UnitPlacement;
  const french = FRENCH.map((id) => man(id, 0, 1, 20.5, 20.5 + 3 * id));
  const battle = (enemy: UnitPlacement[], id: number, name: string) =>
    ({
      seed: 42,
      timeLimit: 10,
      factions,
      groups: [
        { id: 1, name: 'Section', faction: 0, parent: null, leader: null, doctrine: {} },
        { id, name, faction: 1, parent: null, leader: null, doctrine: {} },
      ],
      loadouts: [],
      objectiveZones: [
        {
          id: 1,
          name: 'The post',
          shape: { kind: 'rect', x: 10, y: 20, width: 15, height: 30 },
          holdSeconds: 60,
          initialOwner: 0,
        },
      ],
      map: {
        width: 120,
        height: 60,
        surfaces: Array(120 * 60).fill('open'),
        elevations: Array(121 * 61).fill(0),
        obstacles: [],
        patrol: [
          { x: 20.5, y: 30.5 },
          { x: 100.5, y: 30.5 },
        ],
      },
      units: [...french, ...enemy],
    }) as unknown as Scenario;
  const reserve = RESERVE.men.map((id, i) => man(id, 1, RESERVE.group, 110.5, 20.5 + 8 * i));
  return {
    faction: 0,
    first: battle([man(901, 1, 91, 32.5, 32.5)], 91, 'Outpost'),
    second: battle(reserve, RESERVE.group, RESERVE.name),
    lateGroups: [],
    mapShift: 0,
    deploymentAreas: [{ kind: 'rect', x: 0, y: 0, width: 40, height: 60 }],
  };
}

const post = (page: Page, command: WorkerCommand) =>
  page.evaluate((c) => window.operationWorker.worker.postMessage(c), command);

/** Everything the Worker has sent since it was ready, without the frames' transferred bytes. */
const received = (page: Page) =>
  page.evaluate(() =>
    window.operationWorker.received.map((m) =>
      m.type === 'compactSnapshot'
        ? { ...m, buffer: null, units: window.decodeFrame(m)?.units }
        : m,
    ),
  );

/** The first reply of `type`, for `requestId` if given, once it has come. */
async function reply<T extends WorkerReply['type']>(page: Page, type: T, requestId?: number) {
  const handle = await page.waitForFunction(
    ([wanted, id]) =>
      window.operationWorker.received.find(
        (m) => m.type === wanted && (id === undefined || ('requestId' in m && m.requestId === id)),
      ),
    [type, requestId] as const,
  );
  return (await handle.jsonValue()) as Reply<T>;
}

/** Waits until the Worker has handled everything sent so far. */
async function settled(page: Page, requestId: number) {
  const scenario = {} as Scenario;
  await post(page, { type: 'validate', requestId, scenario, forStart: false });
  await page.waitForFunction(
    (id) => window.operationWorker.received.some((m) => 'requestId' in m && m.requestId === id),
    requestId,
  );
}

/** Fights the first battle, number 1, to its end, and returns the report on it, request 1. */
async function fightFirst(page: Page, viewer?: Viewer) {
  await observeWorkers(page);
  await openSkirmish(page);
  const factions = await page.evaluate(() => {
    const worker = new Worker(window.observedWorkers.at(-1)!.url, { type: 'module' });
    const received: WorkerReply[] = [];
    window.operationWorker = { worker, received };
    return new Promise<Catalog['defaultFactions']>((resolve) => {
      worker.addEventListener('message', ({ data }: MessageEvent<WorkerReply>) => {
        // The catalog is large, and copying it out of the page takes seconds.
        if (data.type === 'ready') resolve(data.catalog.defaultFactions);
        else received.push(data);
      });
      worker.postMessage({ type: 'initialize' });
    });
  });
  await post(page, {
    type: 'startOperation',
    battleId: 1,
    operation: operation(factions),
    speed: 4,
    ...(viewer ? { viewer } : {}),
  });
  await reply(page, 'result');
  await post(page, { type: 'regroup', requestId: 1, battleId: 1 });
  const { report } = await reply(page, 'regroupReport', 1);
  expect(report.verdict).toEqual({ kind: 'goesOn', secured: true });
  return { report, deployment: report.deployment! };
}

function second(requestId: number, nextBattleId: number, deployment: Deployment): WorkerCommand {
  return { type: 'startSecondBattle', requestId, battleId: 1, nextBattleId, deployment, speed: 4 };
}

test('the second battle starts from the first, after a refused try @smoke', async ({ page }) => {
  const { report, deployment } = await fightFirst(page);
  expect(report.result.winner).toBe(0);
  expect(report.squads).toHaveLength(1);

  const outside = structuredClone(deployment);
  outside.units[0].position = { x: -5, y: 5 };
  await post(page, second(2, 2, outside));
  const refusal = await reply(page, 'error', 2);
  expect(refusal.battleId).toBe(1);
  expect(refusal.message).toContain('Soldier #1 is outside the deployment area');

  const moved = structuredClone(deployment);
  moved.units[0].position = { x: 5.5, y: 5.5 };
  await post(page, second(3, 3, moved));
  expect((await reply(page, 'secondBattleStarted', 3)).battleId).toBe(3);
  await settled(page, 4);

  const replies = await received(page);
  const accepted = replies.findIndex((m) => m.type === 'secondBattleStarted');
  // Every reply from here on is the new battle's, and its first frame is its very start.
  const after = replies.slice(accepted).filter((m) => 'battleId' in m);
  expect(after.every((m) => 'battleId' in m && m.battleId === 3)).toBe(true);
  const frame = after.find((m) => m.type === 'compactSnapshot') as unknown as {
    tick: number;
    result: unknown;
    units: { id: number; position: { x: number; y: number } }[];
  };
  expect(frame.tick).toBe(0);
  expect(frame.result).toBeNull();
  const ids = [...deployment.units.map((u) => u.id), ...RESERVE.men];
  expect(frame.units.map((u) => u.id).sort((a, b) => a - b)).toEqual(ids.sort((a, b) => a - b));
  const man = frame.units.find((u) => u.id === moved.units[0].id)!;
  expect(man.position).toEqual({ x: 5.5, y: 5.5 });
});

test('a repeated confirmation and commands for the first battle do nothing', async ({ page }) => {
  const { deployment } = await fightFirst(page);
  await post(page, second(2, 2, deployment));
  await post(page, second(3, 3, deployment));
  await post(page, { type: 'regroup', requestId: 4, battleId: 1 });
  await post(page, { type: 'inspect', battleId: 1, unitId: 1 });
  await post(page, { type: 'stop', battleId: 1 });
  await settled(page, 5);

  const replies = await received(page);
  expect(replies.filter((m) => m.type === 'secondBattleStarted')).toHaveLength(1);
  const settledIds = replies.flatMap((m) => ('requestId' in m ? [m.requestId] : []));
  expect(settledIds).toEqual([1, 2, 5]);
  expect(replies.filter((m) => m.type === 'result')).toHaveLength(1);
  // The second battle is the last: nothing follows it.
  await post(page, { type: 'regroup', requestId: 6, battleId: 2 });
  expect((await reply(page, 'error', 6)).message).toContain('No second battle follows');
});

test('a reset in the break ends the operation', async ({ page }) => {
  const { deployment } = await fightFirst(page);
  await post(page, { type: 'reset', battleId: 2 });
  await post(page, second(2, 3, deployment));
  await post(page, { type: 'regroup', requestId: 3, battleId: 2 });
  expect((await reply(page, 'error', 3)).message).toContain('No battle has been started');
  const replies = await received(page);
  expect(replies.some((m) => m.type === 'secondBattleStarted')).toBe(false);
  expect(replies.filter((m) => m.type === 'state').at(-1)).toMatchObject({ state: 'setup' });
});

test('a side learns nothing of the enemy in the break', async ({ page }) => {
  const { report, deployment } = await fightFirst(page, AS_FRENCH);
  expect(report.result.factions).toEqual([]);
  expect(deployment.units.every((u) => u.faction === 0)).toBe(true);
  expect(deployment.groups.map((g) => g.id)).toEqual([1]);
  // The replayed last frame, and a look at a German.
  await post(page, { type: 'setViewer', battleId: 1, viewer: AS_FRENCH });
  await post(page, { type: 'inspect', battleId: 1, unitId: 901 });
  await settled(page, 2);

  const replies = await received(page);
  const results = replies.flatMap((m) =>
    (m.type === 'result' || m.type === 'compactSnapshot') && m.result ? [m.result] : [],
  );
  expect(results.length).toBeGreaterThanOrEqual(3);
  for (const result of results) expect(result.factions).toEqual([]);
  expect(replies.some((m) => m.type === 'unitInventory')).toBe(false);
  const text = JSON.stringify(replies);
  expect(text).not.toContain(RESERVE.name);
  for (const id of [RESERVE.group, ...RESERVE.men]) expect(text).not.toContain(`:${id}`);

  // A man put exactly where a hidden German waits is refused for being out of bounds, no more.
  const onTop = structuredClone(deployment);
  onTop.units[0].position = { x: 110.5, y: 20.5 };
  await post(page, second(4, 3, onTop));
  const { message } = await reply(page, 'error', 4);
  expect(message).toBe('Soldier #1 is outside the deployment area.');

  // The defence starts under the same restriction, with the reserve out of sight or merely seen.
  await post(page, { ...second(3, 2, deployment), viewer: AS_FRENCH } as WorkerCommand);
  await reply(page, 'secondBattleStarted', 3);
  const next = (await received(page)).filter((m) => m.type === 'compactSnapshot').at(-1);
  expect(next).toMatchObject({ battleId: 2, viewerIsAllSeeing: false });
});
