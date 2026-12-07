import type {
  OrderInput,
  PlaybackSpeed,
  Scenario,
  ScenarioAnalysis,
  Validation,
  Viewer,
  WorkerCommand,
  WorkerReply,
} from './types';

interface PendingRequest {
  resolve: (value: never) => void;
  reject: (reason: Error) => void;
  timer: ReturnType<typeof setTimeout>;
}

export class BattleClient {
  private worker: Worker;
  private battleId = 0;
  private requestId = 0;
  private disposed = false;
  private pending = new Map<number, PendingRequest>();

  constructor(private readonly onMessage: (message: WorkerReply) => void) {
    this.worker = new Worker(new URL('../worker.ts', import.meta.url), { type: 'module' });
    this.worker.onmessage = (event: MessageEvent<WorkerReply>) => {
      if (this.disposed) return;
      const message = event.data;
      if (
        'battleId' in message &&
        message.battleId !== undefined &&
        message.battleId !== this.battleId
      )
        return;
      if (message.type === 'validation') {
        const pending = this.take(message.requestId);
        pending?.resolve(message.validation as never);
      } else if (message.type === 'analysis') {
        this.take(message.requestId)?.resolve(message.analysis as never);
      } else if (message.type === 'orderIssued') {
        this.take(message.requestId)?.resolve(message.seq as never);
      } else if (message.type === 'orderChecked') {
        this.take(message.requestId)?.resolve(message.refusal as never);
      } else if (message.type === 'error' && message.requestId !== undefined) {
        this.take(message.requestId)?.reject(new Error(message.message));
      } else {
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

  private send(message: WorkerCommand) {
    if (this.disposed) throw new Error('This simulation session has been closed.');
    this.worker.postMessage(message);
  }

  initialize() {
    this.send({ type: 'initialize' });
  }

  validate(scenario: Scenario, forStart: boolean): Promise<Validation> {
    if (this.disposed) return Promise.reject(new Error('This simulation session has been closed.'));
    const requestId = ++this.requestId;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.take(requestId)?.reject(
          new Error('The simulation did not respond to validation. Reopen Skirmish to retry.'),
        );
      }, 10_000);
      this.pending.set(requestId, { resolve, reject, timer });
      this.send({ type: 'validate', requestId, scenario, forStart });
    });
  }

  analyze(scenario: Scenario, revision: number): Promise<ScenarioAnalysis> {
    if (this.disposed) return Promise.reject(new Error('This simulation session has been closed.'));
    const requestId = ++this.requestId;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.take(requestId)?.reject(new Error('The simulation did not respond to analysis.'));
      }, 10_000);
      this.pending.set(requestId, { resolve, reject, timer });
      this.send({ type: 'analyze', requestId, revision, scenario });
    });
  }

  start(
    scenario: Scenario,
    options?: {
      compact?: boolean;
      viewer?: Viewer;
      speed?: PlaybackSpeed;
      pauseOnContact?: boolean;
    },
  ) {
    this.send({
      type: 'start',
      battleId: ++this.battleId,
      scenario,
      ...(options?.compact !== undefined ? { compact: options.compact } : {}),
      ...(options?.viewer !== undefined ? { viewer: options.viewer } : {}),
      ...(options?.speed !== undefined ? { speed: options.speed } : {}),
      ...(options?.pauseOnContact !== undefined ? { pauseOnContact: options.pauseOnContact } : {}),
    });
    return this.battleId;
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
    if (this.disposed) return Promise.reject(new Error('This simulation session has been closed.'));
    if (this.battleId === 0) return Promise.reject(new Error('No battle has been started.'));
    const requestId = ++this.requestId;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.take(requestId)?.reject(new Error('The simulation did not acknowledge the order.'));
      }, 10_000);
      this.pending.set(requestId, { resolve, reject, timer });
      this.send({ type: 'issueOrder', requestId, battleId: this.battleId, order });
    });
  }

  /** Rust's refusal for `order` (`null` when it would be accepted); nothing is queued. */
  checkOrder(order: OrderInput): Promise<string | null> {
    if (this.disposed) return Promise.reject(new Error('This simulation session has been closed.'));
    if (this.battleId === 0) return Promise.reject(new Error('No battle has been started.'));
    const requestId = ++this.requestId;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.take(requestId)?.reject(new Error('The simulation did not check the order.'));
      }, 10_000);
      this.pending.set(requestId, { resolve, reject, timer });
      this.send({ type: 'checkOrder', requestId, battleId: this.battleId, order });
    });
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
    this.send({ type: 'reset', battleId: ++this.battleId });
    return this.battleId;
  }

  dispose() {
    if (this.disposed) return;
    this.disposed = true;
    for (const id of this.pending.keys())
      this.take(id)?.reject(new Error('The simulation session was closed.'));
    this.worker.terminate();
  }
}
