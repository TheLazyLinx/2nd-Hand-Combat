/**
 * Zero-copy binary snapshot decoder matching `crates/sim-core/src/compact_snapshot.rs`.
 *
 * Keeps high-frequency unit state in its transferred `ArrayBuffer` (`72` bytes/unit) and
 * reconstructs full `UnitSnapshot` objects only on demand for the currently inspected soldier.
 * Byte 70 carries flags, including the kneeling fire posture (bit 5, ADR 0025). Byte 71 carries
 * the morale state code (bits 0-2, `0` = none), prone bit (bit 3), injury state (bits 4-5,
 * ADR 0023), bleeding flag (bit 6), and crewing-a-mount flag (bit 7).
 */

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

export const COMPACT_UNIT_BYTES = 72;

const FLAG_REVEALED = 1 << 0;
const FLAG_HAS_PROTECTION = 1 << 1;
const FLAG_NUTRITION_SHORTAGE = 1 << 2;
const FLAG_HYDRATION_SHORTAGE = 1 << 3;
const FLAG_HAS_TARGET = 1 << 4;
const FLAG_KNEELING = 1 << 5;

const BEHAVIORS: readonly Behavior[] = [
  'searching',
  'investigating',
  'advancing',
  'engaging',
  'fallingBack',
  'defending',
  'dead',
  'pinned',
  'routing',
  'surrendered',
  'fled',
  'charging',
  'melee',
  'incapacitated',
];

const MORALE_STATES: readonly (MoraleStateKind | null)[] = [
  null,
  'steady',
  'shaken',
  'pinned',
  'broken',
  'surrendered',
];
const MORALE_PRONE = 1 << 3;
const INJURY_STATES: readonly InjuryState[] = [
  'healthy',
  'lightlyWounded',
  'incapacitated',
  'killed',
];
const INJURY_SHIFT = 4;
const WOUND_BLEEDING = 1 << 6;
const CREWING_MOUNT = 1 << 7;

const SURFACES: readonly Surface[] = ['open', 'road', 'mud', 'brush', 'woodland'];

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
      this.idToIndex.set(this.view.getUint32(i * COMPACT_UNIT_BYTES + 24, true), i);
    }
  }

  x(index: number): number {
    return this.view.getFloat64(index * COMPACT_UNIT_BYTES, true);
  }
  y(index: number): number {
    return this.view.getFloat64(index * COMPACT_UNIT_BYTES + 8, true);
  }
  hp(index: number): number {
    return this.view.getFloat64(index * COMPACT_UNIT_BYTES + 16, true);
  }
  id(index: number): number {
    return this.view.getUint32(index * COMPACT_UNIT_BYTES + 24, true);
  }
  faction(index: number): number {
    return this.view.getUint32(index * COMPACT_UNIT_BYTES + 28, true);
  }
  shotsFired(index: number): number {
    return this.view.getUint32(index * COMPACT_UNIT_BYTES + 32, true);
  }
  targetId(index: number): number | null {
    const base = index * COMPACT_UNIT_BYTES;
    if ((this.view.getUint8(base + 70) & FLAG_HAS_TARGET) === 0) return null;
    return this.view.getUint32(base + 36, true);
  }
  behavior(index: number): Behavior {
    return BEHAVIORS[this.view.getUint8(index * COMPACT_UNIT_BYTES + 68)] ?? 'dead';
  }
  /** Morale state from byte 71, or `null` for units without a morale model (or private). */
  moraleState(index: number): MoraleStateKind | null {
    return MORALE_STATES[this.view.getUint8(index * COMPACT_UNIT_BYTES + 71) & 0b111] ?? null;
  }
  prone(index: number): boolean {
    return (this.view.getUint8(index * COMPACT_UNIT_BYTES + 71) & MORALE_PRONE) !== 0;
  }
  kneeling(index: number): boolean {
    return (this.view.getUint8(index * COMPACT_UNIT_BYTES + 70) & FLAG_KNEELING) !== 0;
  }
  injuryState(index: number): InjuryState {
    const code = (this.view.getUint8(index * COMPACT_UNIT_BYTES + 71) >> INJURY_SHIFT) & 0b11;
    return INJURY_STATES[code] ?? 'healthy';
  }
  bleeding(index: number): boolean {
    return (this.view.getUint8(index * COMPACT_UNIT_BYTES + 71) & WOUND_BLEEDING) !== 0;
  }
  crewingMount(index: number): boolean {
    return (this.view.getUint8(index * COMPACT_UNIT_BYTES + 71) & CREWING_MOUNT) !== 0;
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

  unitSummary(id: number): { hp: number; behavior: Behavior } | null {
    const index = this.idToIndex.get(id);
    if (index === undefined) return null;
    return { hp: this.hp(index), behavior: this.behavior(index) };
  }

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
    const flags = this.view.getUint8(base + 70);
    return {
      id: this.view.getUint32(base + 24, true),
      faction: this.view.getUint32(base + 28, true),
      position: {
        x: this.view.getFloat64(base, true),
        y: this.view.getFloat64(base + 8, true),
      },
      hp: this.view.getFloat64(base + 16, true),
      behavior: BEHAVIORS[this.view.getUint8(base + 68)] ?? 'dead',
      targetId: this.targetId(index),
      shotsFired: this.view.getUint32(base + 32, true),
      terrain: {
        surface: SURFACES[this.view.getUint8(base + 69)] ?? 'open',
        elevation: this.view.getFloat32(base + 40, true),
        movementMultiplier: this.view.getFloat32(base + 44, true),
        revealed: (flags & FLAG_REVEALED) !== 0,
        protection:
          (flags & FLAG_HAS_PROTECTION) !== 0 ? this.view.getFloat32(base + 48, true) : null,
      },
      inventory,
      sustainment: {
        nutrition: this.view.getFloat32(base + 56, true),
        hydration: this.view.getFloat32(base + 60, true),
        needsFactor: this.view.getFloat32(base + 64, true),
        nutritionShortage: (flags & FLAG_NUTRITION_SHORTAGE) !== 0,
        hydrationShortage: (flags & FLAG_HYDRATION_SHORTAGE) !== 0,
      },
      mobilityFactor: this.view.getFloat32(base + 52, true),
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
): { hp: number; behavior: Behavior } | null {
  if (!frame) return null;
  if (isCompactFrame(frame)) return frame.unitSummary(id);
  const unit = frame.units.find((u) => u.id === id);
  return unit ? { hp: unit.hp, behavior: unit.behavior } : null;
}
