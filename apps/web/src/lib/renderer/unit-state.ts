/**
 * Per-soldier render state read from a live frame (split from `battle-layer.ts`, review
 * ARCH-1): one shape for both the compact binary view and the JSON snapshot, plus which soldiers
 * draw as commanders or squad leaders.
 *
 * Invariant: pure reads of presentation data; dead and incapacitated soldiers never show a
 * posture or bleeding cue, and fled soldiers have no state (they are no longer drawn).
 */

import type { CompactSnapshotView } from '../compact-snapshot';
import type {
  Behavior,
  GroupSnapshot,
  MoraleStateKind,
  Scenario,
  UnitPlacement,
  UnitSnapshot,
} from '../types';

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
  moraleState: MoraleStateKind | null;
  behavior: Behavior | null;
}

/** The soldier's state in `compact` or `snapshots`; at his placement, stateless, in neither. */
export function readUnitState(
  placement: UnitPlacement,
  compact: CompactSnapshotView | null,
  snapshots: ReadonlyMap<number, UnitSnapshot> | null,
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
      moraleState: compact.moraleState(idx),
      behavior,
    };
  }
  const st = compact ? undefined : snapshots?.get(placement.id);
  if (st) {
    const dead = st.behavior === 'dead';
    const incapacitated = st.behavior === 'incapacitated';
    const down = dead || incapacitated;
    return {
      hasState: st.behavior !== 'fled',
      x: st.position.x,
      y: st.position.y,
      hp: st.hp,
      dead,
      incapacitated,
      lightlyWounded: !down && st.vitals?.injury === 'lightlyWounded',
      bleeding: !dead && (st.vitals?.bleeding ?? false),
      surrendered: st.behavior === 'surrendered',
      prone: !down && st.morale?.stance === 'prone',
      kneeling: !down && st.morale?.stance === 'kneeling',
      moraleState: st.morale?.state ?? null,
      behavior: st.behavior,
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
    moraleState: null,
    behavior: null,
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
