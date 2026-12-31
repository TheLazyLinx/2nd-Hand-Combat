/**
 * Officer Mode briefing and hint helpers (ADR 0021 Part B): default commander and squad choices
 * for a faction, the `officerMode` scenario block, and the map hint for the armed order tool.
 * Pure functions; Rust validates the resulting scenario before a battle starts.
 */
import { orderedGroupsForFaction } from './doctrine';
import { formatDecimal } from './format';
import type { ArmedOrderTool } from './order-plan';
import type { GroupSnapshot, OfficerExperience, Scenario } from './types';

/**
 * The soldier who commands when none is chosen, as Rust's `pick_initial_commander` picks him: of the
 * faction's root groups in ID order, the first with a leader of its own or, failing that, any
 * soldier of its own (lowest ID); else the faction's lowest-ID soldier.
 */
export function defaultCommanderForFaction(s: Scenario, factionId: number): number | null {
  const own = s.units.filter((u) => u.faction === factionId).sort((a, b) => a.id - b.id);
  const rootGroups = s.groups
    .filter((g) => g.faction === factionId && g.parent === undefined)
    .sort((a, b) => a.id - b.id);
  for (const group of rootGroups) {
    const members = own.filter((u) => u.group === group.id);
    const leader = members.find((u) => u.id === group.leader) ?? members[0];
    if (leader) return leader.id;
  }
  return own[0]?.id ?? null;
}

/** `base` with its `officerMode` block set to the briefing choices. */
export function withOfficerConfig(
  base: Scenario,
  factionId: number,
  cmdId: number | null,
  allowAll: boolean,
): Scenario {
  return {
    ...base,
    officerMode: {
      playerFaction: factionId,
      ...(cmdId !== null ? { commanderUnitId: cmdId } : {}),
      allowAllSeeingViewer: allowAll,
    },
  };
}

/**
 * `base` with the starting commander's experience set to `experience` (ADR 0024 §1); `null`
 * keeps the authored tier. `cmdId === null` means the automatic root-command choice.
 */
export function withCommanderExperience(
  base: Scenario,
  factionId: number,
  cmdId: number | null,
  experience: OfficerExperience | null,
): Scenario {
  const target = cmdId ?? defaultCommanderForFaction(base, factionId);
  if (experience === null || target === null) return base;
  return {
    ...base,
    units: base.units.map((u) => (u.id === target ? { ...u, officerExperience: experience } : u)),
  };
}

/**
 * `s` as the player's officer knows it before the battle: without the other factions' soldiers and
 * guns. For drawing only; Rust always gets the whole scenario.
 */
export function withoutEnemyDeployment(s: Scenario): Scenario {
  const player = s.officerMode?.playerFaction;
  if (player === undefined) return s;
  const theirs = new Set(s.groups.filter((g) => g.faction !== player).map((g) => g.id));
  return {
    ...s,
    units: s.units.filter((u) => u.faction === player),
    emplacedWeapons: s.emplacedWeapons?.filter(
      (m) =>
        (m.initialFaction ?? player) === player &&
        (m.assignedGroup === undefined || !theirs.has(m.assignedGroup)),
    ),
  };
}

/**
 * Who leads group `groupId` as the commander knows it: in battle, the leader last seen or reported
 * (`cues`, the frame's group cues); before it, the listed leader if he is in it, else its lowest-ID
 * man, as Rust's `lead_order` picks.
 */
export function knownLeader(
  s: Scenario,
  groupId: number,
  cues: readonly GroupSnapshot[] | null = null,
): number | null {
  const cue = cues?.find((c) => c.groupId === groupId);
  if (cue) return cue.leaderId;
  const men = s.units.filter((u) => u.group === groupId).sort((a, b) => a.id - b.id);
  const listed = s.groups.find((g) => g.id === groupId)?.leader;
  return (men.find((u) => u.id === listed) ?? men[0])?.id ?? null;
}

/**
 * The groups officer `commanderId` may follow, in strip order: all of his side's but one he leads
 * himself, as far as he knows (#335). His own group is offered while someone else leads it.
 */
export function followableGroups(
  s: Scenario,
  factionId: number,
  commanderId: number | null,
  cues: readonly GroupSnapshot[] | null = null,
) {
  return orderedGroupsForFaction(s.groups, factionId).filter(
    ({ group }) => commanderId === null || knownLeader(s, group.id, cues) !== commanderId,
  );
}

/**
 * The faction's first squad as the default order recipient, and the first group its officer may
 * follow as the follow target.
 */
export function defaultSquadChoice(
  s: Scenario,
  factionId: number,
): { target: string; followGroupId: number | null } {
  const first = orderedGroupsForFaction(s.groups, factionId)[0]?.group.id;
  const officer = s.officerMode?.commanderUnitId ?? defaultCommanderForFaction(s, factionId);
  const followGroupId = followableGroups(s, factionId, officer)[0]?.group.id ?? null;
  return first === undefined
    ? { target: 'nearby', followGroupId: null }
    : { target: `group:${first}`, followGroupId };
}

/** Status-bar hint for what a map click will do. */
export function officerMapHint(
  briefing: boolean,
  tool: ArmedOrderTool,
  beatenRadius: number,
  recordingPlan: boolean,
  noRecipient = false,
): string {
  if (briefing) return 'DRAG SQUADS INTO PLACE · DRAG A BOX TO SELECT SEVERAL';
  if (tool === 'requestFire') return 'CLICK MAP TO DIRECT THE BATTERY · AT LEAST 5 S DELAY';
  if (recordingPlan) {
    return tool === 'inspect'
      ? 'RECORDING · RIGHT CLICK ADDS A MOVE · ESC STOPS RECORDING'
      : 'RECORDING · CLICK TO ADD A STEP · ESC STOPS RECORDING';
  }
  switch (tool) {
    case 'commanderMove':
      return 'CLICK MAP TO MOVE COMMANDER (ZERO DELAY)';
    case 'inspect':
      if (noRecipient) return 'NO RECIPIENT · CLICK OR BOX SQUADS TO GIVE ORDERS';
      return 'CLICK OR BOX SQUADS · RIGHT CLICK SENDS THEM · SHIFT LINES UP ORDERS';
    case 'moveAdvance':
      return 'CLICK MAP FOR SQUAD MOVE / ADVANCE DESTINATION';
    case 'holdAtPoint':
      return 'CLICK MAP FOR HOLD POSITION';
    case 'assaultCharge':
      return 'CLICK MAP FOR ASSAULT / CHARGE TARGET';
    case 'fallBackRally':
      return 'CLICK MAP FOR FALL BACK / RALLY POINT';
    case 'beatenZone':
      return `CLICK MAP FOR BEATEN ZONE CENTRE (${formatDecimal(beatenRadius, 1)} m)`;
  }
}
