/**
 * What the player may change of two linked battles without touching who fights them: the plan and
 * the starting places of the first battle, and the doctrine of his side and its squads before either.
 *
 * Invariants:
 * - Plans and places are always worked out from the preset, so any choice can be taken back.
 * - Nothing here adds, removes or equips a man, or changes the enemy or the second battle.
 */
import { copy } from './editor';
import { placeSquads, type Posts } from './regroup';
import type {
  Deployment,
  DoctrineOverrides,
  OperationPreset,
  OperationSetup,
  Scenario,
} from './types';

/** `setup` with the first battle fought by plan number `index` of `preset`. */
export function withPlan(
  preset: OperationPreset,
  setup: OperationSetup,
  index: number,
): OperationSetup {
  const given = preset.plans[index]?.squads ?? [];
  const groups = setup.first.groups.map((group) => {
    if (group.faction !== setup.faction) return group;
    const authored = preset.setup.first.groups.find((g) => g.id === group.id)?.standingPlan;
    const standingPlan = given.find((squad) => squad.group === group.id)?.plan ?? authored;
    const next = { ...group };
    if (standingPlan) next.standingPlan = standingPlan;
    else delete next.standingPlan;
    return next;
  });
  return { ...setup, first: { ...setup.first, groups } };
}

/** `setup` with the squads in `posts` in their starting areas; `null` when one has no room. */
export function withStarts(
  preset: OperationPreset,
  setup: OperationSetup,
  posts: Posts,
): OperationSetup | null {
  const { first, startAreas } = preset.setup;
  const units = placeSquads(first.units, first.groups, startAreas, posts);
  return units && { ...setup, first: { ...setup.first, units } };
}

/** `scenario` after `change` to the doctrine of its sides and groups. It keeps the same map. */
export function withDoctrine(scenario: Scenario, change: (draft: Scenario) => void): Scenario {
  const { factions, groups } = scenario;
  const draft = { ...scenario, factions: copy(factions), groups: copy(groups) };
  change(draft);
  return draft;
}

/** The doctrine the player gave his side and its squads in the break. */
export interface BreakDoctrine {
  side: DoctrineOverrides;
  squads: Readonly<Record<number, DoctrineOverrides>>;
}

/** What `scenario` has as the doctrine of `faction`. */
export function doctrineOf(scenario: Scenario, faction: number): BreakDoctrine {
  const own = scenario.groups.filter((g) => g.faction === faction);
  return {
    side: scenario.factions.find((f) => f.id === faction)?.doctrine ?? {},
    squads: Object.fromEntries(own.map((g) => [g.id, g.doctrine])),
  };
}

export function underDoctrine(deployment: Deployment, doctrine: BreakDoctrine): Deployment {
  const groups = deployment.groups.map((g) => ({
    ...g,
    doctrine: doctrine.squads[g.id] ?? g.doctrine,
  }));
  return { ...deployment, doctrine: doctrine.side, groups };
}
