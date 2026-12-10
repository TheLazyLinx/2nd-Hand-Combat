/**
 * Zero-copy binary snapshot decoder for the compact unit record written by
 * `crates/sim-core/src/compact_snapshot.rs`.
 *
 * Keeps high-frequency unit state in its transferred `ArrayBuffer` and reconstructs full
 * `UnitSnapshot` objects only on demand for the currently inspected soldier. The record layout
 * (offsets, flag and byte-71 bits, enum code tables) comes from `COMPACT_LAYOUT`, generated from
 * `crates/sim-core/src/compact_layout.rs` by `npm run gen:types`; nothing here copies it.
 */

import { COMPACT_LAYOUT } from '../generated/sim-types';
import type {
  BattleResult,
  Behavior,
  ContactSnapshot,
  EmplacedWeaponSnapshot,
  GroupSnapshot,
  ImpactEvent,
  InjuryState,
  InventorySnapshot,
  MoraleSnapshot,
  MoraleStateKind,
  ObjectiveZoneSnapshot,
  OfficerSnapshot,
  Snapshot,
  Surface,
  UnitSnapshot,
  ViewerContact,
  WeaponStatusSnapshot,
  WoundSnapshot,
} from './types';

export const COMPACT_UNIT_BYTES = COMPACT_LAYOUT.unitBytes;

const O = COMPACT_LAYOUT.offset;
const FLAG = COMPACT_LAYOUT.flag;
const MORALE = COMPACT_LAYOUT.morale;
const BEHAVIORS: readonly Behavior[] = COMPACT_LAYOUT.behaviors;
const MORALE_STATES: readonly (MoraleStateKind | null)[] = COMPACT_LAYOUT.moraleStates;
const INJURY_STATES: readonly InjuryState[] = COMPACT_LAYOUT.injuryStates;
const SURFACES: readonly Surface[] = COMPACT_LAYOUT.surfaces;

/** Whether any of the first `unitCount` records has a target (read before the buffer is sent). */
export function compactHasAnyTarget(bytes: Uint8Array, unitCount: number): boolean {
  for (let i = 0; i < unitCount; i++) {
    if ((bytes[i * COMPACT_UNIT_BYTES + O.flags] & FLAG.hasTarget) !== 0) return true;
  }
  return false;
}

export class CompactSnapshotView {
  readonly kind = 'compact' as const;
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
  /** Morale state from byte 71, or `null` for units without a morale model (or private). */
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

  unitSummary(id: number): { hp: number | null; behavior: Behavior } | null {
    const index = this.idToIndex.get(id);
    if (index === undefined) return null;
    return { hp: this.hp(index), behavior: this.behavior(index) };
  }

  /**
   * The full `UnitSnapshot` for soldier `id`. `inventory` is the latest inspection reply; for an
   * enemy whose supply fog of war withholds, inventory, sustainment, and mobility are `null`.
   */
  unitSnapshot(
    id: number,
    inventory: InventorySnapshot,
    contacts: ContactSnapshot[] = [],
    morale: MoraleSnapshot | null = null,
    weapon: WeaponStatusSnapshot | null = null,
    vitals: WoundSnapshot | null = null,
  ): UnitSnapshot | null {
    const index = this.idToIndex.get(id);
    if (index === undefined) return null;
    const base = index * COMPACT_UNIT_BYTES;
    const flags = this.view.getUint8(base + O.flags);
    const withheld = (flags & FLAG.supplyWithheld) !== 0;
    return {
      id: this.view.getUint32(base + O.id, true),
      faction: this.view.getUint32(base + O.faction, true),
      position: {
        x: this.view.getFloat64(base + O.x, true),
        y: this.view.getFloat64(base + O.y, true),
      },
      hp: this.hp(index),
      behavior: BEHAVIORS[this.view.getUint8(base + O.behavior)] ?? 'dead',
      targetId: this.targetId(index),
      shotsFired: this.view.getUint32(base + O.shotsFired, true),
      terrain: {
        surface: SURFACES[this.view.getUint8(base + O.surface)] ?? 'open',
        elevation: this.view.getFloat32(base + O.elevation, true),
        movementMultiplier: this.view.getFloat32(base + O.movementMultiplier, true),
        revealed: (flags & FLAG.revealed) !== 0,
        protection:
          (flags & FLAG.hasProtection) !== 0
            ? this.view.getFloat32(base + O.protection, true)
            : null,
      },
      inventory: withheld ? null : inventory,
      sustainment: withheld
        ? null
        : {
            nutrition: this.view.getFloat32(base + O.nutrition, true),
            hydration: this.view.getFloat32(base + O.hydration, true),
            needsFactor: this.view.getFloat32(base + O.needsFactor, true),
            nutritionShortage: (flags & FLAG.nutritionShortage) !== 0,
            hydrationShortage: (flags & FLAG.hydrationShortage) !== 0,
          },
      mobilityFactor: withheld ? null : this.view.getFloat32(base + O.mobilityFactor, true),
      contacts,
      morale,
      weapon,
      vitals,
    };
  }
}

export type LiveFrame = Snapshot | CompactSnapshotView;

export function isCompactFrame(frame: LiveFrame | null): frame is CompactSnapshotView {
  return frame !== null && 'kind' in frame && frame.kind === 'compact';
}

export function frameUnitSummary(
  frame: LiveFrame | null,
  id: number,
): { hp: number | null; behavior: Behavior } | null {
  if (!frame) return null;
  if (isCompactFrame(frame)) return frame.unitSummary(id);
  const unit = frame.units.find((u) => u.id === id);
  return unit ? { hp: unit.hp, behavior: unit.behavior } : null;
}
