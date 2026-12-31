/**
 * The break between two linked battles in plain words: how the first one ended and whether there is
 * a second, who is missing and why, how the men are holding up, how much a squad's losses still
 * weigh on it, how the map has moved, and which squad leaders were lost. Wording only: every figure is Rust's (`RegroupReport`).
 */
import { formatDecimal } from './format';
import type { LostLeader, SecondLeaders } from './regroup';
import type {
  Doctrine,
  EndReason,
  Fate,
  GroupDefinition,
  OperationSetup,
  RegroupReport,
  SquadTally,
  Verdict,
} from './types';

export const counted = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

export const FATE_LABELS: Record<Fate, string> = {
  fit: 'Fit',
  killed: 'Killed',
  incapacitated: 'Badly wounded',
  broken: 'Broken, out of the fight',
  fled: 'Fled',
  surrendered: 'Surrendered',
};

const ENDINGS: Record<EndReason, string> = {
  stopped: 'You ended the first battle before it was decided.',
  drawn: 'Nobody won the first battle.',
  lost: 'The first battle was lost.',
  notSecured: 'The enemy is still there, and an objective is not in your hands.',
  noCommander: 'Nobody is left to command.',
  noSquad: 'No squad has a man fit to fight.',
};

/** The headline and the reason under it. */
export function verdictWords(verdict: Verdict): { title: string; reason: string } {
  if (verdict.kind === 'ends')
    return { title: 'The operation is over', reason: ENDINGS[verdict.reason] };
  return {
    title: 'You can fight on',
    reason: verdict.secured
      ? 'You won, and every objective is in your hands.'
      : 'The enemy was driven off. Your men take over the position in the break.',
  };
}

/** Officer Mode: who commands the second battle. `null` in Skirmish, or when there is none. */
export function commandWords(setup: OperationSetup, report: RegroupReport): string | null {
  const { commander } = report;
  if (commander === null) return null;
  if (commander === setup.first.officerMode?.commanderUnitId)
    return `You still command as soldier #${commander}.`;
  const squad = report.men.find((man) => man.id === commander)?.group;
  const name = setup.first.groups.find((g) => g.id === squad)?.name;
  return `Command has passed to soldier #${commander}${name ? ` of ${name}` : ''}. You go on as him.`;
}

/** The men of a squad who are missing, by reason, each man once. */
export function missingMen(tally: SquadTally): { label: string; count: number }[] {
  const fates = ['killed', 'incapacitated', 'broken', 'fled', 'surrendered'] as const;
  return fates
    .map((fate) => ({ label: FATE_LABELS[fate], count: tally[fate] }))
    .filter(({ count }) => count > 0);
}

/** Who comes for the men taken prisoner, one for each. */
export const replacementWords = (n: number): string =>
  n === 1
    ? 'A fresh man takes the place of the one taken prisoner.'
    : `${n} fresh men take the places of those taken prisoner.`;

/** How the ready men are holding up. They add up to the ready men. */
export function nerve(tally: SquadTally): { steady: number; wary: number; shaken: number } {
  const { fit, fitWary: wary, fitShaken: shaken } = tally;
  return { steady: fit - wary - shaken, wary, shaken };
}

/**
 * What the squad's dead and badly wounded still do to its morale, `weigh` being Rust's share. Those
 * who had broken before they fell do not count.
 */
export function lossesWords(tally: SquadTally, weigh: number): string {
  const fallen = tally.killed + tally.incapacitated - tally.fellBroken;
  if (fallen === 0) return 'No losses weigh on this squad.';
  const share = (fallen / tally.started) * weigh;
  const how = share < 0.1 ? 'a little' : share < 0.25 ? 'noticeably' : 'heavily';
  const eased = weigh === 0.5 ? 'half as much' : `${formatDecimal(weigh * 100)}% as much`;
  return `Its ${counted(fallen, 'fallen man', 'fallen men')} still ${fallen === 1 ? 'weighs' : 'weigh'} on it ${how}, but only ${eased} as before the break.`;
}

/** What men under this doctrine set out to do. */
export function taskWords({ mission, chargeDistance }: Doctrine): string {
  const stay = mission === 'hold' ? 'hold their position' : 'patrol';
  const charge =
    chargeDistance > 0 ? `charge within ${formatDecimal(chargeDistance, 1)} m` : 'never charge';
  return `${stay} and ${charge}`;
}

/** What the hour between the battles is for: getting ready to attack, or the enemy's own march. */
export const hourWords = (attacks: boolean): string =>
  attacks
    ? 'About an hour goes by. Fresh men come up, and your squads form up to attack. The enemy has the same hour to get ready.'
    : "About an hour goes by. Word has to reach the enemy's line, and a fresh unit has to form up and march here.";

/** How the map has moved, `null` if it has not. */
export function shiftWords(mapShift: number): string | null {
  if (mapShift === 0) return null;
  const [way, back] = mapShift > 0 ? ['east', 'west'] : ['west', 'east'];
  const metres = Math.abs(mapShift);
  return `The map has moved ${metres} m ${way}, so the ground you fought over is now ${metres} m further ${back} on it.`;
}

/** `lost` by number and squad, from the squads of both battles. */
function named(groups: readonly GroupDefinition[], lost: readonly LostLeader[]): string {
  const name = ({ id, groupId }: LostLeader) =>
    `#${id} (${groups.find((g) => g.id === groupId)?.name ?? 'no squad'})`;
  return lost.map(name).join(', ');
}

/** The leaders lost in the first battle, or "none". */
export const lostLeaderWords = (setup: OperationSetup, lost: readonly LostLeader[]): string =>
  named([...setup.first.groups, ...setup.second.groups], lost) || 'none';

/** The leaders lost in the second battle. A man out of sight is not said to have come through. */
export function secondLeaderWords(
  setup: OperationSetup,
  { lost, reportedLost, unknown }: SecondLeaders,
): string {
  const groups = [...setup.first.groups, ...setup.second.groups];
  const said = [
    named(groups, lost),
    reportedLost.length > 0 ? `${named(groups, reportedLost)} when last reported` : '',
    unknown.length > 0 ? `no word of ${named(groups, unknown)}` : '',
  ];
  return said.filter(Boolean).join('; ') || 'none';
}
