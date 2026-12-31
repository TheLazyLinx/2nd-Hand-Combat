/**
 * A squad's state at a glance for the battle roster: how many of its soldiers are still able to
 * fight, and one word for how it is holding up (from their live behaviour and morale). Three things
 * are kept apart (#309): who is still on the field, who of them can fight (Rust's
 * `is_combat_effective`: a broken man cannot, routing or waiting beside his leader), and how they
 * hold up. A broken man stays on the field and in the word, so a squad that broke still shows it.
 * Soldiers the viewer cannot see (fog of war) count as unknown, never as lost, and a squad whose
 * morale he is not told never reads as steady. In Officer Mode's Commander view, soldiers out of
 * the commander's sight count as last reported, morale included, with the report's age.
 *
 * Invariant: pure presentation over the live frame; it decides nothing. A man whose morale is
 * withheld is broken only if he is seen routing.
 */
import { OUT_OF_ACTION, type CompactSnapshotView } from './compact-snapshot';

export type SquadTone =
  'steady' | 'wary' | 'shaken' | 'pinned' | 'broken' | 'out' | 'untold' | 'unknown';

export interface SquadStatus {
  /** Known able to fight: on the field and not broken. */
  fit: number;
  /** On the field but broken: routing, or waiting beside his leader. */
  broken: number;
  total: number;
  tone: SquadTone;
  label: string;
  /** Seconds since the oldest word of any of its soldiers; `null` when all are seen now. */
  reportAge: number | null;
}

const LABELS: Record<SquadTone, string> = {
  steady: 'Steady',
  wary: 'Wary',
  shaken: 'Shaken',
  pinned: 'Pinned',
  broken: 'Broken',
  out: 'Out of action',
  untold: 'Morale unknown',
  unknown: 'Not spotted',
};

type Summary = NonNullable<ReturnType<CompactSnapshotView['unitSummary']>>;

/** On the field: not dead, badly wounded, taken or gone. */
const present = (s: Summary) => !OUT_OF_ACTION.has(s.behavior);

/** Broken, as far as the viewer can tell: his morale says so, or he is seen running. */
const isBroken = (s: Summary) => s.behavior === 'routing' || s.morale === 'broken';

/** Whether a man the frame shows so can fight: on the field and not broken. */
export const canFight = (s: Summary | null): boolean => s !== null && present(s) && !isBroken(s);

/** Status of the squad made of soldiers `memberIds` in `snapshot`. */
export function squadStatus(
  snapshot: CompactSnapshotView,
  memberIds: readonly number[],
): SquadStatus {
  const seen = memberIds.flatMap((id) => snapshot.unitSummary(id) ?? []);
  const standing = seen.filter(present);
  const fit = standing.filter((s) => !isBroken(s));
  const broken = standing.length - fit.length;
  const total = memberIds.length;
  let tone: SquadTone;
  if (seen.length === 0) tone = 'unknown';
  else if (standing.length === 0) tone = seen.length === total ? 'out' : 'unknown';
  else if (broken / standing.length >= 0.5) tone = 'broken';
  else {
    const share = (test: (s: Summary) => boolean) => fit.filter(test).length / fit.length;
    if (share((s) => s.behavior === 'pinned' || s.morale === 'pinned') >= 0.5) tone = 'pinned';
    else if (fit.some((s) => s.morale === 'shaken' || s.morale === 'pinned')) tone = 'shaken';
    else if (fit.some((s) => s.morale === null && s.stateWithheld)) tone = 'untold';
    else if (fit.some((s) => s.morale === 'wary')) tone = 'wary';
    else tone = 'steady';
  }
  const ages = seen.flatMap((s) => s.reportAge ?? []);
  const reportAge = ages.length > 0 ? Math.max(...ages) : null;
  // The men who broke are still there: the word says so even while the rest hold.
  const label =
    broken > 0 && tone !== 'broken' ? `${LABELS[tone]}, ${broken} broken` : LABELS[tone];
  return { fit: fit.length, broken, total, tone, label, reportAge };
}
