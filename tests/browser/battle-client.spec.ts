// BattleClient request bookkeeping across battle restarts. Runs in Node
// against a stand-in Worker so the race is deterministic: the real Worker drops commands for a
// replaced battle without replying, which the stand-in models by never answering. The real
// Worker path is covered by the Skirmish and Officer Mode specs.
import { expect, test } from '@playwright/test';
import { BattleClient, BattleRestartedError } from '../../apps/web/src/lib/client';
import type {
  Deployment,
  OperationSetup,
  RegroupReport,
  Scenario,
  WorkerCommand,
  WorkerReply,
} from '../../apps/web/src/lib/types';

class StandInWorker {
  static last: StandInWorker | null = null;
  readonly posted: WorkerCommand[] = [];
  onmessage: ((event: { data: WorkerReply }) => void) | null = null;
  onerror: unknown = null;
  onmessageerror: unknown = null;
  constructor() {
    StandInWorker.last = this;
  }
  postMessage(message: WorkerCommand) {
    this.posted.push(message);
  }
  terminate() {}
  reply(data: WorkerReply) {
    this.onmessage?.({ data });
  }
}

const scenario = {} as Scenario;
const order = {
  target: { kind: 'commanderSelf' },
  payload: { kind: 'commanderMove', destination: { x: 1, y: 1 } },
} as const;

const deployment: Deployment = { doctrine: {}, groups: [], units: [] };

function client(): { client: BattleClient; worker: StandInWorker; heard: WorkerReply[] } {
  (globalThis as { Worker?: unknown }).Worker = StandInWorker;
  const heard: WorkerReply[] = [];
  const c = new BattleClient((message) => heard.push(message));
  return { client: c, worker: StandInWorker.last!, heard };
}

/** The second battles asked for so far. */
function asked(worker: StandInWorker) {
  return worker.posted.filter((m) => m.type === 'startSecondBattle');
}

test('an order request pending when the battle resets rejects at once', async () => {
  const { client: c, worker } = client();
  c.start(scenario);
  const issued = c.issueOrder(order);
  const checked = c.checkOrder(order);
  c.reset();
  await expect(issued).rejects.toBeInstanceOf(BattleRestartedError);
  await expect(checked).rejects.toBeInstanceOf(BattleRestartedError);
  expect(worker.posted.map((m) => m.type)).toEqual(['start', 'issueOrder', 'checkOrder', 'reset']);
  c.dispose();
});

test('starting a new battle rejects orders for the old battle but leaves validation pending', async () => {
  const { client: c, worker } = client();
  c.start(scenario);
  const issued = c.issueOrder(order);
  const validated = c.validate(scenario, true);
  c.start(scenario);
  await expect(issued).rejects.toBeInstanceOf(BattleRestartedError);

  const validate = worker.posted.find((m) => m.type === 'validate');
  if (validate?.type !== 'validate') throw new Error('validate was not sent');
  const validation = { ok: true } as unknown as Extract<
    WorkerReply,
    { type: 'validation' }
  >['validation'];
  worker.reply({ type: 'validation', requestId: validate.requestId, validation });
  await expect(validated).resolves.toBe(validation);
  c.dispose();
});

test('an order reply settles by request ID for the current battle', async () => {
  const { client: c, worker } = client();
  const battleId = c.start(scenario);
  const issued = c.issueOrder(order);
  const sent = worker.posted.find((m) => m.type === 'issueOrder');
  if (sent?.type !== 'issueOrder') throw new Error('issueOrder was not sent');
  worker.reply({ type: 'orderIssued', requestId: sent.requestId, battleId, seq: 4 });
  await expect(issued).resolves.toBe(4);
  c.dispose();
});

test('the second battle takes over when the Worker accepts it, and old replies are dropped', async () => {
  const { client: c, worker, heard } = client();
  const first = c.startOperation({} as OperationSetup);
  const report = c.regroup();
  const started = c.startSecondBattle(deployment);
  const [request] = asked(worker);
  expect(request.battleId).toBe(first);
  // The first battle is the current one until the Worker answers.
  worker.reply({ type: 'state', battleId: first, state: 'paused' });
  expect(heard).toHaveLength(1);

  const { requestId, nextBattleId } = request;
  worker.reply({ type: 'secondBattleStarted', requestId, battleId: nextBattleId });
  await expect(started).resolves.toBe(nextBattleId);
  await expect(report).rejects.toBeInstanceOf(BattleRestartedError);
  const asking = worker.posted.find((m) => m.type === 'regroup');
  if (asking?.type !== 'regroup') throw new Error('regroup was not sent');
  worker.reply({
    type: 'regroupReport',
    requestId: asking.requestId,
    battleId: first,
    report: {} as RegroupReport,
  });
  worker.reply({ type: 'state', battleId: first, state: 'paused' });
  expect(heard).toHaveLength(1);
  worker.reply({ type: 'state', battleId: nextBattleId, state: 'running' });
  expect(heard).toHaveLength(2);
  c.pause();
  expect(worker.posted.at(-1)).toEqual({ type: 'pause', battleId: nextBattleId });
  c.dispose();
});

test('a refused deployment leaves the first battle current, to try again', async () => {
  const { client: c, worker } = client();
  const first = c.startOperation({} as OperationSetup);
  const refused = c.startSecondBattle(deployment);
  worker.reply({
    type: 'error',
    battleId: first,
    requestId: asked(worker)[0].requestId,
    message: 'Unit placements overlap.',
  });
  await expect(refused).rejects.toThrow('Unit placements overlap.');

  const started = c.startSecondBattle(deployment);
  const again = asked(worker)[1];
  expect(again.battleId).toBe(first);
  worker.reply({
    type: 'secondBattleStarted',
    requestId: again.requestId,
    battleId: again.nextBattleId,
  });
  await expect(started).resolves.toBe(again.nextBattleId);
  c.dispose();
});

test('of two confirmations the first counts', async () => {
  const { client: c, worker } = client();
  c.startOperation({} as OperationSetup);
  const one = c.startSecondBattle(deployment);
  const two = c.startSecondBattle(deployment);
  const [{ requestId, nextBattleId }, second] = asked(worker);
  expect(second.nextBattleId).not.toBe(nextBattleId);
  worker.reply({ type: 'secondBattleStarted', requestId, battleId: nextBattleId });
  await expect(one).resolves.toBe(nextBattleId);
  await expect(two).rejects.toBeInstanceOf(BattleRestartedError);
  c.dispose();
});

test('a reset that overtakes the second battle wins', async () => {
  const { client: c, worker, heard } = client();
  c.startOperation({} as OperationSetup);
  const started = c.startSecondBattle(deployment);
  const reset = c.reset();
  await expect(started).rejects.toBeInstanceOf(BattleRestartedError);
  const [{ requestId, nextBattleId }] = asked(worker);
  // The Worker had already accepted it, and would refuse a reset that is not newer.
  expect(reset).toBeGreaterThan(nextBattleId);
  worker.reply({ type: 'secondBattleStarted', requestId, battleId: nextBattleId });
  worker.reply({ type: 'state', battleId: nextBattleId, state: 'running' });
  expect(heard).toHaveLength(0);
  worker.reply({ type: 'state', battleId: reset, state: 'setup' });
  expect(heard).toHaveLength(1);
  c.dispose();
});
