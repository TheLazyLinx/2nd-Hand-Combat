import init, {
  analyze_scenario_json,
  catalog_json,
  validate_scenario_json,
  WasmBattle,
} from './generated/wasm/sim_wasm';
import wasmUrl from './generated/wasm/sim_wasm_bg.wasm?url';
import type {
  BattleResult,
  Catalog,
  EmplacedWeaponSnapshot,
  GroupSnapshot,
  ImpactEvent,
  ObjectiveZoneSnapshot,
  OfficerSnapshot,
  PlaybackSpeed,
  ScenarioAnalysis,
  Snapshot,
  UnitContactsUpdate,
  UnitInventoryUpdate,
  Validation,
  ViewerContact,
  WorkerCommand,
  WorkerReply,
  WorkerStepTiming,
} from './lib/types';

const STEP_MS = 50;
const MAX_CATCHUP_STEPS = 5;
const MAX_PUMP_COMPUTE_MS = 32;
const COMPACT_SNAPSHOT_THRESHOLD = 32;
const COMPACT_UNIT_BYTES = 72;
const COMPACT_FLAG_HAS_TARGET = 1 << 4;
const CAUGHT_UP_PUMPS_TO_CLEAR = 10;
const VALID_SPEEDS = new Set<number>([0.5, 1, 2, 4]);

let initialized = false;
let battle: WasmBattle | undefined;
let battleId = 0;
let running = false;
let useCompact = false;
let hasMounts = false;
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
let behindRealTime = false;
let caughtUpPumps = 0;
let timer: ReturnType<typeof setInterval> | undefined;
let stepsSincePublish = 0;
let stepTotalMsSincePublish = 0;
let worstBatchMsSincePublish = 0;

function compactHasAnyTarget(bytes: Uint8Array, unitCount: number): boolean {
  for (let i = 0; i < unitCount; i++) {
    if ((bytes[i * COMPACT_UNIT_BYTES + 70] & COMPACT_FLAG_HAS_TARGET) !== 0) return true;
  }
  return false;
}

function autoPauseIfContact(hasContact: boolean, tick: number) {
  if (!running || emittedResult || !pauseOnContact || contactAutoPaused || tick === 0) return;
  if (!hasContact) return;
  contactAutoPaused = true;
  stop();
  send({ type: 'state', battleId, state: 'paused', reason: 'contact' });
}

function resetStepTiming() {
  stepsSincePublish = 0;
  stepTotalMsSincePublish = 0;
  worstBatchMsSincePublish = 0;
}

function consumeStepTiming(): WorkerStepTiming | undefined {
  if (stepsSincePublish === 0) return undefined;
  const timing: WorkerStepTiming = {
    steps: stepsSincePublish,
    totalMs: stepTotalMsSincePublish,
    worstBatchMs: worstBatchMsSincePublish,
  };
  resetStepTiming();
  return timing;
}

const send = (message: WorkerReply) => self.postMessage(message);

function setBehindRealTime(next: boolean) {
  if (behindRealTime === next) return;
  behindRealTime = next;
  send({ type: 'performance', battleId, behindRealTime: next });
}

function updateLagState(clamped: boolean) {
  if (clamped) {
    caughtUpPumps = 0;
    setBehindRealTime(true);
  } else if (behindRealTime) {
    caughtUpPumps++;
    if (caughtUpPumps >= CAUGHT_UP_PUMPS_TO_CLEAR) {
      caughtUpPumps = 0;
      setBehindRealTime(false);
    }
  }
}

function stop() {
  running = false;
  accumulator = 0;
  caughtUpPumps = 0;
  setBehindRealTime(false);
  if (timer !== undefined) clearInterval(timer);
  timer = undefined;
}

function fullSnapshot(): Snapshot {
  if (!battle) throw new Error('No battle has been started.');
  return JSON.parse(battle.snapshot_json()) as Snapshot;
}

function finishIfResult(result: BattleResult | null) {
  if (result && !emittedResult) {
    emittedResult = true;
    stop();
    send({ type: 'result', battleId, result });
  }
}

function publishCompact() {
  if (!battle) throw new Error('No battle has been started.');
  const tick = battle.tick();
  const elapsed = battle.elapsed();
  const bytes = battle.compact_units_bytes();
  const unitCount = Math.floor(bytes.byteLength / COMPACT_UNIT_BYTES);
  const resultJson = battle.result_json();
  const result = resultJson ? (JSON.parse(resultJson) as BattleResult) : null;
  const impacts = JSON.parse(battle.impacts_since_json(lastPublishedTick)) as ImpactEvent[];
  const viewerContacts = JSON.parse(battle.viewer_contacts_json()) as ViewerContact[];
  const groups = JSON.parse(battle.groups_json()) as GroupSnapshot[];
  const objectives = JSON.parse(battle.objectives_json()) as ObjectiveZoneSnapshot[];
  const emplacedWeapons = hasMounts
    ? (JSON.parse(battle.mounts_json()) as EmplacedWeaponSnapshot[])
    : [];
  const officerJson = battle.officer_json();
  const officer = officerJson ? (JSON.parse(officerJson) as OfficerSnapshot) : null;
  // Inspect compact bytes before transferring the backing buffer.
  const hasContact =
    impacts.length > 0 ||
    viewerContacts.length > 0 ||
    (viewerIsAllSeeing && compactHasAnyTarget(bytes, unitCount));
  let inspectedInventory: UnitInventoryUpdate | null = null;
  let inspectedContacts: UnitContactsUpdate | null = null;
  if (inspectedUnitId !== null) {
    const invJson = battle.unit_inventory_if_changed_json(
      inspectedUnitId,
      inspectedInventoryVersion,
    );
    if (invJson) {
      inspectedInventory = JSON.parse(invJson) as UnitInventoryUpdate;
      inspectedInventoryVersion = inspectedInventory.version;
    }
    const contactsJson = battle.unit_contacts_json(inspectedUnitId);
    if (contactsJson) {
      inspectedContacts = JSON.parse(contactsJson) as UnitContactsUpdate;
    }
  }
  const buffer =
    bytes.byteOffset === 0 && bytes.byteLength === bytes.buffer.byteLength
      ? (bytes.buffer as ArrayBuffer)
      : bytes.slice().buffer;
  lastPublishedTick = tick;
  lastPublishWallMs = performance.now();
  const stepTiming = consumeStepTiming();
  const reply: WorkerReply = {
    type: 'compactSnapshot',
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
    emplacedWeapons,
    officer,
    inspectedInventory,
    inspectedContacts,
    ...(stepTiming ? { stepTiming } : {}),
  };
  self.postMessage(reply, [buffer]);
  finishIfResult(result);
  autoPauseIfContact(hasContact, tick);
}

function publish() {
  if (useCompact) {
    publishCompact();
    return;
  }
  const value = fullSnapshot();
  const hasContact =
    value.impacts.length > 0 ||
    value.viewerContacts.length > 0 ||
    (viewerIsAllSeeing && value.units.some((u) => u.targetId !== null));
  lastPublishedTick = value.tick;
  lastPublishWallMs = performance.now();
  const stepTiming = consumeStepTiming();
  send({
    type: 'snapshot',
    battleId,
    snapshot: value,
    ...(stepTiming ? { stepTiming } : {}),
  });
  finishIfResult(value.result);
  autoPauseIfContact(hasContact, value.tick);
}

function pump() {
  if (!running || !battle) return;
  try {
    const now = performance.now();
    const rawAccumulator = accumulator + (now - previousTime) * playbackSpeed;
    const maxAccumulator = STEP_MS * MAX_CATCHUP_STEPS;
    const accClamped = rawAccumulator > maxAccumulator;
    accumulator = accClamped ? maxAccumulator : rawAccumulator;
    previousTime = now;
    const steps = Math.floor(accumulator / STEP_MS);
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
      stepsSincePublish += executed;
      stepTotalMsSincePublish += batchMs;
      if (batchMs > worstBatchMsSincePublish) worstBatchMsSincePublish = batchMs;
      accumulator = computeClamped ? 0 : Math.max(0, accumulator - executed * STEP_MS);
    }
    updateLagState(accClamped || computeClamped);
    // Build and serialize snapshots at ~10 Hz wall clock (preserving exact 2-tick cadence at 1x)
    // or immediately when the battle finishes.
    const tick = battle.tick();
    const shouldPublish =
      battle.is_finished() ||
      (playbackSpeed < 1
        ? tick !== lastPublishedTick
        : playbackSpeed === 1 || (pauseOnContact && !contactAutoPaused)
          ? Math.floor(tick / 2) !== Math.floor(lastPublishedTick / 2)
          : performance.now() - lastPublishWallMs >= 90 ||
            tick - lastPublishedTick >= Math.round(2 * playbackSpeed));
    if (shouldPublish) {
      publish();
    }
  } catch (error) {
    stop();
    send({ type: 'error', battleId, message: String(error) });
  }
}

function run() {
  previousTime = performance.now();
  accumulator = 0;
  caughtUpPumps = 0;
  running = true;
  timer = setInterval(pump, 20);
  send({ type: 'state', battleId, state: 'running' });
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
  if (message.type === 'start') {
    if (message.battleId <= battleId) throw new Error('Cannot start a stale battle.');
    if (message.speed !== undefined && !VALID_SPEEDS.has(message.speed)) {
      throw new Error(`Unsupported playback speed: ${String(message.speed)}.`);
    }
    const next = new WasmBattle(JSON.stringify(message.scenario));
    if (message.viewer) {
      next.set_viewer_json(JSON.stringify(message.viewer));
    }
    stop();
    battle?.free();
    battle = next;
    battleId = message.battleId;
    useCompact = message.compact ?? message.scenario.units.length >= COMPACT_SNAPSHOT_THRESHOLD;
    hasMounts = (message.scenario.emplacedWeapons?.length ?? 0) > 0;
    playbackSpeed = message.speed ?? 1;
    pauseOnContact = message.pauseOnContact ?? false;
    contactAutoPaused = false;
    viewerIsAllSeeing = message.viewer
      ? message.viewer.kind === 'allSeeing'
      : message.scenario.officerMode === undefined;
    inspectedUnitId = null;
    inspectedInventoryVersion = 0;
    lastPublishedTick = 0;
    lastPublishWallMs = performance.now();
    emittedResult = false;
    resetStepTiming();
    publish();
    run();
    return;
  }
  if (message.type === 'reset') {
    if (message.battleId <= battleId) return;
    stop();
    battle?.free();
    battle = undefined;
    battleId = message.battleId;
    useCompact = false;
    hasMounts = false;
    contactAutoPaused = false;
    viewerIsAllSeeing = true;
    inspectedUnitId = null;
    inspectedInventoryVersion = 0;
    lastPublishedTick = 0;
    lastPublishWallMs = 0;
    emittedResult = false;
    resetStepTiming();
    send({ type: 'state', battleId, state: 'setup' });
    return;
  }
  if (message.battleId !== battleId) return;
  if (!battle) throw new Error('No battle has been started.');
  if (message.type === 'setViewer') {
    battle.set_viewer_json(JSON.stringify(message.viewer));
    viewerIsAllSeeing = message.viewer.kind === 'allSeeing';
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
  if (message.type === 'issueOrder') {
    const seq = battle.issue_order_json(JSON.stringify(message.order));
    publish();
    send({ type: 'orderIssued', requestId: message.requestId, battleId, seq });
    return;
  }
  if (message.type === 'inspect') {
    if (inspectedUnitId !== message.unitId) {
      inspectedUnitId = message.unitId;
      inspectedInventoryVersion = 0;
    }
    if (useCompact && inspectedUnitId !== null) {
      const invJson = battle.unit_inventory_if_changed_json(
        inspectedUnitId,
        inspectedInventoryVersion,
      );
      if (invJson) {
        const update = JSON.parse(invJson) as UnitInventoryUpdate;
        inspectedInventoryVersion = update.version;
        send({ type: 'unitInventory', battleId, update });
      }
      const contactsJson = battle.unit_contacts_json(inspectedUnitId);
      if (contactsJson) {
        const update = JSON.parse(contactsJson) as UnitContactsUpdate;
        send({ type: 'unitContacts', battleId, update });
      }
    }
  } else if (message.type === 'pause') {
    // A terminal result wins over a pause queued at the same time.
    if (emittedResult) return;
    stop();
    publish();
    send({ type: 'state', battleId, state: 'paused' });
  } else if (message.type === 'resume') {
    if (emittedResult) throw new Error('Reset the finished battle before starting again.');
    if (!running) run();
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
      send({
        type: 'error',
        ...('battleId' in message ? { battleId: message.battleId } : {}),
        ...('requestId' in message ? { requestId: message.requestId } : {}),
        message: String(error),
      });
    });
};
