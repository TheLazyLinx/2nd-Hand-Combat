/**
 * Which squads the player means when he picks some on the map or calls up a group he made. Pure; the
 * choice is kept by `OfficerOrders`.
 */
import { groupSubtreeIds } from './doctrine';
import type { Scenario } from './types';

/** Squads picked together, and whether the officer goes with them. */
export interface SquadChoice {
  squads: readonly number[];
  officer: boolean;
}

const leadsSquads = (scenario: Scenario, groupId: number) =>
  scenario.groups.some((g) => g.parent === groupId);

/**
 * The squads of `faction` with a soldier in `ids`, in the scenario's order. An order to a group that
 * leads squads goes to all of them, so such a group is not picked with the others; `officer` is
 * picked by himself. `leading` keeps such groups, to place all the men in `ids`.
 */
export function chosenSquads(
  scenario: Scenario,
  faction: number,
  ids: readonly number[],
  officer: number | null,
  leading = false,
): SquadChoice {
  const picked = new Set(ids);
  const groups = new Set(
    scenario.units
      .filter((u) => u.faction === faction && picked.has(u.id) && u.id !== officer)
      .map((u) => u.group),
  );
  return {
    squads: scenario.groups
      .filter((g) => groups.has(g.id) && (leading || !leadsSquads(scenario, g.id)))
      .map((g) => g.id),
    officer: officer !== null && picked.has(officer),
  };
}

/** `choice` without the groups that lead another squad in it: an order to them reaches that too. */
export function withoutLeaders(scenario: Scenario | null, choice: SquadChoice): SquadChoice {
  const leads = (id: number) => {
    const led = scenario ? groupSubtreeIds(scenario.groups, id) : new Set<number>();
    return choice.squads.some((other) => other !== id && led.has(other));
  };
  return { ...choice, squads: choice.squads.filter((id) => !leads(id)) };
}

/** Whether two choices pick the same. */
export const sameChoice = (a: SquadChoice, b: SquadChoice): boolean =>
  a.officer === b.officer &&
  a.squads.length === b.squads.length &&
  a.squads.every((id) => b.squads.includes(id));
