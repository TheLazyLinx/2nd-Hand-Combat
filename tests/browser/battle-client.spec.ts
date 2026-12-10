// BattleClient request bookkeeping across battle restarts (review 2026-12-09 N3). Runs in Node
// against a stand-in Worker so the race is deterministic: the real Worker drops commands for a
// replaced battle without replying, which the stand-in models by never answering. The real
// Worker path is covered by the Skirmish and Officer Mode specs.
import { expect, test } from '@playwright/test';
import { BattleClient, BattleRestartedError } from '../../apps/web/src/lib/client';
import type { Scenario, WorkerCommand, WorkerReply } from '../../apps/web/src/lib/types';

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

function client(): { client: BattleClient; worker: StandInWorker } {
  (globalThis as { Worker?: unknown }).Worker = StandInWorker;
  const c = new BattleClient(() => {});
  return { client: c, worker: StandInWorker.last! };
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
