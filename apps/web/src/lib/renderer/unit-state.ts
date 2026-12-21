/**
 * Per-soldier render state read from a live frame:
 * one shape for both the compact binary view and the JSON snapshot, plus which soldiers
 * draw as commanders or squad leaders.
 *
 * Invariant: pure reads of presentation data; dead and incapacitated soldiers never show a
 * posture or bleeding cue, and fled soldiers have no state (they are no longer drawn).
 */

import type { CompactSnapshotView } from '../compact-snapshot';
import type { Behavior, GroupSnapshot, MoraleStateKind, Scenario, UnitPlacement } from '../types';

export interface UnitState {
  /** The frame holds this soldier (false when hidden by fog or fled). */
  hasState: boolean;
  x: number;
  y: number;
  /** `null` when the frame withholds the soldier's exact HP (an enemy, option off). */
  hp: number | null;
  dead: boolean;
  incapacitated: boolean;
  lightlyWounded: boolean;
  bleeding: boolean;
  surrendered: boolean;
  prone: boolean;
  kneeling: boolean;
  /** Crouched to fit his cover or a gun's sights (ADR 0027). */
  crouched: boolean;
  /** Ducked below his cover between shots (ADR 0027). */
  ducked: boolean;
  moraleState: MoraleStateKind | null;
  behavior: Behavior | null;
  /** Out of the Officer Mode commander's sight: drawn where he was last seen or reported. */
  reported: boolean;
}

/** The soldier's state in `compact`; at his placement, stateless, when it does not hold him. */
export function readUnitState(
  placement: UnitPlacement,
  compact: CompactSnapshotView | null,
): UnitState {
  const idx = compact?.indexOf(placement.id);
  if (compact && idx !== undefined) {
    const behavior = compact.behavior(idx);
    const dead = behavior === 'dead';
    const incapacitated = behavior === 'incapacitated';
    const down = dead || incapacitated;
    return {
      hasState: behavior !== 'fled',
      x: compact.x(idx),
      y: compact.y(idx),
      hp: compact.hp(idx),
      dead,
      incapacitated,
      lightlyWounded: !down && compact.injuryState(idx) === 'lightlyWounded',
      bleeding: !dead && compact.bleeding(idx),
      surrendered: behavior === 'surrendered',
      prone: !down && compact.prone(idx),
      kneeling: !down && compact.kneeling(idx),
      crouched: !down && compact.crouched(idx),
      ducked: !down && compact.ducked(idx),
      moraleState: compact.moraleState(idx),
      behavior,
      reported: compact.reportAge(idx) !== null,
    };
  }
  return {
    hasState: false,
    x: placement.position.x,
    y: placement.position.y,
    hp: 0,
    dead: false,
    incapacitated: false,
    lightlyWounded: false,
    bleeding: false,
    surrendered: false,
    prone: false,
    kneeling: false,
    crouched: false,
    ducked: false,
    moraleState: null,
    behavior: null,
    reported: false,
  };
}

/**
 * Soldiers drawn as commanders (the active commander and leaders of groups with sub-groups) and
 * as squad leaders. Live acting leaders come from `groups`; before a battle, the scenario's.
 */
export function unitRoleSets(
  scenario: Scenario,
  groups: readonly GroupSnapshot[],
  activeCommanderId: number | null,
) {
  const parentGroupIds = new Set<number>();
  for (const g of scenario.groups) {
    if (g.parent !== undefined) parentGroupIds.add(g.parent);
  }
  const commanderIds = new Set<number>();
  const leaderIds = new Set<number>();
  if (activeCommanderId !== null) commanderIds.add(activeCommanderId);
  const add = (groupId: number, leaderId: number) =>
    (parentGroupIds.has(groupId) ? commanderIds : leaderIds).add(leaderId);
  if (groups.length > 0) {
    for (const g of groups) if (g.leaderId !== null) add(g.groupId, g.leaderId);
  } else {
    for (const g of scenario.groups) if (g.leader !== undefined) add(g.id, g.leader);
  }
  return { commanderIds, leaderIds };
}
