/**
 * What the player may change of two linked battles without touching who fights them: the plan for
 * either, the starting places of the first, and the doctrine of his side and its squads before each.
 *
 * Invariants:
 * - Plans and places are always worked out from the preset, so any choice can be taken back.
 * - Nothing here adds, removes or equips a man, or changes the enemy or the second battle.
 *
 * `commanded` is the same operation for Officer Mode, where the player gives orders instead.
 */
import { copy } from './editor';
import {
  defaultCommanderForFaction,
  withCommanderExperience,
  withOfficerConfig,
} from './officer-setup';
import { placeSquads, type Posts, type Stands } from './regroup';
import type {
  Deployment,
  DoctrineOverrides,
  OfficerExperience,
  OperationPlan,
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

/** `deployment` with its squads under `plan`; those it does not list keep the author's orders. */
export function underPlan(deployment: Deployment, plan: OperationPlan | undefined): Deployment {
  if (!plan) return deployment;
  const groups = deployment.groups.map((group) => {
    const given = plan.squads.find((squad) => squad.group === group.id);
    return given ? { ...group, standingPlan: given.plan } : group;
  });
  return { ...deployment, groups };
}

/** What the player settles before he commands an operation in person. */
export interface CommandChoices {
  /** `null` for the officer at the top of the side. */
  commander: number | null;
  /** `null` as authored. */
  experience: OfficerExperience | null;
  allowAllSeeing: boolean;
  seed: number;
}

/**
 * The operation of `preset` with the player in command of its side. His men have no plan and hold
 * where they are until he orders them, or they would attack without him. The enemy keeps its plans.
 */
export function commanded(preset: OperationPreset, choices: CommandChoices): OperationSetup {
  const { setup } = preset;
  const { faction } = setup;
  const commander = choices.commander ?? defaultCommanderForFaction(setup.first, faction);
  const waiting = (battle: Scenario): Scenario => ({
    ...battle,
    factions: battle.factions.map((f) =>
      f.id === faction ? { ...f, doctrine: { ...f.doctrine, mission: 'hold' } } : f,
    ),
    groups: battle.groups.map((group) => {
      if (group.faction !== faction) return group;
      const waits = { ...group };
      delete waits.standingPlan;
      return waits;
    }),
  });
  const seeded = { ...waiting(setup.first), seed: choices.seed };
  const first = withCommanderExperience(seeded, faction, commander, choices.experience);
  const config = (battle: Scenario) =>
    withOfficerConfig(battle, faction, commander, choices.allowAllSeeing);
  // Rust gives the second battle the same setting. It is here for the map, which hides the enemy.
  return { ...setup, first: config(first), second: config(waiting(setup.second)) };
}

/**
 * `setup` with the squads in `posts` in their starting areas and the men in `stands` where the player
 * dragged them; `null` when one has no room. Only their places change.
 */
export function withStarts(
  preset: OperationPreset,
  setup: OperationSetup,
  posts: Posts,
  stands?: Stands,
): OperationSetup | null {
  const { first, startAreas } = preset.setup;
  const placed = placeSquads(first.units, first.groups, startAreas, posts, stands);
  if (!placed) return null;
  const at = new Map(placed.map((u) => [u.id, u.position]));
  const units = setup.first.units.map((u) => ({ ...u, position: at.get(u.id) ?? u.position }));
  return { ...setup, first: { ...setup.first, units } };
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
