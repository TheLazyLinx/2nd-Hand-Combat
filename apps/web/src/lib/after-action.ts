/**
 * After-action report figures derived from Rust's `BattleResult`: the result
 * reason in words, each side's force composition at the end, its shot hit rate, and who held each
 * objective. Presentation only: every count comes from Rust, nothing is recomputed from frames.
 */
import type {
  BattleResult,
  FactionResult,
  ObjectiveZoneDefinition,
  ObjectiveZoneSnapshot,
} from './types';

/** One part of a side's final composition; the parts add up to every soldier it fielded. */
export interface CompositionPart {
  key: 'fit' | 'walking-wounded' | 'wia' | 'kia' | 'surrendered' | 'fled';
  label: string;
  count: number;
}

/**
 * Fit / Walking wounded / WIA / KIA / Surrendered / Fled. Rust's survivors include the walking
 * wounded, and its casualties are KIA + WIA + surrendered, so these six never overlap.
 */
export function composition(entry: FactionResult): CompositionPart[] {
  return [
    { key: 'fit', label: 'Fit', count: Math.max(0, entry.survivors - entry.walkingWounded) },
    { key: 'walking-wounded', label: 'Walking wounded', count: entry.walkingWounded },
    { key: 'wia', label: 'WIA', count: entry.wia },
    { key: 'kia', label: 'KIA', count: entry.kia },
    { key: 'surrendered', label: 'Surrendered', count: entry.surrendered },
    { key: 'fled', label: 'Fled', count: entry.fled },
  ];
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
