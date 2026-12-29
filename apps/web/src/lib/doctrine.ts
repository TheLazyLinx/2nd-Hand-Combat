/**
 * Presentation helpers for hierarchical doctrine resolution, provenance labels, and group trees.
 *
 * Rust (`analyze_scenario` and `Battle::new`) is authoritative for resolved doctrines and
 * provenance; these pure helpers format `DoctrineSource` labels and provide immediate optimistic
 * resolution while asynchronous Worker analysis is in flight (or inside `BattleLayer`).
 */

import type {
  Doctrine,
  DoctrineOverrides,
  DoctrineProvenance,
  DoctrineSource,
  FactionDefinition,
  GroupDefinition,
  Scenario,
  ScenarioAnalysis,
  UnitPlacement,
} from './types';
import { DOCTRINE_FIELDS, type FieldShape } from './doctrine-overrides';
import { GROUP_LIMITS } from '../generated/sim-types';

export interface ResolvedDoctrineView {
  effective: Doctrine;
  provenance: DoctrineProvenance;
}

export function formatDoctrineSource(source: DoctrineSource): string {
  switch (source.kind) {
    case 'gameDefault':
      return 'Game default';
    case 'faction':
      return `Faction: ${source.name}`;
    case 'group':
      return `Group: ${source.name}`;
    case 'unit':
      return 'Soldier override';
  }
}

export function defaultProvenance(): DoctrineProvenance {
  const src: DoctrineSource = { kind: 'gameDefault' };
  // `DOCTRINE_FIELDS` covers every doctrine key, and Rust keeps provenance keys equal to them.
  return Object.fromEntries(DOCTRINE_FIELDS.map(([field]) => [field, src])) as DoctrineProvenance;
}

function setField<K extends keyof DoctrineOverrides>(
  effective: Doctrine,
  overrides: DoctrineOverrides,
  field: K,
  shape: FieldShape,
) {
  const value = overrides[field] as Doctrine[K];
  effective[field] = shape === 'object' ? structuredClone(value) : value;
}

function applyOverrides(
  effective: Doctrine,
  provenance: DoctrineProvenance,
  overrides: DoctrineOverrides | undefined,
  source: DoctrineSource,
) {
  if (!overrides) return;
  for (const [field, shape] of DOCTRINE_FIELDS) {
    if (overrides[field] === undefined) continue;
    setField(effective, overrides, field, shape);
    provenance[field] = source;
  }
}

export function ancestorChain(scenario: Scenario, leafId: number): GroupDefinition[] {
  const chain: GroupDefinition[] = [];
  const visited = new Set<number>();
  let cursor: number | undefined = leafId;
  while (cursor !== undefined && chain.length < GROUP_LIMITS.maxDepth && !visited.has(cursor)) {
    visited.add(cursor);
    const group = scenario.groups.find((g) => g.id === cursor);
    if (!group) break;
    chain.push(group);
    cursor = group.parent;
  }
  chain.reverse();
  return chain;
}

export function resolveFactionDoctrineLocal(
  faction: FactionDefinition,
  defaultDoctrine: Doctrine,
): ResolvedDoctrineView {
  const effective = structuredClone(defaultDoctrine);
  const provenance = defaultProvenance();
  applyOverrides(effective, provenance, faction.doctrine, {
    kind: 'faction',
    factionId: faction.id,
    name: faction.name,
  });
  return { effective, provenance };
}

export function resolveGroupDoctrineLocal(
  scenario: Scenario,
  groupId: number,
  defaultDoctrine: Doctrine,
): ResolvedDoctrineView {
  const effective = structuredClone(defaultDoctrine);
  const provenance = defaultProvenance();
  const group = scenario.groups.find((g) => g.id === groupId);
  if (!group) return { effective, provenance };
  const faction = scenario.factions.find((f) => f.id === group.faction);
  if (faction) {
    applyOverrides(effective, provenance, faction.doctrine, {
      kind: 'faction',
      factionId: faction.id,
      name: faction.name,
    });
  }
  for (const ancestor of ancestorChain(scenario, groupId)) {
    if (ancestor.faction !== group.faction) continue;
    applyOverrides(effective, provenance, ancestor.doctrine, {
      kind: 'group',
      groupId: ancestor.id,
      name: ancestor.name,
    });
  }
  return { effective, provenance };
}

export function resolveUnitDoctrineLocal(
  scenario: Scenario,
  unit: UnitPlacement,
  defaultDoctrine: Doctrine,
): ResolvedDoctrineView {
  const effective = structuredClone(defaultDoctrine);
  const provenance = defaultProvenance();
  const faction = scenario.factions.find((f) => f.id === unit.faction);
  if (faction) {
    applyOverrides(effective, provenance, faction.doctrine, {
      kind: 'faction',
      factionId: faction.id,
      name: faction.name,
    });
  }
  if (unit.group !== undefined) {
    for (const ancestor of ancestorChain(scenario, unit.group)) {
      if (ancestor.faction !== unit.faction) continue;
      applyOverrides(effective, provenance, ancestor.doctrine, {
        kind: 'group',
        groupId: ancestor.id,
        name: ancestor.name,
      });
    }
  }
  applyOverrides(effective, provenance, unit.doctrine, { kind: 'unit', unitId: unit.id });
  return { effective, provenance };
}

/** Prefers Rust's authoritative analysis resolution; falls back locally while analysis is pending. */
export function unitEffectiveDoctrine(
  analysis: ScenarioAnalysis | null,
  scenario: Scenario,
  unit: UnitPlacement,
  defaultDoctrine: Doctrine,
): ResolvedDoctrineView {
  const fromRust = analysis?.unitDoctrines.find((entry) => entry.unitId === unit.id);
  if (fromRust) return { effective: fromRust.effective, provenance: fromRust.provenance };
  return resolveUnitDoctrineLocal(scenario, unit, defaultDoctrine);
}

/** Prefers Rust's authoritative analysis resolution; falls back locally while analysis is pending. */
export function groupEffectiveDoctrine(
  analysis: ScenarioAnalysis | null,
  scenario: Scenario,
  groupId: number,
  defaultDoctrine: Doctrine,
): ResolvedDoctrineView {
  const fromRust = analysis?.groupDoctrines.find((entry) => entry.groupId === groupId);
  if (fromRust) return { effective: fromRust.effective, provenance: fromRust.provenance };
  return resolveGroupDoctrineLocal(scenario, groupId, defaultDoctrine);
}

/** Returns faction groups ordered depth-first with display depth for tree rendering. */
export function orderedGroupsForFaction(
  groups: readonly GroupDefinition[],
  factionId: number,
): Array<{ group: GroupDefinition; depth: number }> {
  const sameFaction = groups.filter((g) => g.faction === factionId);
  const byId = new Map(sameFaction.map((g) => [g.id, g]));
  const result: Array<{ group: GroupDefinition; depth: number }> = [];
  const visited = new Set<number>();

  function visit(group: GroupDefinition, depth: number) {
    if (visited.has(group.id) || depth > GROUP_LIMITS.maxDepth) return;
    visited.add(group.id);
    result.push({ group, depth });
    for (const child of sameFaction) {
      if (child.parent === group.id) visit(child, depth + 1);
    }
  }

  for (const g of sameFaction) {
    if (g.parent === undefined || !byId.has(g.parent)) visit(g, 0);
  }
  for (const g of sameFaction) {
    if (!visited.has(g.id)) visit(g, 0);
  }
  return result;
}

/** Returns the set containing `groupId` and all of its descendant group IDs. */
export function groupSubtreeIds(groups: readonly GroupDefinition[], groupId: number): Set<number> {
  const ids = new Set<number>([groupId]);
  let growing = true;
  while (growing) {
    growing = false;
    for (const g of groups) {
      if (g.parent !== undefined && ids.has(g.parent) && !ids.has(g.id)) {
        ids.add(g.id);
        growing = true;
      }
    }
  }
  return ids;
}

/** Returns valid same-faction parent candidates for `groupId` (excluding self and descendants). */
export function validParentOptions(
  groups: readonly GroupDefinition[],
  groupId: number,
  factionId: number,
): GroupDefinition[] {
  const blocked = groupSubtreeIds(groups, groupId);
  return groups.filter((g) => g.faction === factionId && !blocked.has(g.id));
}
