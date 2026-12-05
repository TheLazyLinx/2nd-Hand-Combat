/** Faction presentation helpers, unit definition lookup, and Rust-resolved analysis accessors. */

import type {
  Behavior,
  Catalog,
  FactionDefinition,
  InventorySnapshot,
  ScenarioAnalysis,
  UnitDefinition,
  UnitPlacement,
} from './types';

const BEHAVIOR_LABELS: Record<Behavior, string> = {
  searching: 'Searching',
  investigating: 'Investigating',
  advancing: 'Advancing',
  engaging: 'Engaging',
  fallingBack: 'Falling back',
  defending: 'Defending',
  dead: 'Dead',
  pinned: 'Pinned',
  routing: 'Routing',
  surrendered: 'Surrendered',
  fled: 'Fled',
  charging: 'Charging',
  melee: 'In melee',
  incapacitated: 'Incapacitated (WIA)',
};

export function behaviorLabel(behavior: Behavior): string {
  return BEHAVIOR_LABELS[behavior];
}

export const FACTION_PALETTE: readonly number[] = [
  0x315f62, 0xa24f32, 0x5d6e37, 0x7a5482, 0xb5892b, 0x3f6493, 0x8c4a64, 0x4b7a6b,
];

export function factionColorHex(color: number): string {
  return `#${(color & 0xffffff).toString(16).padStart(6, '0')}`;
}

export function parseColorHex(hex: string): number {
  const cleaned = hex.trim().replace(/^#/, '');
  const parsed = Number.parseInt(cleaned, 16);
  return Number.isFinite(parsed) ? parsed & 0xffffff : FACTION_PALETTE[0];
}

export function factionById(
  factions: readonly FactionDefinition[],
  id: number,
): FactionDefinition | undefined {
  return factions.find((f) => f.id === id);
}

export function factionName(factions: readonly FactionDefinition[], id: number): string {
  return factionById(factions, id)?.name ?? `Faction ${id}`;
}

export function factionColor(factions: readonly FactionDefinition[], id: number): number {
  return factionById(factions, id)?.color ?? FACTION_PALETTE[0];
}

export function defaultLegacyFaction(
  id: number,
  index: number,
  defaults?: readonly FactionDefinition[],
): FactionDefinition {
  const template = defaults?.[index];
  if (template) {
    return {
      id,
      name: template.name,
      color: template.color,
      patrolDirection: template.patrolDirection,
      doctrine: {},
    };
  }
  return {
    id,
    name: `Faction ${index + 1}`,
    color: FACTION_PALETTE[index % FACTION_PALETTE.length],
    patrolDirection: index % 2 === 0 ? 'forward' : 'reverse',
    doctrine: {},
  };
}

export function nextFactionDefinition(existing: readonly FactionDefinition[]): FactionDefinition {
  const usedIds = new Set(existing.map((f) => f.id));
  let id = 0;
  while (usedIds.has(id)) id++;
  const usedNames = new Set(existing.map((f) => f.name.toLowerCase()));
  let num = existing.length + 1;
  let name = `Faction ${num}`;
  while (usedNames.has(name.toLowerCase())) {
    num++;
    name = `Faction ${num}`;
  }
  const usedColors = new Set(existing.map((f) => f.color));
  const color =
    FACTION_PALETTE.find((c) => !usedColors.has(c)) ??
    FACTION_PALETTE[existing.length % FACTION_PALETTE.length];
  return {
    id,
    name,
    color,
    patrolDirection: existing.length % 2 === 0 ? 'forward' : 'reverse',
    doctrine: {},
  };
}

export function unitDefinition(catalog: Catalog, definitionId: string): UnitDefinition {
  return catalog.units.find((u) => u.id === definitionId) ?? catalog.units[0];
}

/**
 * Looks up the Rust-resolved starting inventory for `unitId` from `ScenarioAnalysis` (M5).
 * Returns `{ ready: false, inventory: null }` while analysis is pending or stale, and
 * `{ ready: true, inventory: null }` when Rust rejected the unit's definition or loadout.
 */
export function resolvedUnitInventory(
  analysis: ScenarioAnalysis | null,
  unitId: number,
): { ready: boolean; inventory: InventorySnapshot | null } {
  if (!analysis) return { ready: false, inventory: null };
  const entry = analysis.unitInventories.find((u) => u.unitId === unitId);
  if (!entry) return { ready: false, inventory: null };
  return { ready: true, inventory: entry.inventory };
}

/** Looks up the Rust-resolved held-weapon range for `unitId` from `ScenarioAnalysis` (M5). */
export function resolvedHeldWeaponRange(
  analysis: ScenarioAnalysis | null,
  unitId: number,
): number | null {
  return analysis?.unitInventories.find((u) => u.unitId === unitId)?.heldWeaponRange ?? null;
}

/**
 * Engagement-distance slider maximum: the longest Rust-resolved held-weapon range among `units`,
 * capped by the doctrine rule (the rule maximum when none is armed or analysis is pending).
 */
export function engagementMax(
  catalog: Catalog,
  analysis: ScenarioAnalysis | null,
  units: UnitPlacement[],
): number {
  const rule = catalog.doctrineRules.engagementDistance;
  if (!analysis) return rule.max;
  const ranges = units
    .map((u) => analysis.unitInventories.find((entry) => entry.unitId === u.id)?.heldWeaponRange)
    .filter((r): r is number => r !== null && r !== undefined);
  return ranges.length ? Math.min(rule.max, Math.max(rule.min, ...ranges)) : rule.max;
}
