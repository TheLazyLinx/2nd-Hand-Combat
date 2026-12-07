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

export interface ResolvedDoctrineView {
  effective: Doctrine;
  provenance: DoctrineProvenance;
}

const MAX_GROUP_WALK = 8;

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
  return {
    engagementDistance: src,
    fallbackHp: src,
    positionPreference: src,
    routePreference: src,
    grenades: src,
    medical: src,
    outOfAmmoBehavior: src,
    fireWhileMoving: src,
    mission: src,
    chargeDistance: src,
    bayonet: src,
    maxShootersPerTarget: src,
    fireAtSuspected: src,
    formation: src,
    formationSpacing: src,
    formationOverCover: src,
    fireDiscipline: src,
    firePosture: src,
    fireWhileRushing: src,
    initiative: src,
    deploymentInertia: src,
    fireTempo: src,
    tempoLatitude: src,
  };
}

function applyOverrides(
  effective: Doctrine,
  provenance: DoctrineProvenance,
  overrides: DoctrineOverrides | undefined,
  source: DoctrineSource,
) {
  if (!overrides) return;
  if (overrides.engagementDistance !== undefined) {
    effective.engagementDistance = overrides.engagementDistance;
    provenance.engagementDistance = source;
  }
  if (overrides.fallbackHp !== undefined) {
    effective.fallbackHp = overrides.fallbackHp;
    provenance.fallbackHp = source;
  }
  if (overrides.positionPreference !== undefined) {
    effective.positionPreference = overrides.positionPreference;
    provenance.positionPreference = source;
  }
  if (overrides.routePreference !== undefined) {
    effective.routePreference = overrides.routePreference;
    provenance.routePreference = source;
  }
  if (overrides.grenades !== undefined) {
    effective.grenades = structuredClone(overrides.grenades);
    provenance.grenades = source;
  }
  if (overrides.medical !== undefined) {
    effective.medical = structuredClone(overrides.medical);
    provenance.medical = source;
  }
  if (overrides.outOfAmmoBehavior !== undefined) {
    effective.outOfAmmoBehavior = overrides.outOfAmmoBehavior;
    provenance.outOfAmmoBehavior = source;
  }
  if (overrides.fireWhileMoving !== undefined) {
    effective.fireWhileMoving = overrides.fireWhileMoving;
    provenance.fireWhileMoving = source;
  }
  if (overrides.mission !== undefined) {
    effective.mission = overrides.mission;
    provenance.mission = source;
  }
  if (overrides.chargeDistance !== undefined) {
    effective.chargeDistance = overrides.chargeDistance;
    provenance.chargeDistance = source;
  }
  if (overrides.bayonet !== undefined) {
    effective.bayonet = overrides.bayonet;
    provenance.bayonet = source;
  }
  if (overrides.maxShootersPerTarget !== undefined) {
    effective.maxShootersPerTarget = overrides.maxShootersPerTarget;
    provenance.maxShootersPerTarget = source;
  }
  if (overrides.fireAtSuspected !== undefined) {
    effective.fireAtSuspected = overrides.fireAtSuspected;
    provenance.fireAtSuspected = source;
  }
  if (overrides.formation !== undefined) {
    effective.formation = overrides.formation;
    provenance.formation = source;
  }
  if (overrides.formationSpacing !== undefined) {
    effective.formationSpacing = overrides.formationSpacing;
    provenance.formationSpacing = source;
  }
  if (overrides.formationOverCover !== undefined) {
    effective.formationOverCover = overrides.formationOverCover;
    provenance.formationOverCover = source;
  }
  if (overrides.fireDiscipline !== undefined) {
    effective.fireDiscipline = overrides.fireDiscipline;
    provenance.fireDiscipline = source;
  }
  if (overrides.firePosture !== undefined) {
    effective.firePosture = overrides.firePosture;
    provenance.firePosture = source;
  }
  if (overrides.fireWhileRushing !== undefined) {
    effective.fireWhileRushing = overrides.fireWhileRushing;
    provenance.fireWhileRushing = source;
  }
  if (overrides.initiative !== undefined) {
    effective.initiative = overrides.initiative;
    provenance.initiative = source;
  }
  if (overrides.deploymentInertia !== undefined) {
    effective.deploymentInertia = overrides.deploymentInertia;
    provenance.deploymentInertia = source;
  }
  if (overrides.fireTempo !== undefined) {
    effective.fireTempo = overrides.fireTempo;
    provenance.fireTempo = source;
  }
  if (overrides.tempoLatitude !== undefined) {
    effective.tempoLatitude = overrides.tempoLatitude;
    provenance.tempoLatitude = source;
  }
}

function ancestorChain(scenario: Scenario, leafId: number): GroupDefinition[] {
  const chain: GroupDefinition[] = [];
  const visited = new Set<number>();
  let cursor: number | undefined = leafId;
  while (cursor !== undefined && chain.length < MAX_GROUP_WALK && !visited.has(cursor)) {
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
    if (visited.has(group.id) || depth > MAX_GROUP_WALK) return;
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
