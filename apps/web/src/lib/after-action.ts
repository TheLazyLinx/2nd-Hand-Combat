/**
 * After-action report figures derived from Rust's `BattleResult`: the result
 * reason in words, each side's force composition at the end, who broke and rallied along the way,
 * why a side with men left lost a rout, its shot hit rate, and who held each objective.
 * Presentation only: every count comes from Rust, nothing is recomputed from frames.
 */
import type {
  BattleResult,
  FactionResult,
  ObjectiveZoneDefinition,
  ObjectiveZoneSnapshot,
} from './types';

/** One part of a side's final composition; the parts add up to every soldier it fielded. */
export interface CompositionPart {
  key: 'fit' | 'shaken' | 'broken' | 'wia' | 'kia' | 'surrendered' | 'fled';
  label: string;
  count: number;
}

/**
 * Fit / Shaken / Broken / WIA / KIA / Surrendered / Fled, each man once in the first that applies,
 * as Rust ranks a man's fate: killed, incapacitated, fled, surrendered, then a survivor still on
 * the field, broken, shaken or neither. A wound does not move a man between these (#311).
 */
export function composition(entry: FactionResult): CompositionPart[] {
  const fit = entry.survivors - entry.broken - entry.shaken;
  return [
    { key: 'fit', label: 'Fit', count: Math.max(0, fit) },
    { key: 'shaken', label: 'Shaken', count: entry.shaken },
    { key: 'broken', label: 'Broken', count: entry.broken },
    { key: 'wia', label: 'WIA', count: entry.wia },
    { key: 'kia', label: 'KIA', count: entry.kia },
    { key: 'surrendered', label: 'Surrendered', count: entry.surrendered },
    { key: 'fled', label: 'Fled', count: entry.fled },
  ];
}

/** The side in one line: every man it fielded, those still on the field, its casualties and fled. */
export function headline(entry: FactionResult): string {
  const total = composition(entry).reduce((sum, part) => sum + part.count, 0);
  const men = total === 1 ? '1 man' : `${total} men`;
  return `${men}: ${entry.survivors} on the field, ${entry.casualties} casualties, ${entry.fled} fled`;
}

/**
 * The survivors three ways, which overlap: those able to fight (not broken), those unhurt, and the
 * walking wounded, whatever their nerve.
 */
export function survivorTotals(entry: FactionResult) {
  return {
    effective: entry.survivors - entry.broken,
    unhurt: entry.survivors - entry.walkingWounded,
    walkingWounded: entry.walkingWounded,
  };
}

/**
 * Who broke and who rallied in the course of the battle, each man once however often; `null` when
 * nobody broke. They overlap the final composition: some rallied and fought on, some fell, fled
 * or surrendered.
 */
export function moraleHistory(entry: FactionResult): string | null {
  if (entry.brokeDuring === 0) return null;
  const men = (n: number) => (n === 1 ? '1 man' : `${n} men`);
  const rallied = entry.ralliedDuring === 0 ? 'none rallied' : `${entry.ralliedDuring} rallied`;
  return `${men(entry.brokeDuring)} broke during the battle; ${rallied}.`;
}

/**
 * Why a side lost a rout although it still had men able to fight: they were shaken, and no longer
 * willing to go on (ADR 0014, #324). `null` for any other side or ending.
 */
export function beatenNote(result: BattleResult, entry: FactionResult): string | null {
  const effective = entry.survivors - entry.broken;
  if (result.reason !== 'rout' || entry.faction === result.winner || effective === 0) return null;
  const rallied = entry.rallied > 0 ? `, ${entry.rallied} of them after breaking and rallying` : '';
  const shaken = entry.shaken > 0 ? ` ${entry.shaken} were shaken${rallied}.` : '';
  const men = effective === 1 ? 'Its 1 remaining man was' : `Its ${effective} remaining men were`;
  return `${men} no longer willing to go on.${shaken}`;
}

/**
 * Hits on enemy soldiers per round fired, as a whole percentage; `null` when the side fired
 * nothing. Melee strikes and grenade blasts are not shots, so they count in neither figure.
 */
export function shotHitRate(entry: FactionResult): number | null {
  if (entry.shotsFired === 0) return null;
  return Math.round((entry.hitsLanded / entry.shotsFired) * 100);
}

/** Why the battle ended, in words. */
export function reasonLabel(result: BattleResult): string {
  switch (result.reason) {
    case 'timeout':
      return 'Time limit reached';
    case 'stopped':
      return 'Battle ended early';
    case 'simultaneous_elimination':
      return 'All sides eliminated';
    case 'objective':
      return 'Objectives captured';
    case 'objective_held':
      return 'Objectives held to the time limit';
    case 'stalemate':
      return 'Stalemate';
    case 'broke_off':
      return 'The enemy broke off the fight';
    case 'rout':
      return result.winner === null ? 'All sides routed' : 'Opposing forces routed';
    case 'elimination':
      return 'Opposing forces eliminated';
  }
}

/** Each objective zone and its reported owner. Under fog, null can mean unknown. */
export function objectiveHolders(
  zones: readonly ObjectiveZoneDefinition[],
  state: readonly ObjectiveZoneSnapshot[],
): { id: number; name: string; owner: number | null }[] {
  return zones.map((zone) => ({
    id: zone.id,
    name: zone.name,
    owner: state.find((s) => s.id === zone.id)?.owner ?? null,
  }));
}
