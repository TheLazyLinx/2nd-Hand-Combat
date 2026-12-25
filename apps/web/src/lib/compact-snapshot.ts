/**
 * Zero-copy binary snapshot decoder for the compact unit record written by
 * `crates/sim-core/src/compact_snapshot.rs`.
 *
 * The only live frame format: the Worker sends every battle this way. Keeps high-frequency unit
 * state in its transferred `ArrayBuffer` and reconstructs a full `UnitSnapshot` only for the
 * inspected soldier, from the record plus that soldier's inspection reply (terrain, supply,
 * contacts, morale, weapon, vitals). The record layout (offsets, flag and morale-byte bits, enum
 * code tables) comes from `COMPACT_LAYOUT`, generated from `crates/sim-core/src/compact_layout.rs`
 * by `npm run gen:types`; nothing here copies it.
 */

import { COMPACT_LAYOUT } from '../generated/sim-types';
import { reportAgeSeconds } from './report-age';
import type {
  BattleResult,
  Behavior,
  EmplacedWeaponSnapshot,
  GroupSnapshot,
  ImpactEvent,
  InjuryState,
  InventorySnapshot,
  MoraleStateKind,
  ObjectiveZoneSnapshot,
  OfficerSnapshot,
  UnitContactsUpdate,
  UnitSnapshot,
  ViewerContact,
} from './types';

export const COMPACT_UNIT_BYTES = COMPACT_LAYOUT.unitBytes;

const O = COMPACT_LAYOUT.offset;
const FLAG = COMPACT_LAYOUT.flag;
const MORALE = COMPACT_LAYOUT.morale;
const BEHAVIORS: readonly Behavior[] = COMPACT_LAYOUT.behaviors;
const MORALE_STATES: readonly (MoraleStateKind | null)[] = COMPACT_LAYOUT.moraleStates;
const INJURY_STATES: readonly InjuryState[] = COMPACT_LAYOUT.injuryStates;

/** Behaviours of a soldier no longer in the fight. */
export const OUT_OF_ACTION: ReadonlySet<Behavior> = new Set([
  'dead',
  'incapacitated',
  'surrendered',
  'fled',
]);

/** Whether any of the first `unitCount` records has a target (read before the buffer is sent). */
export function compactHasAnyTarget(bytes: Uint8Array, unitCount: number): boolean {
  for (let i = 0; i < unitCount; i++) {
    if ((bytes[i * COMPACT_UNIT_BYTES + O.flags] & FLAG.hasTarget) !== 0) return true;
  }
  return false;
}

export class CompactSnapshotView {
  private readonly view: DataView;
  private readonly idToIndex = new Map<number, number>();

  constructor(
    readonly tick: number,
    readonly elapsed: number,
    readonly unitCount: number,
    readonly buffer: ArrayBuffer,
    readonly result: BattleResult | null,
    readonly impacts: readonly ImpactEvent[] = [],
    readonly viewerContacts: readonly ViewerContact[] = [],
    readonly objectives: readonly ObjectiveZoneSnapshot[] = [],
    readonly officer: OfficerSnapshot | null = null,
    readonly groups: readonly GroupSnapshot[] = [],
    readonly emplacedWeapons: readonly EmplacedWeaponSnapshot[] = [],
    readonly terrainDelta?: import('./types').TerrainDelta,
  ) {
    if (buffer.byteLength < unitCount * COMPACT_UNIT_BYTES) {
      throw new Error('Compact snapshot buffer is smaller than unitCount * COMPACT_UNIT_BYTES.');
    }
    this.view = new DataView(buffer);
    for (let i = 0; i < unitCount; i++) {
      this.idToIndex.set(this.view.getUint32(i * COMPACT_UNIT_BYTES + O.id, true), i);
    }
  }

  x(index: number): number {
    return this.view.getFloat64(index * COMPACT_UNIT_BYTES + O.x, true);
  }
  y(index: number): number {
    return this.view.getFloat64(index * COMPACT_UNIT_BYTES + O.y, true);
  }
  /** Exact HP, or `null` for a visible enemy when the "Exact enemy health" option is off. */
  hp(index: number): number | null {
    const base = index * COMPACT_UNIT_BYTES;
    if ((this.view.getUint8(base + O.flags) & FLAG.hpWithheld) !== 0) return null;
    return this.view.getFloat64(base + O.hp, true);
  }
  id(index: number): number {
    return this.view.getUint32(index * COMPACT_UNIT_BYTES + O.id, true);
  }
  faction(index: number): number {
    return this.view.getUint32(index * COMPACT_UNIT_BYTES + O.faction, true);
  }
  shotsFired(index: number): number {
    return this.view.getUint32(index * COMPACT_UNIT_BYTES + O.shotsFired, true);
  }
  targetId(index: number): number | null {
    const base = index * COMPACT_UNIT_BYTES;
    if ((this.view.getUint8(base + O.flags) & FLAG.hasTarget) === 0) return null;
    return this.view.getUint32(base + O.targetId, true);
  }
  behavior(index: number): Behavior {
    return BEHAVIORS[this.view.getUint8(index * COMPACT_UNIT_BYTES + O.behavior)] ?? 'dead';
  }
  /** Morale state from the morale byte, or `null` for units without a morale model (or private). */
  moraleState(index: number): MoraleStateKind | null {
    return (
      MORALE_STATES[this.view.getUint8(index * COMPACT_UNIT_BYTES + O.morale) & MORALE.stateMask] ??
      null
    );
  }
  prone(index: number): boolean {
    return (this.view.getUint8(index * COMPACT_UNIT_BYTES + O.morale) & MORALE.prone) !== 0;
  }
  kneeling(index: number): boolean {
    return (this.view.getUint8(index * COMPACT_UNIT_BYTES + O.flags) & FLAG.kneeling) !== 0;
  }
  /** Crouched below his posture to fit his cover or a gun's sights (ADR 0027); private. */
  crouched(index: number): boolean {
    return (this.view.getUint8(index * COMPACT_UNIT_BYTES + O.flags) & FLAG.crouched) !== 0;
  }
  /** Ducked below his cover between shots (ADR 0027); private. */
  ducked(index: number): boolean {
    return (this.view.getUint8(index * COMPACT_UNIT_BYTES + O.flags) & FLAG.ducked) !== 0;
  }
  injuryState(index: number): InjuryState {
    const code =
      (this.view.getUint8(index * COMPACT_UNIT_BYTES + O.morale) & MORALE.injuryMask) >>
      MORALE.injuryShift;
    return INJURY_STATES[code] ?? 'healthy';
  }
  bleeding(index: number): boolean {
    return (this.view.getUint8(index * COMPACT_UNIT_BYTES + O.morale) & MORALE.bleeding) !== 0;
  }
  crewingMount(index: number): boolean {
    return (this.view.getUint8(index * COMPACT_UNIT_BYTES + O.morale) & MORALE.crewingMount) !== 0;
  }
  /** True when fog of war withholds this enemy's inventory, sustainment, and mobility. */
  supplyWithheld(index: number): boolean {
    return (this.view.getUint8(index * COMPACT_UNIT_BYTES + O.flags) & FLAG.supplyWithheld) !== 0;
  }
  /**
   * True when the viewer is not told his own state: wounds, contacts, weapon, posture, and his
   * morale too unless `moraleState` gives it (Officer Mode's commander knows his men's).
   */
  stateWithheld(index: number): boolean {
    return (this.view.getUint8(index * COMPACT_UNIT_BYTES + O.flags) & FLAG.stateWithheld) !== 0;
  }
  /**
   * Seconds since this soldier was last seen or reported, or `null` when the viewer sees him now.
   * Only the Officer Mode commander's own soldiers out of his sight have an age.
   */
  reportAge(index: number): number | null {
    return reportAgeSeconds(
      this.view.getUint32(index * COMPACT_UNIT_BYTES + O.knownTick, true),
      this.tick,
    );
  }
  indexOf(id: number): number | undefined {
    return this.idToIndex.get(id);
  }

  findNearest(x: number, y: number, maxDistance: number): number | null {
    let bestId: number | null = null;
    let bestDist = maxDistance;
    for (let i = 0; i < this.unitCount; i++) {
      if (this.behavior(i) === 'fled') continue;
      const d = Math.hypot(this.x(i) - x, this.y(i) - y);
      if (d < bestDist) {
        bestDist = d;
        bestId = this.id(i);
      }
    }
    return bestId;
  }

  /** Soldier `id` is in the viewer's frame. */
  has(id: number): boolean {
    return this.idToIndex.has(id);
  }

  /** Soldier `id` is in the frame and still in the fight. */
  isFit(id: number): boolean {
    const index = this.idToIndex.get(id);
    return index !== undefined && !OUT_OF_ACTION.has(this.behavior(index));
  }

  /** Soldier `id` is in the frame as an enemy whose particulars fog of war withholds. */
  isWithheld(id: number): boolean {
    const index = this.idToIndex.get(id);
    return index !== undefined && this.supplyWithheld(index);
  }

  unitSummary(id: number): {
    hp: number | null;
    behavior: Behavior;
    morale: MoraleStateKind | null;
    /** The viewer is not told his state; a `null` morale then means unknown, not "none". */
    stateWithheld: boolean;
    reportAge: number | null;
  } | null {
    const index = this.idToIndex.get(id);
    if (index === undefined) return null;
    return {
      hp: this.hp(index),
      behavior: this.behavior(index),
      morale: this.moraleState(index),
      stateWithheld: this.stateWithheld(index),
      reportAge: this.reportAge(index),
    };
  }

  /**
   * The full `UnitSnapshot` for soldier `id`: the record, plus `inspection` (the Worker's
   * inspection reply for this soldier) and `inventory`, the latest inventory reply. An enemy whose
   * supply fog of war withholds has `null` inventory, sustainment, and mobility.
   */
  unitSnapshot(
    id: number,
    inventory: InventorySnapshot,
    inspection: UnitContactsUpdate,
  ): UnitSnapshot | null {
    const index = this.idToIndex.get(id);
    if (index === undefined) return null;
    return {
      id,
      faction: this.faction(index),
      position: { x: this.x(index), y: this.y(index) },
      hp: this.hp(index),
      behavior: this.behavior(index),
      targetId: this.targetId(index),
      shotsFired: this.shotsFired(index),
      terrain: inspection.terrain,
      inventory: this.supplyWithheld(index) ? null : inventory,
      sustainment: inspection.sustainment,
      mobilityFactor: inspection.mobilityFactor,
      contacts: inspection.contacts,
      morale: inspection.morale,
      weapon: inspection.weapon,
      vitals: inspection.vitals,
      fieldwork: inspection.fieldwork,
    };
  }
}
