/**
 * The simulation Web Worker: the only owner of the generated WASM and of `WasmBattle`. It runs
 * the fixed-step pump (pacing in `lib/worker-pacing.ts`), publishes transferable compact frames
 * (parsed in `lib/worker-frame.ts`) for every battle, and answers `WorkerCommand`s with
 * `WorkerReply`s.
 *
 * Invariants: presentation never changes outcomes (viewer, speed and pause only choose what is
 * published and when); every Rust object read here is freed; stale battle IDs are ignored.
 */
import init, {
  analyze_scenario_json,
  catalog_json,
  validate_scenario_json,
  WasmBattle,
} from './generated/wasm/sim_wasm';
import wasmUrl from './generated/wasm/sim_wasm_bg.wasm?url';
import { COMPACT_UNIT_BYTES, compactHasAnyTarget } from './lib/compact-snapshot';
import type {
  BattleResult,
  Catalog,
  PlaybackSpeed,
  RegroupReport,
  ScenarioAnalysis,
  StartOptions,
  Validation,
  WorkerCommand,
  WorkerReply,
} from './lib/types';
import {
  accrue,
  LagTracker,
  MAX_PUMP_COMPUTE_MS,
  shouldPublish,
  STEP_MS,
  StepTimingTracker,
} from './lib/worker-pacing';
import { readFrame, readInspection } from './lib/worker-frame';

const VALID_SPEEDS = new Set<number>([0.5, 1, 2, 4]);
/** Commands without a request ID that a sound battle may turn down. */
const REFUSABLE = new Set<WorkerCommand['type']>(['setViewer', 'setSpeed', 'resume']);

let initialized = false;
let battle: WasmBattle | undefined;
let battleId = 0;
let running = false;
let playbackSpeed: PlaybackSpeed = 1;
let pauseOnContact = false;
let contactAutoPaused = false;
let viewerIsAllSeeing = true;
let inspectedUnitId: number | null = null;
let inspectedInventoryVersion = 0;
let previousTime = 0;
let accumulator = 0;
let emittedResult = false;
let lastPublishedTick = 0;
let lastPublishWallMs = 0;
let timer: ReturnType<typeof setInterval> | undefined;
const stepTiming = new StepTimingTracker();
const send = (message: WorkerReply) => self.postMessage(message);
const lag = new LagTracker((behindRealTime) =>
  send({ type: 'performance', battleId, behindRealTime }),
);

function autoPauseIfContact(hasContact: boolean, tick: number) {
  if (!running || emittedResult || !pauseOnContact || contactAutoPaused || tick === 0) return;
  if (!hasContact) return;
  contactAutoPaused = true;
  stop();
  send({ type: 'state', battleId, state: 'paused', reason: 'contact' });
}

function stop() {
  running = false;
  accumulator = 0;
  lag.clear();
  if (timer !== undefined) clearInterval(timer);
  timer = undefined;
}

function finishIfResult(result: BattleResult | null) {
  if (result && !emittedResult) {
    emittedResult = true;
    stop();
    send({ type: 'result', battleId, result });
  }
}

function publish() {
  if (!battle) throw new Error('No battle has been started.');
  const tick = battle.tick();
  const elapsed = battle.elapsed();
  const resultJson = battle.result_json();
  const result = resultJson ? (JSON.parse(resultJson) as BattleResult) : null;
  // One Rust call builds every viewer-filtered part from a single fog visibility pass.
  const {
    bytes,
    impacts,
    viewerContacts,
    groups,
    objectives,
    terrainDelta,
    emplacedWeapons,
    officer,
    inspectedInventory,
    inspectedContacts,
  } = readFrame(
    battle.publish_frame(
      lastPublishedTick,
      inspectedUnitId ?? undefined,
      inspectedInventoryVersion,
    ),
  );
  if (inspectedInventory) inspectedInventoryVersion = inspectedInventory.version;
  const unitCount = Math.floor(bytes.byteLength / COMPACT_UNIT_BYTES);
  // Inspect compact bytes before transferring the backing buffer.
  const hasContact =
    impacts.length > 0 ||
    viewerContacts.length > 0 ||
    (viewerIsAllSeeing && compactHasAnyTarget(bytes, unitCount));
  const buffer =
    bytes.byteOffset === 0 && bytes.byteLength === bytes.buffer.byteLength
      ? (bytes.buffer as ArrayBuffer)
      : bytes.slice().buffer;
  lastPublishedTick = tick;
  lastPublishWallMs = performance.now();
  const timing = stepTiming.consume();
  const reply: WorkerReply = {
    type: 'compactSnapshot',
    viewerIsAllSeeing,
    battleId,
    tick,
    elapsed,
    unitCount,
    buffer,
    result,
    impacts,
    viewerContacts,
    groups,
    objectives,
    terrainDelta,
    emplacedWeapons,
    officer,
    inspectedInventory,
    inspectedContacts,
    ...(timing ? { stepTiming: timing } : {}),
  };
  self.postMessage(reply, [buffer]);
  finishIfResult(result);
  autoPauseIfContact(hasContact, tick);
}

function pump() {
  if (!running || !battle) return;
  try {
    const now = performance.now();
    const owed = accrue(accumulator, now - previousTime, playbackSpeed);
    accumulator = owed.accumulator;
    previousTime = now;
    const steps = owed.steps;
    if (steps === 0) return;
    const stepStart = performance.now();
    let executed = 0;
    while (executed < steps && !battle.is_finished()) {
      battle.advance(1);
      executed++;
      if (executed < steps && performance.now() - stepStart >= MAX_PUMP_COMPUTE_MS) {
        break;
      }
    }
    const batchMs = performance.now() - stepStart;
    const computeClamped = executed < steps && !battle.is_finished();
    if (executed > 0) {
      stepTiming.record(executed, batchMs);
      accumulator = computeClamped ? 0 : Math.max(0, accumulator - executed * STEP_MS);
    }
    lag.update(owed.clamped || computeClamped);
    const publishNow = shouldPublish({
      finished: battle.is_finished(),
      tick: battle.tick(),
      lastPublishedTick,
      speed: playbackSpeed,
      watchingForContact: pauseOnContact && !contactAutoPaused,
      msSincePublish: performance.now() - lastPublishWallMs,
    });
    if (publishNow) publish();
  } catch (error) {
    stop();
    send({ type: 'error', battleId, message: String(error) });
  }
}

function run() {
  previousTime = performance.now();
  accumulator = 0;
  running = true;
  timer = setInterval(pump, 20);
  send({ type: 'state', battleId, state: 'running' });
}

/** Makes `next` the current battle, `undefined` for none, and forgets everything about the last. */
function replaceBattle(next: WasmBattle | undefined, nextId: number) {
  stop();
  battle?.free();
  battle = next;
  battleId = nextId;
  contactAutoPaused = false;
  viewerIsAllSeeing = next?.viewer_is_all_seeing() ?? true;
  inspectedUnitId = null;
  inspectedInventoryVersion = 0;
  lastPublishedTick = 0;
  lastPublishWallMs = next ? performance.now() : 0;
  emittedResult = false;
  stepTiming.reset();
}

/**
 * Runs the battle `create` builds in place of the current one. If it or its options are refused,
 * the current battle stays as it is. `accepted` runs before the first frame.
 */
function begin(
  create: () => WasmBattle,
  nextId: number,
  options: StartOptions,
  accepted?: () => void,
) {
  if (options.speed !== undefined && !VALID_SPEEDS.has(options.speed)) {
    throw new Error(`Unsupported playback speed: ${String(options.speed)}.`);
  }
  const next = create();
  try {
    next.set_exact_enemy_hp(options.exactEnemyHp ?? true);
    if (options.viewer) next.set_viewer_json(JSON.stringify(options.viewer));
  } catch (e) {
    // A refused viewer ends this start: free the new battle's WASM memory (BUG-2).
    next.free();
    throw e;
  }
  replaceBattle(next, nextId);
  playbackSpeed = options.speed ?? 1;
  pauseOnContact = options.pauseOnContact ?? false;
  accepted?.();
  try {
    publish();
    run();
  } catch (error) {
    // The new battle's own fault, not a refusal: the request that started it is already settled.
    stop();
    send({ type: 'error', battleId, message: String(error) });
  }
}

async function command(message: WorkerCommand) {
  if (message.type === 'initialize') {
    if (!initialized) {
      await init({ module_or_path: wasmUrl });
      initialized = true;
    }
    send({ type: 'ready', catalog: JSON.parse(catalog_json()) as Catalog });
    return;
  }
  if (!initialized) throw new Error('The simulation has not initialized.');
  if (message.type === 'analyze') {
    const analysis = JSON.parse(
      analyze_scenario_json(JSON.stringify(message.scenario)),
    ) as ScenarioAnalysis;
    send({ type: 'analysis', requestId: message.requestId, revision: message.revision, analysis });
    return;
  }
  if (message.type === 'validate') {
    const validation = JSON.parse(
      validate_scenario_json(JSON.stringify(message.scenario), message.forStart),
    ) as Validation;
    send({ type: 'validation', requestId: message.requestId, validation });
    return;
  }
  if (message.type === 'start' || message.type === 'startOperation') {
    if (message.battleId <= battleId) throw new Error('Cannot start a stale battle.');
    const create = () =>
      message.type === 'start'
        ? new WasmBattle(JSON.stringify(message.scenario))
        : WasmBattle.first_of_operation(JSON.stringify(message.operation));
    begin(create, message.battleId, message);
    return;
  }
  if (message.type === 'reset') {
    if (message.battleId <= battleId) return;
    replaceBattle(undefined, message.battleId);
    send({ type: 'state', battleId, state: 'setup' });
    return;
  }
  if (message.battleId !== battleId) return;
  if (!battle) throw new Error('No battle has been started.');
  if (message.type === 'setViewer') {
    battle.set_viewer_json(JSON.stringify(message.viewer));
    viewerIsAllSeeing = battle.viewer_is_all_seeing();
    inspectedInventoryVersion = 0;
    publish();
    return;
  }
  if (message.type === 'setSpeed') {
    if (!VALID_SPEEDS.has(message.speed)) {
      throw new Error(`Unsupported playback speed: ${String(message.speed)}.`);
    }
    playbackSpeed = message.speed;
    accumulator = 0;
    previousTime = performance.now();
    return;
  }
  if (message.type === 'setPauseOnContact') {
    pauseOnContact = message.enabled;
    return;
  }
  if (message.type === 'checkOrder') {
    const refusal = battle.check_order_json(JSON.stringify(message.order)) ?? null;
    send({ type: 'orderChecked', requestId: message.requestId, battleId, refusal });
    return;
  }
  if (message.type === 'issueOrder') {
    const seq = battle.issue_order_json(JSON.stringify(message.order));
    publish();
    send({ type: 'orderIssued', requestId: message.requestId, battleId, seq });
    return;
  }
  if (message.type === 'regroup') {
    const report = JSON.parse(battle.regroup_json()) as RegroupReport;
    send({ type: 'regroupReport', requestId: message.requestId, battleId, report });
    return;
  }
  if (message.type === 'startSecondBattle') {
    const { requestId, nextBattleId } = message;
    if (nextBattleId <= battleId) throw new Error('Cannot start a stale battle.');
    const first = battle;
    const create = () => first.second_battle(JSON.stringify(message.deployment));
    begin(create, nextBattleId, message, () =>
      send({ type: 'secondBattleStarted', requestId, battleId }),
    );
    return;
  }
  if (message.type === 'inspect') {
    if (inspectedUnitId !== message.unitId) {
      inspectedUnitId = message.unitId;
      inspectedInventoryVersion = 0;
    }
    if (inspectedUnitId !== null) {
      const { inspectedInventory, inspectedContacts } = readInspection(
        battle.inspect_unit(inspectedUnitId, inspectedInventoryVersion),
      );
      if (inspectedInventory) {
        inspectedInventoryVersion = inspectedInventory.version;
        send({ type: 'unitInventory', battleId, update: inspectedInventory });
      }
      if (inspectedContacts) send({ type: 'unitContacts', battleId, update: inspectedContacts });
    }
  } else if (message.type === 'pause') {
    // A terminal result wins over a pause queued at the same time.
    if (emittedResult) return;
    stop();
    publish();
    send({ type: 'state', battleId, state: 'paused' });
  } else if (message.type === 'resume') {
    // A resume queued behind End battle does not restart it.
    if (!emittedResult && !running) run();
  } else if (message.type === 'stop') {
    if (emittedResult) return;
    stop();
    battle.stop();
    publish();
  }
}

// Initialization is asynchronous; preserve command order across the await.
let queue = Promise.resolve();
self.onmessage = (event: MessageEvent<WorkerCommand>) => {
  const message = event.data;
  queue = queue
    .then(() => command(message))
    .catch((error: unknown) => {
      // A WASM trap leaves the battle unusable, whichever command hit it.
      const refused = REFUSABLE.has(message.type) && !(error instanceof WebAssembly.RuntimeError);
      send({
        type: 'error',
        ...(refused ? { refused } : {}),
        ...('battleId' in message ? { battleId: message.battleId } : {}),
        ...('requestId' in message ? { requestId: message.requestId } : {}),
        message: String(error),
      });
    });
};
