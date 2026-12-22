/**
 * Live battle controller shared by Skirmish and Officer Mode (Svelte 5 runes): the Battlefield
 * and simulation Worker lifecycle, Worker replies (catalog, live frames, inspected-soldier
 * updates, run state, result), revision-guarded setup analysis, validated start, reset, pause,
 * playback speed, pause-on-contact, viewer switching and order dispatch. Screens keep their own
 * setup state and pass scenarios in; Rust validates every scenario and order.
 * Invariant: replies and async results from a closed session (`generation`) or a superseded
 * analysis (`analysisRevision`) are ignored, so a fast screen change never applies stale data.
 */
import { tick } from 'svelte';
import { Battlefield, type PointerModifiers } from '../lib/battlefield';
import { BattleClient, BattleRestartedError } from '../lib/client';
import type { CompactSnapshotView } from '../lib/compact-snapshot';
import { compactFrameFromMessage } from '../lib/live-frame';
import { describeRefusals, type SquadOrder, type SquadRefusal } from '../lib/order-dispatch';
import { listScenarios, type SavedScenario } from '../lib/scenario-library';
import type {
  BattleResult,
  Catalog,
  InventorySnapshot,
  OrderInput,
  PlaybackSpeed,
  Point,
  Scenario,
  ScenarioAnalysis,
  UnitContactsUpdate,
  Viewer,
  WorkerReply,
} from '../lib/types';

export type BattlePhase = 'loading' | 'setup' | 'running' | 'paused' | 'finished' | 'error';

export interface LiveBattleOptions {
  /** The catalog arrived: build the initial setup scenario. */
  onReady: (catalog: Catalog) => void;
  onMapClick: (x: number, y: number, modifiers: PointerModifiers) => void;
  /** Map hover in cell coordinates, when the screen shows terrain under the cursor. */
  onHover?: (x: number, y: number) => void;
  /** The pointer's map position (`null` off the map), e.g. for a placement ghost. */
  onPointer?: (point: Point | null) => void;
  /** A right click that did not pan the camera. */
  onSecondaryClick?: (point: Point) => void;
  /** A new live frame arrived (e.g. to drop a selection that left the frame). */
  onFrame?: (frame: CompactSnapshotView) => void;
  /** Show a command the battle refused as an order error instead of failing the screen. */
  refusalsAsOrderErrors?: boolean;
  /** The "Exact enemy health" option, read when a battle starts (default true). */
  exactEnemyHp?: () => boolean;
}

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

export class LiveBattle {
  catalog = $state.raw<Catalog | null>(null);
  saved = $state.raw<SavedScenario[]>([]);
  analysis = $state.raw<ScenarioAnalysis | null>(null);
  /** The validated scenario of the current battle, restored by `reset`. */
  starting = $state.raw<Scenario | null>(null);
  viewerIsAllSeeing = $state(false);
  snapshot = $state.raw<CompactSnapshotView | null>(null);
  inspectedInventory = $state.raw<{ unitId: number; inventory: InventorySnapshot } | null>(null);
  inspectedContacts = $state.raw<UnitContactsUpdate | null>(null);
  result = $state.raw<BattleResult | null>(null);
  /** The after-action report modal is showing; it opens when the battle finishes. */
  reportOpen = $state(false);
  phase = $state<BattlePhase>('loading');
  error = $state('');
  orderError = $state('');
  orderNotice = $state('');
  busy = $state(false);
  behindRealTime = $state(false);
  playbackSpeed = $state<PlaybackSpeed>(1);
  pauseOnContact = $state(false);
  autoPausedReason = $state<'contact' | null>(null);
  client = $state.raw<BattleClient | null>(null);
  battlefield = $state.raw<Battlefield | null>(null);

  readonly officer = $derived(this.snapshot?.officer ?? null);
  /** A battle exists and accepts orders. */
  readonly live = $derived(this.phase === 'running' || this.phase === 'paused');

  private generationId = 0;
  private analysisRevision = 0;
  private analyzed: Scenario | null = null;
  private analysisFailed = false;

  constructor(private readonly options: LiveBattleOptions) {}

  /** Session token: changes whenever the screen closes or reopens. */
  get generation() {
    return this.generationId;
  }

  /** Creates the Battlefield in `host` (after the DOM settles) and starts a Worker. */
  async open(host: () => HTMLElement | undefined) {
    this.close();
    this.phase = 'loading';
    this.error = '';
    this.orderError = '';
    this.orderNotice = '';
    const current = ++this.generationId;
    await tick();
    const element = host();
    if (current !== this.generationId || !element) return;
    try {
      const field = new Battlefield(element, {
        onClick: (x, y, modifiers) => this.options.onMapClick(x, y, modifiers),
        onHover: (x, y) => this.options.onHover?.(x, y),
        onPointer: (point) => this.options.onPointer?.(point),
        onSecondaryClick: (point) => this.options.onSecondaryClick?.(point),
      });
      await field.init();
      if (current !== this.generationId) {
        field.destroy();
        return;
      }
      this.battlefield = field;
      const client = new BattleClient((reply) => this.receive(reply));
      this.client = client;
      client.initialize();
    } catch (e) {
      if (current === this.generationId) {
        this.error = message(e);
        this.phase = 'error';
      }
    }
  }

  /** Disposes the Worker and Battlefield and clears all battle state. */
  close() {
    this.generationId++;
    this.analysisRevision++;
    this.analyzed = null;
    this.analysisFailed = false;
    this.client?.dispose();
    this.client = null;
    this.battlefield?.destroy();
    this.battlefield = null;
    this.catalog = null;
    this.analysis = null;
    this.starting = null;
    this.clearLive();
    this.busy = false;
  }

  private clearLive() {
    this.snapshot = null;
    this.inspectedInventory = null;
    this.inspectedContacts = null;
    this.result = null;
    this.reportOpen = false;
    this.behindRealTime = false;
    this.autoPausedReason = null;
  }

  /** Analyzes `scenario` once per distinct object; only the latest reply is kept. */
  analyze(scenario: Scenario) {
    const client = this.client;
    if (!client || scenario === this.analyzed) return;
    this.analyzed = scenario;
    const rev = ++this.analysisRevision;
    this.analysis = null;
    client
      .analyze(scenario, rev)
      .then((res) => {
        if (rev !== this.analysisRevision) return;
        this.analysis = res;
        if (this.analysisFailed) {
          this.analysisFailed = false;
          this.error = '';
        }
      })
      .catch((e) => {
        if (rev === this.analysisRevision) {
          this.analysisFailed = true;
          this.error = message(e);
        }
      });
  }

  /**
   * One-off structural analysis of a candidate (e.g. a saved record) before it replaces the setup.
   * It leaves setup analysis alone: if the candidate is refused, the setup keeps its own analysis,
   * even one still in flight (BUG-3). If accepted, the new setup is analysed as any edit is.
   */
  checkStructure(candidate: Scenario): Promise<ScenarioAnalysis> {
    if (!this.client) return Promise.reject(new Error('Simulation is not ready.'));
    return this.client.analyze(candidate, this.analysisRevision);
  }

  private finish(result: BattleResult) {
    // Switching viewers republishes the final frame while the player inspects the field.
    if (!this.result) this.reportOpen = true;
    this.result = result;
    this.behindRealTime = false;
    this.autoPausedReason = null;
    this.phase = 'finished';
  }

  private receive(reply: WorkerReply) {
    switch (reply.type) {
      case 'ready': {
        const catalog = reply.catalog;
        this.catalog = catalog;
        const current = this.generationId;
        // Records from another version of the game are listed only in Map Maker, to delete them.
        listScenarios()
          .then((library) => {
            if (current === this.generationId) this.saved = library.saved;
          })
          .catch((e) => {
            if (current === this.generationId) this.error = message(e);
          });
        this.clearLive();
        this.options.onReady(catalog);
        this.phase = 'setup';
        this.analysisFailed = false;
        this.error = '';
        break;
      }
      case 'compactSnapshot': {
        const frame = compactFrameFromMessage(reply, this.snapshot);
        this.viewerIsAllSeeing = reply.viewerIsAllSeeing;
        this.snapshot = frame;
        this.options.onFrame?.(frame);
        if (reply.inspectedInventory) {
          const { unitId, inventory } = reply.inspectedInventory;
          this.inspectedInventory = { unitId, inventory };
        }
        if (reply.inspectedContacts) this.inspectedContacts = reply.inspectedContacts;
        if (reply.result) this.finish(reply.result);
        break;
      }
      case 'unitInventory':
        this.inspectedInventory = {
          unitId: reply.update.unitId,
          inventory: reply.update.inventory,
        };
        break;
      case 'unitContacts':
        this.inspectedContacts = reply.update;
        break;
      case 'performance':
        this.behindRealTime = reply.behindRealTime;
        break;
      case 'state':
        if (reply.state !== 'running') this.behindRealTime = false;
        this.autoPausedReason = reply.state === 'paused' ? (reply.reason ?? null) : null;
        if (reply.state === 'running') this.runOrPauseIfHidden();
        else if (reply.state === 'paused') this.phase = 'paused';
        break;
      case 'result':
        this.finish(reply.result);
        break;
      case 'error':
        if (reply.refused && this.options.refusalsAsOrderErrors) {
          this.orderError = reply.message;
        } else {
          this.error = reply.message;
          this.behindRealTime = false;
          this.phase = 'error';
        }
        break;
    }
  }

  /** A battle never starts running in a hidden browser tab (see `pause-when-hidden.ts`). */
  private runOrPauseIfHidden() {
    if (document.hidden) {
      this.client?.pause();
      this.phase = 'paused';
    } else {
      this.phase = 'running';
    }
  }

  /** Sends `orders` in turn and reports every refusal; `true` when all were accepted. */
  async issueOrders(orders: readonly SquadOrder[]): Promise<boolean> {
    const client = this.client;
    if (!client || !this.live) return false;
    // Both messages describe this send only.
    this.orderError = '';
    this.orderNotice = '';
    const refusals: SquadRefusal[] = [];
    for (const { order, squad } of orders) {
      try {
        const seq = await client.issueOrder(order);
        this.orderNotice = `Order #${seq} dispatched.`;
      } catch (e) {
        // The battle the order targeted is gone; the new one has nothing to report.
        if (e instanceof BattleRestartedError || client !== this.client) return false;
        refusals.push({ squad, reason: message(e) });
      }
    }
    this.orderError = describeRefusals(refusals, orders.length).join(' ');
    return refusals.length === 0;
  }

  /** Rust's refusal for `order` without sending it (`null` when it would be accepted). */
  async checkOrder(order: OrderInput): Promise<string | null> {
    if (!this.client || !this.live) return 'The battle is not running.';
    try {
      return await this.client.checkOrder(order);
    } catch (e) {
      return message(e);
    }
  }

  /** Validates `candidate` in Rust and starts it; `true` once the battle is running or paused. */
  async start(candidate: Scenario, viewer?: Viewer): Promise<boolean> {
    const client = this.client;
    if (!client || this.busy) return false;
    const token = this.generationId;
    this.busy = true;
    this.analysisFailed = false;
    this.error = '';
    this.orderError = '';
    this.orderNotice = '';
    try {
      const validation = await client.validate(candidate, true);
      if (token !== this.generationId) return false;
      if (!validation.valid) {
        this.error = validation.issues.map((i) => i.message).join(' ');
        return false;
      }
      this.starting = structuredClone(candidate);
      this.clearLive();
      // Without a viewer, WasmBattle::new binds Viewer::Commander to the active commander.
      client.start(candidate, {
        ...(viewer ? { viewer } : {}),
        speed: this.playbackSpeed,
        pauseOnContact: this.pauseOnContact,
        exactEnemyHp: this.options.exactEnemyHp?.() ?? true,
      });
      this.runOrPauseIfHidden();
      return true;
    } catch (e) {
      if (token === this.generationId) this.error = message(e);
      return false;
    } finally {
      if (token === this.generationId) this.busy = false;
    }
  }

  /** Stops the battle and returns a copy of its starting scenario for setup. */
  reset(): Scenario | null {
    if (!this.client || !this.starting) return null;
    this.client.reset();
    this.clearLive();
    this.analysisFailed = false;
    this.error = '';
    this.orderError = '';
    this.orderNotice = '';
    this.phase = 'setup';
    return structuredClone(this.starting);
  }

  pause() {
    if (this.phase !== 'running') return;
    this.autoPausedReason = null;
    this.client?.pause();
    this.phase = 'paused';
  }

  resume() {
    if (this.phase !== 'paused') return;
    this.autoPausedReason = null;
    this.client?.resume();
    this.phase = 'running';
  }

  endBattle() {
    if (this.live) this.client?.stop();
  }

  changeSpeed(next: PlaybackSpeed) {
    this.playbackSpeed = next;
    if (this.live) this.client?.setSpeed(next);
  }

  togglePauseOnContact(enabled: boolean) {
    this.pauseOnContact = enabled;
    if (this.live) this.client?.setPauseOnContact(enabled);
  }

  /** Switches the fog-of-war viewer of a live or finished battle. */
  setViewer(viewer: Viewer) {
    if (!this.client || (!this.live && this.phase !== 'finished')) return;
    this.inspectedInventory = null;
    this.inspectedContacts = null;
    this.client.setViewer(viewer);
  }

  /** Asks the Worker for the inspected soldier's details during a battle. */
  inspect(unitId: number | null) {
    if (this.client && this.phase !== 'setup' && this.phase !== 'loading' && this.phase !== 'error')
      this.client.inspect(unitId);
  }
}
