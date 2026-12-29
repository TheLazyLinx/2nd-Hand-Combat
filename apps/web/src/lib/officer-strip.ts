/**
 * Officer Mode squad strip rows: the commander's squads in hierarchy order,
 * each with its fit soldiers and state word from `squadStatus` (so a colour always comes with a
 * label), and one line for its orders: an order still in transit to it, else its active order as
 * the Commander-POV `OfficerSnapshot` reports it, else its own doctrine.
 *
 * Invariant: pure presentation over the fog-filtered frame and the officer snapshot; it decides
 * nothing and reads nothing the commander has not been told.
 */
import type { CompactSnapshotView } from './compact-snapshot';
import { ancestorChain, groupSubtreeIds, orderedGroupsForFaction } from './doctrine';
import { payloadLabel } from './order-plan';
import { squadStatus, type SquadStatus } from './squad-status';
import type { OfficerSnapshot, Scenario } from './types';

export interface StripRow {
  groupId: number;
  name: string;
  /** Depth in the command tree (0 for the top command). */
  depth: number;
  /** `null` before the battle's first frame. */
  status: SquadStatus | null;
  order: string;
  /** Number of groups under this HQ. */
  subordinates: number;
}

/** The one-line order readout for squad `groupId`. */
function directOrder(scenario: Scenario, officer: OfficerSnapshot, groupId: number): string | null {
  const sent = officer.inTransitOrders.filter(
    (o) => o.target.kind === 'group' && o.target.groupId === groupId,
  );
  const latest = sent.at(-1);
  if (latest) return `Order on its way: ${payloadLabel(scenario, latest.payload)}`;
  const active = officer.activeGroupOrders.find((a) => a.groupId === groupId);
  const beaten = active?.beatenZone ? 'Beaten zone' : null;
  if (active?.maneuver) {
    const maneuver = payloadLabel(scenario, active.maneuver);
    return beaten ? `${maneuver} + beaten zone` : maneuver;
  }
  return beaten;
}

/** Never infer delivery or compliance. Name a parent command only from the officer's own log. */
function orderLine(scenario: Scenario, officer: OfficerSnapshot, groupId: number): string {
  const own = directOrder(scenario, officer, groupId);
  if (own) return own;
  for (const group of ancestorChain(scenario, groupId).reverse().slice(1)) {
    const command = directOrder(scenario, officer, group.id);
    if (command) return `Via ${group.name} · ${command}`;
  }
  return 'Own doctrine';
}

/** The strip's rows for the commander's faction; empty before the battle starts. */
export function officerStripRows(
  scenario: Scenario,
  officer: OfficerSnapshot | null,
  frame: CompactSnapshotView | null,
): StripRow[] {
  if (!officer) return [];
  return orderedGroupsForFaction(scenario.groups, officer.playerFaction).map(({ group, depth }) => {
    const members = scenario.units.filter((u) => u.group === group.id).map((u) => u.id);
    return {
      groupId: group.id,
      name: group.name,
      depth,
      subordinates: groupSubtreeIds(scenario.groups, group.id).size - 1,
      status: frame ? squadStatus(frame, members) : null,
      order: orderLine(scenario, officer, group.id),
    };
  });
}
