/**
 * `BattleClient`: the only owner of the simulation Worker (ESLint enforces this). It sends
 * `WorkerCommand`s, routes `WorkerReply`s, and turns request/reply pairs into promises.
 *
 * Invariants: every request settles exactly once (reply, error, timeout, restart, or dispose);
 * replies to requests settle by request ID; other replies for a replaced battle are dropped. No two
 * battles share an ID, also when a reset overtakes the start of a second battle.
 */
import type {
  Deployment,
  OperationSetup,
  OrderInput,
  PlaybackSpeed,
  RegroupReport,
  Scenario,
  ScenarioAnalysis,
  StartOptions,
  Validation,
  Viewer,
  WorkerCommand,
  WorkerReply,
} from './types';

/** Rejects a battle-scoped request whose battle was replaced by `start` or `reset`. */
export class BattleRestartedError extends Error {
  constructor() {
    super('The battle was restarted before the simulation answered.');
    this.name = 'BattleRestartedError';
  }
}

const REQUEST_TIMEOUT_MS = 10_000;

interface PendingRequest {
  resolve: (value: never) => void;
  reject: (reason: Error) => void;
  timer: ReturnType<typeof setTimeout>;
  /** The battle an order request targets; `undefined` for validation and analysis. */
  battleId: number | undefined;
}

export class BattleClient {
  private worker: Worker;
  private battleId = 0;
  /** The newest battle ID given out. A second battle that is refused never uses its own. */
  private lastBattleId = 0;
  private requestId = 0;
  private disposed = false;
  private pending = new Map<number, PendingRequest>();

  constructor(private readonly onMessage: (message: WorkerReply) => void) {
    this.worker = new Worker(new URL('../worker.ts', import.meta.url), { type: 'module' });
    this.worker.onmessage = (event: MessageEvent<WorkerReply>) => {
      if (this.disposed) return;
      const message = event.data;
      // Replies to requests settle by request ID alone; `start` and `reset` already rejected
      // any order request whose battle they replaced, so a stale reply finds nothing pending.
      if (message.type === 'validation') {
        this.take(message.requestId)?.resolve(message.validation as never);
      } else if (message.type === 'analysis') {
        this.take(message.requestId)?.resolve(message.analysis as never);
      } else if (message.type === 'orderIssued') {
        this.take(message.requestId)?.resolve(message.seq as never);
      } else if (message.type === 'orderChecked') {
        this.take(message.requestId)?.resolve(message.refusal as never);
      } else if (message.type === 'regroupReport') {
        this.take(message.requestId)?.resolve(message.report as never);
      } else if (message.type === 'secondBattleStarted') {
        const pending = this.take(message.requestId);
        // A reset or a new start has overtaken it: the Worker is about to replace it.
        if (!pending) return;
        this.battleId = message.battleId;
        this.rejectReplacedBattleRequests();
        pending.resolve(message.battleId as never);
      } else if (message.type === 'error' && message.requestId !== undefined) {
        this.take(message.requestId)?.reject(new Error(message.message));
      } else if (
        !('battleId' in message) ||
        message.battleId === undefined ||
        message.battleId === this.battleId
      ) {
        this.onMessage(message);
      }
    };
    this.worker.onerror = (event) => {
      event.preventDefault();
      this.fail(event.message || 'The simulation Worker failed to load.');
    };
    this.worker.onmessageerror = () => this.fail('The simulation sent an unreadable message.');
  }

  private take(id: number) {
    const pending = this.pending.get(id);
    if (pending) clearTimeout(pending.timer);
    this.pending.delete(id);
    return pending;
  }

  private fail(message: string) {
    if (this.disposed) return;
    for (const id of this.pending.keys()) this.take(id)?.reject(new Error(message));
    this.onMessage({ type: 'error', message });
    this.dispose();
  }

  /**
   * Sends the command built for a fresh request ID and resolves with its reply. Rejects after
   * `REQUEST_TIMEOUT_MS` with `timeoutMessage`, and, for a `battleScoped` request, as soon as a
   * newer battle starts or resets (the Worker drops commands for replaced battles unanswered).
   */
  private request<T>(
    build: (requestId: number) => WorkerCommand,
    timeoutMessage: string,
    battleScoped: boolean,
  ): Promise<T> {
    if (this.disposed) return Promise.reject(new Error('This simulation session has been closed.'));
    const requestId = ++this.requestId;
    return new Promise<T>((resolve, reject) => {
      const timer = setTimeout(() => {
        this.take(requestId)?.reject(new Error(timeoutMessage));
      }, REQUEST_TIMEOUT_MS);
      this.pending.set(requestId, {
        resolve: resolve as (value: never) => void,
        reject,
        timer,
        battleId: battleScoped ? this.battleId : undefined,
      });
      this.send(build(requestId));
    });
  }

  /** Rejects every pending order request for a battle other than the current one. */
  private rejectReplacedBattleRequests() {
    for (const [id, pending] of this.pending) {
      if (pending.battleId !== undefined && pending.battleId !== this.battleId) {
        this.take(id)?.reject(new BattleRestartedError());
      }
    }
  }

  private send(message: WorkerCommand) {
    if (this.disposed) throw new Error('This simulation session has been closed.');
    this.worker.postMessage(message);
  }

  initialize() {
    this.send({ type: 'initialize' });
  }

  validate(scenario: Scenario, forStart: boolean): Promise<Validation> {
    return this.request(
      (requestId) => ({ type: 'validate', requestId, scenario, forStart }),
      'The simulation did not respond to validation. Reopen Skirmish to retry.',
      false,
    );
  }

  analyze(scenario: Scenario, revision: number): Promise<ScenarioAnalysis> {
    return this.request(
      (requestId) => ({ type: 'analyze', requestId, revision, scenario }),
      'The simulation did not respond to analysis.',
      false,
    );
  }

  /** Gives up the current battle for a new one, and returns the new one's ID. */
  private nextBattle(): number {
    this.battleId = ++this.lastBattleId;
    this.rejectReplacedBattleRequests();
    return this.battleId;
  }

  start(scenario: Scenario, options: StartOptions = {}) {
    const battleId = this.nextBattle();
    this.send({ type: 'start', battleId, scenario, ...options });
    return battleId;
  }

  /** Starts the first battle of an operation; `regroup` and `startSecondBattle` follow it. */
  startOperation(operation: OperationSetup, options: StartOptions = {}) {
    const battleId = this.nextBattle();
    this.send({ type: 'startOperation', battleId, operation, ...options });
    return battleId;
  }

  /** What the viewer may know of the break, once the first battle of an operation is over. */
  regroup(): Promise<RegroupReport> {
    if (this.battleId === 0) return Promise.reject(new Error('No battle has been started.'));
    const battleId = this.battleId;
    return this.request(
      (requestId) => ({ type: 'regroup', requestId, battleId }),
      'The simulation did not report on the battle.',
      true,
    );
  }

  /**
   * Starts the second battle of an operation and resolves with its ID. When `deployment` is
   * refused, the first battle stays, so it can be corrected and sent again. Of two calls at once,
   * the first to be accepted counts and the other is rejected.
   */
  startSecondBattle(deployment: Deployment, options: StartOptions = {}): Promise<number> {
    if (this.battleId === 0) return Promise.reject(new Error('No battle has been started.'));
    const battleId = this.battleId;
    const nextBattleId = ++this.lastBattleId;
    return this.request(
      (requestId) => ({
        type: 'startSecondBattle',
        requestId,
        battleId,
        nextBattleId,
        deployment,
        ...options,
      }),
      'The simulation did not start the second battle.',
      true,
    );
  }

  setViewer(viewer: Viewer) {
    if (this.battleId === 0) return;
    this.send({ type: 'setViewer', battleId: this.battleId, viewer });
  }

  setSpeed(speed: PlaybackSpeed) {
    if (this.battleId === 0) return;
    this.send({ type: 'setSpeed', battleId: this.battleId, speed });
  }

  setPauseOnContact(enabled: boolean) {
    if (this.battleId === 0) return;
    this.send({ type: 'setPauseOnContact', battleId: this.battleId, enabled });
  }

  issueOrder(order: OrderInput): Promise<number> {
    if (this.battleId === 0) return Promise.reject(new Error('No battle has been started.'));
    const battleId = this.battleId;
    return this.request(
      (requestId) => ({ type: 'issueOrder', requestId, battleId, order }),
      'The simulation did not acknowledge the order.',
      true,
    );
  }

  /** Rust's refusal for `order` (`null` when it would be accepted); nothing is queued. */
  checkOrder(order: OrderInput): Promise<string | null> {
    if (this.battleId === 0) return Promise.reject(new Error('No battle has been started.'));
    const battleId = this.battleId;
    return this.request(
      (requestId) => ({ type: 'checkOrder', requestId, battleId, order }),
      'The simulation did not check the order.',
      true,
    );
  }

  inspect(unitId: number | null) {
    if (this.battleId === 0) return;
    this.send({ type: 'inspect', battleId: this.battleId, unitId });
  }

  pause() {
    this.send({ type: 'pause', battleId: this.battleId });
  }
  resume() {
    this.send({ type: 'resume', battleId: this.battleId });
  }
  stop() {
    this.send({ type: 'stop', battleId: this.battleId });
  }

  reset() {
    const battleId = this.nextBattle();
    this.send({ type: 'reset', battleId });
    return battleId;
  }

  dispose() {
    if (this.disposed) return;
    this.disposed = true;
    for (const id of this.pending.keys())
      this.take(id)?.reject(new Error('The simulation session was closed.'));
    this.worker.terminate();
  }
}
