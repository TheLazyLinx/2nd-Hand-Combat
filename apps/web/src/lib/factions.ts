/**
 * Faction presentation helpers, unit definition lookup, the nations of the catalog and of a
 * faction (deploy palette filter), and Rust-resolved analysis accessors (a cell's analysis and
 * its one-line readout for the map header).
 */

import { formatFixed } from './format';
import type {
  Behavior,
  Catalog,
  FactionDefinition,
  InventorySnapshot,
  Scenario,
  ScenarioAnalysis,
  TerrainCellInfo,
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
 * Looks up the Rust-resolved starting inventory for `unitId` from `ScenarioAnalysis`.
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

/** Looks up the Rust-resolved held-weapon range for `unitId` from `ScenarioAnalysis`. */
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

/** Rust's terrain analysis of cell (`x`, `y`), or null when the cell is off the map or not whole. */
export function analysisCell(
  scenario: Scenario | null,
  analysis: ScenarioAnalysis | null,
  x: number,
  y: number,
  delta?: import('./types').TerrainDelta,
): TerrainCellInfo | null {
  if (!scenario || !analysis || !Number.isInteger(x) || !Number.isInteger(y)) return null;
  const { width, height } = scenario.map;
  if (x < 0 || y < 0 || x >= width || y >= height) return null;
  return delta?.cells[y * width + x] ?? analysis.cells[y * width + x] ?? null;
}

/**
 * The map header's readout of cell (`x`, `y`): `x,y · SURFACE · 2.4 M · ×0.70`, with ` · BLOCKED`
 * where nobody can walk; empty without the cell's analysis.
 */
export function cellReadout(
  catalog: Catalog | null,
  cell: TerrainCellInfo | null,
  x: number,
  y: number,
): string {
  if (!cell || !catalog) return '';
  const name = catalog.surfaces.find((s) => s.id === cell.surface)?.name ?? '';
  const pass = cell.traversable ? '' : ' · BLOCKED';
  return `${x},${y} · ${name.toUpperCase()} · ${formatFixed(cell.elevation, 1)} M · ×${formatFixed(cell.movementMultiplier, 2)}${pass}`;
}

/** The nations the catalog's units, squads and guns belong to, sorted. */
export function catalogNations(catalog: Catalog): string[] {
  const all = [...catalog.units, ...catalog.squadTemplates, ...catalog.emplacedWeapons];
  return [...new Set(all.flatMap((d) => (d.nation ? [d.nation] : [])))].sort();
}

/**
 * The nation `faction` fields: that of most of its soldiers, or, with none yet, the nation at its
 * position among the factions (the first faction the first nation, and so on); `null` when the
 * catalog has none.
 */
export function factionNation(
  scenario: Scenario,
  catalog: Catalog,
  faction: number,
): string | null {
  const nations = catalogNations(catalog);
  const counts = new Map<string, number>();
  for (const u of scenario.units) {
    if (u.faction !== faction) continue;
    const nation = catalog.units.find((d) => d.id === u.definitionId)?.nation;
    if (nation) counts.set(nation, (counts.get(nation) ?? 0) + 1);
  }
  const most = [...counts].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))[0];
  if (most) return most[0];
  const index = scenario.factions.findIndex((f) => f.id === faction);
  return nations.length > 0 ? nations[Math.max(0, index) % nations.length] : null;
}
