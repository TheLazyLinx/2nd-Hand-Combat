/**
 * What a selected squad's doctrine means on the ground, for the setup map: the approach
 * ring (its doctrine's engagement distance, capped by the longest weapon range among its
 * soldiers, as Rust caps each soldier), the ring it charges within, and a one-line summary.
 *
 * Invariant: pure presentation over Rust-resolved doctrine (falling back to the local resolver
 * while analysis is pending); it never changes the scenario.
 */
import { groupEffectiveDoctrine } from './doctrine';
import { factionColor, resolvedHeldWeaponRange } from './factions';
import { formatWhole } from './format';
import { squadOfExactly } from './squads';
import type { Catalog, Point, Scenario, ScenarioAnalysis } from './types';

/** Doctrine rings around a squad's centre, in metres. */
export interface DoctrineMarks {
  centre: Point;
  color: number;
  engage: number;
  /** `0`: the squad never charges. */
  charge: number;
  summary: string;
}

/** Doctrine marks for `selection` when it is exactly one squad, else `null`. */
export function squadDoctrineMarks(
  scenario: Scenario,
  analysis: ScenarioAnalysis | null,
  catalog: Catalog,
  selection: readonly number[],
): DoctrineMarks | null {
  const groupId = squadOfExactly(scenario, selection);
  const group = scenario.groups.find((g) => g.id === groupId);
  if (groupId === null || !group) return null;
  const members = scenario.units.filter((u) => u.group === groupId);
  const doctrine = groupEffectiveDoctrine(
    analysis,
    scenario,
    groupId,
    catalog.defaultDoctrine,
  ).effective;
  const ranges = members.flatMap((u) => resolvedHeldWeaponRange(analysis, u.id) ?? []);
  const engage =
    ranges.length > 0
      ? Math.min(doctrine.engagementDistance, Math.max(...ranges))
      : doctrine.engagementDistance;
  const centre = {
    x: members.reduce((s, u) => s + u.position.x, 0) / members.length,
    y: members.reduce((s, u) => s + u.position.y, 0) / members.length,
  };
  const parts = [
    group.name,
    `approach ${formatWhole(engage)} m (fire depends on weapon)`,
    doctrine.chargeDistance > 0
      ? `charges within ${formatWhole(doctrine.chargeDistance)} m`
      : 'never charges',
    // Below the lowest line a wounded man collapses before he could fall back.
    doctrine.fallbackHp >= catalog.doctrineRules.fallbackHp.min
      ? `falls back at ${formatWhole(doctrine.fallbackHp)}% HP`
      : 'never falls back',
  ];
  return {
    centre,
    color: factionColor(scenario.factions, group.faction),
    engage,
    charge: doctrine.chargeDistance,
    summary: parts.join(' · '),
  };
}
