// Simulation wire types are generated from crates/sim-core into ../generated/sim-types.ts.
// Keep only browser/Worker protocol and portable document wrappers here.
import type {
  TerrainDelta,
  BattleResult,
  Catalog,
  Deployment,
  EmplacedWeaponSnapshot,
  GroupSnapshot,
  ImpactEvent,
  ObjectiveZoneSnapshot,
  OfficerSnapshot,
  OperationSetup,
  OrderInput,
  RegroupReport,
  Scenario,
  ScenarioAnalysis,
  UnitContactsUpdate,
  UnitInventoryUpdate,
  Validation,
  Viewer,
  ViewerContact,
} from '../generated/sim-types';

export type * from '../generated/sim-types';

/** Worker presentation playback multiplier (E10: never alters fixed simulation steps). */
export type PlaybackSpeed = 0.5 | 1 | 2 | 4;
/** Every playback speed, slowest first. */
export const PLAYBACK_SPEEDS: readonly PlaybackSpeed[] = [0.5, 1, 2, 4];

export interface ScenarioDocument {
  format: '2nd-hand-combat-scenario';
  schemaVersion: 10;
  name: string;
  description: string;
  scenario: Scenario;
}

/** How a battle is shown from its start. */
export interface StartOptions {
  viewer?: Viewer;
  speed?: PlaybackSpeed;
  pauseOnContact?: boolean;
  /** Show a visible enemy's exact HP under fog of war (default true). */
  exactEnemyHp?: boolean;
}

export type WorkerCommand =
  | { type: 'initialize' }
  | { type: 'analyze'; requestId: number; revision: number; scenario: Scenario }
  | { type: 'validate'; requestId: number; scenario: Scenario; forStart: boolean }
  | ({ type: 'start'; battleId: number; scenario: Scenario } & StartOptions)
  /** Starts the first of two linked battles (#236). */
  | ({ type: 'startOperation'; battleId: number; operation: OperationSetup } & StartOptions)
  /** Asks what the viewer may know of the break after the first battle, `battleId`. */
  | { type: 'regroup'; requestId: number; battleId: number }
  /** Replaces the finished first battle, `battleId`, with the second one, `nextBattleId`. */
  | ({
      type: 'startSecondBattle';
      requestId: number;
      battleId: number;
      nextBattleId: number;
      deployment: Deployment;
    } & StartOptions)
  | { type: 'setViewer'; battleId: number; viewer: Viewer }
  | { type: 'setSpeed'; battleId: number; speed: PlaybackSpeed }
  | { type: 'setPauseOnContact'; battleId: number; enabled: boolean }
  | { type: 'issueOrder'; requestId: number; battleId: number; order: OrderInput }
  /** Dry run of `issueOrder`: Rust's refusal, if any, without queuing the order. */
  | { type: 'checkOrder'; requestId: number; battleId: number; order: OrderInput }
  | { type: 'inspect'; battleId: number; unitId: number | null }
  | { type: 'pause' | 'resume' | 'stop' | 'reset'; battleId: number };

export interface WorkerStepTiming {
  steps: number;
  totalMs: number;
  worstBatchMs: number;
}

export type WorkerReply =
  | { type: 'ready'; catalog: Catalog }
  | { type: 'analysis'; requestId: number; revision: number; analysis: ScenarioAnalysis }
  | { type: 'validation'; requestId: number; validation: Validation }
  | {
      type: 'compactSnapshot';
      viewerIsAllSeeing: boolean;
      battleId: number;
      tick: number;
      elapsed: number;
      unitCount: number;
      buffer: ArrayBuffer;
      result: BattleResult | null;
      impacts: ImpactEvent[];
      viewerContacts: ViewerContact[];
      groups: GroupSnapshot[];
      objectives: ObjectiveZoneSnapshot[];
      terrainDelta?: TerrainDelta;
      emplacedWeapons: EmplacedWeaponSnapshot[];
      officer: OfficerSnapshot | null;
      inspectedInventory: UnitInventoryUpdate | null;
      inspectedContacts: UnitContactsUpdate | null;
      stepTiming?: WorkerStepTiming;
    }
  | { type: 'orderIssued'; requestId: number; battleId: number; seq: number }
  | { type: 'orderChecked'; requestId: number; battleId: number; refusal: string | null }
  | { type: 'regroupReport'; requestId: number; battleId: number; report: RegroupReport }
  /** `battleId` is the new battle's. Sent before its first frame. */
  | { type: 'secondBattleStarted'; requestId: number; battleId: number }
  | { type: 'unitInventory'; battleId: number; update: UnitInventoryUpdate }
  | { type: 'unitContacts'; battleId: number; update: UnitContactsUpdate }
  | { type: 'performance'; battleId: number; behindRealTime: boolean }
  | { type: 'state'; battleId: number; state: 'running' | 'paused' | 'setup'; reason?: 'contact' }
  | { type: 'result'; battleId: number; result: BattleResult }
  | {
      type: 'error';
      battleId?: number;
      requestId?: number;
      /** The battle turned a command down and carries on; any other error is fatal. */
      refused?: true;
      message: string;
    };
