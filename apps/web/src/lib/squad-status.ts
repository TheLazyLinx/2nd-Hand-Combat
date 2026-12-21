/**
 * A squad's state at a glance for the battle roster: how many of its soldiers are still fit to
 * fight, and one word for how it is holding up (from their live behaviour and morale). Soldiers
 * the viewer cannot see (fog of war) count as unknown, never as lost. In Officer Mode's Commander
 * view, soldiers out of the commander's sight count as last reported, with the report's age.
 *
 * Invariant: pure presentation over the live frame; it decides nothing.
 */
import type { CompactSnapshotView } from './compact-snapshot';
import type { Behavior } from './types';

export type SquadTone = 'steady' | 'shaken' | 'pinned' | 'broken' | 'out' | 'unknown';

export interface SquadStatus {
  fit: number;
  total: number;
  tone: SquadTone;
  label: string;
  /** Seconds since the oldest word of any of its soldiers; `null` when all are seen now. */
  reportAge: number | null;
}

/** Behaviours of a soldier no longer in the fight. */
const OUT: ReadonlySet<Behavior> = new Set(['dead', 'incapacitated', 'surrendered', 'fled']);

const LABELS: Record<SquadTone, string> = {
  steady: 'Steady',
  shaken: 'Shaken',
  pinned: 'Pinned',
  broken: 'Broken',
  out: 'Out of action',
  unknown: 'Not spotted',
};

/** Status of the squad made of soldiers `memberIds` in `snapshot`. */
export function squadStatus(
  snapshot: CompactSnapshotView,
  memberIds: readonly number[],
): SquadStatus {
  const seen = memberIds.flatMap((id) => snapshot.unitSummary(id) ?? []);
  const fit = seen.filter((s) => !OUT.has(s.behavior));
  const total = memberIds.length;
  let tone: SquadTone;
  if (seen.length === 0) tone = 'unknown';
  else if (fit.length === 0) tone = seen.length === total ? 'out' : 'unknown';
  else {
    const share = (test: (s: (typeof fit)[number]) => boolean) =>
      fit.filter(test).length / fit.length;
    if (share((s) => s.behavior === 'routing' || s.morale === 'broken') >= 0.5) tone = 'broken';
    else if (share((s) => s.behavior === 'pinned' || s.morale === 'pinned') >= 0.5) tone = 'pinned';
    else if (fit.some((s) => s.morale === 'shaken' || s.morale === 'pinned')) tone = 'shaken';
    else tone = 'steady';
  }
  const ages = seen.flatMap((s) => s.reportAge ?? []);
  const reportAge = ages.length > 0 ? Math.max(...ages) : null;
  return { fit: fit.length, total, tone, label: LABELS[tone], reportAge };
}
