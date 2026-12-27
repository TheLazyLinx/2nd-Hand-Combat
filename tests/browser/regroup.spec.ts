// The break between two linked battles, worked out from a report (lib/regroup.ts and
// lib/regroup-words.ts): posting whole squads, pits that face away, accounting for every man, and
// what the player is told.
import { expect, test } from '@playwright/test';
import {
  breakScenario,
  briefingScenario,
  deploy,
  leadersLostInFirst,
  menInBlindPits,
  readySquads,
  secondScenario,
  spentSquads,
  withPost,
} from '../../apps/web/src/lib/regroup';
import {
  lossesWords,
  missingMen,
  nerve,
  shiftWords,
  verdictWords,
} from '../../apps/web/src/lib/regroup-words';
import type { EndReason, RegroupReport, SquadTally } from '../../apps/web/src/lib/types';
import { OUTPOST, RESERVE, twoSquads } from './operation-fixture';

const setup = twoSquads([]);
const FRENCH_GROUPS = [1, 2, 3];

function tally(group: number, rest: Partial<SquadTally> = {}): SquadTally {
  const none = { fitWounded: 0, fitWary: 0, fitShaken: 0, broken: 0, killed: 0 };
  const gone = { incapacitated: 0, fled: 0, surrendered: 0 };
  return { faction: 0, group, leader: null, started: 4, fit: 4, ...none, ...gone, ...rest };
}

function report(rest: Partial<RegroupReport> = {}): RegroupReport {
  return {
    faction: 0,
    result: { winner: 0, reason: 'objective_held', elapsed: 10, factions: [] },
    verdict: { kind: 'goesOn', secured: true },
    squads: [tally(1), tally(2)],
    men: [],
    lossesWeigh: 0.5,
    reinforcements: [3],
    mapShift: setup.mapShift,
    deploymentAreas: setup.deploymentAreas,
    pits: [],
    deployment: {
      doctrine: {},
      groups: setup.second.groups.filter((g) => FRENCH_GROUPS.includes(g.id)),
      units: setup.second.units.filter((u) => u.faction === 0),
    },
    ...rest,
  };
}

const places = (r: RegroupReport, posts: Record<number, number>, group: number) =>
  deploy(r, posts)?.units.flatMap((u) => (u.group === group ? [u.position] : []));

test('a squad is posted whole, on free places only', { tag: '@smoke' }, () => {
  const r = report();
  expect(deploy(r, {})).toEqual(r.deployment);
  const [, north, rear] = r.deploymentAreas;

  expect(places(r, { 1: 1 }, 1)).toEqual(north.places.slice(0, 4));
  // Everybody else stays, and the report itself is untouched.
  expect(places(r, { 1: 1 }, 2)).toEqual(places(r, {}, 2));
  expect(deploy(r, {})).toEqual(r.deployment);
  // The rear takes both, one behind the other, but the north side has five places for eight men.
  expect(places(r, { 1: 2, 2: 2 }, 2)).toEqual(rear.places.slice(4, 8));
  expect(deploy(r, { 1: 1, 2: 1 })).toBeNull();
  // An area without places takes nobody.
  expect(deploy(r, { 1: 0 })).toBeNull();
  expect(withPost(withPost({}, 1, 2), 1, null)).toEqual({});

  // A place somebody stands on already is passed over.
  const squatting = structuredClone(r);
  squatting.deployment!.units.find((u) => u.id === 31)!.position = { ...rear.places[0] };
  expect(places(squatting, { 1: 2 }, 1)).toEqual(rear.places.slice(1, 5));
});

test('one man left is still a squad that can be posted', () => {
  const r = report({ squads: [tally(1, { fit: 1, killed: 3 }), tally(2, { fit: 0, fled: 4 })] });
  r.reinforcements = [];
  r.deployment!.units = r.deployment!.units.filter((u) => u.id === 1);
  const { fought, fresh } = readySquads(r, r.deployment!);
  expect(fought.map((s) => s.group.id)).toEqual([1]);
  expect(fresh).toEqual([]);
  expect(spentSquads(r).map((s) => s.group)).toEqual([2]);
  expect(places(r, { 1: 1 }, 1)).toHaveLength(1);
});

test('men in a pit that faces away are named until they are moved', () => {
  const [a, b] = report().deployment!.units;
  const r = report({
    pits: [
      { position: { ...a.position }, coversFront: false },
      { position: { ...b.position }, coversFront: true },
    ],
  });
  expect(menInBlindPits(r, deploy(r, {})!)).toEqual([a.id]);
  expect(menInBlindPits(r, deploy(r, { 1: 1 })!)).toEqual([]);
});

test('nobody of the enemy is on the map of the break', () => {
  const r = report();
  const text = JSON.stringify(breakScenario(setup, r.deployment!));
  for (const secret of [RESERVE.name, 'Vanguard', ...RESERVE.men.map((id) => `:${id}`)])
    expect(text).not.toContain(secret);
  const watching = briefingScenario(setup, { kind: 'faction', factionId: 0 });
  expect(watching.units.map((u) => u.id)).not.toContain(OUTPOST);
  expect(briefingScenario(setup, { kind: 'allSeeing' })).toBe(setup.first);
  // The battle itself needs them, with the player's men as he posted them.
  const posted = deploy(r, { 1: 1 })!;
  const second = secondScenario(setup, posted);
  expect(second.units).toHaveLength(setup.second.units.length);
  expect(second.units.find((u) => u.id === 1)?.position).toEqual(posted.units[0].position);
});

test('every man of a squad is counted once', { tag: '@smoke' }, () => {
  const squad = tally(1, {
    started: 12,
    fit: 6,
    fitWounded: 2,
    fitWary: 3,
    fitShaken: 1,
    killed: 2,
    incapacitated: 1,
    broken: 1,
    fled: 1,
    surrendered: 1,
  });
  const missing = missingMen(squad);
  expect(missing.map((m) => m.label)).toHaveLength(5);
  // The two lightly wounded are among the six ready men, not beside them.
  expect(missing.reduce((sum, m) => sum + m.count, squad.fit)).toBe(squad.started);
  const { steady, wary, shaken } = nerve(squad);
  expect([steady, wary, shaken]).toEqual([2, 3, 1]);
  expect(steady + wary + shaken).toBe(squad.fit);
});

test('the losses, the map and the end are put in words', () => {
  expect(lossesWords(tally(1), 0.5)).toBe('No losses weigh on this squad.');
  // Men who ran are missing, but do not weigh as the fallen do.
  expect(lossesWords(tally(1, { fit: 3, fled: 1 }), 0.5)).toBe('No losses weigh on this squad.');
  const words = (killed: number) => lossesWords(tally(1, { started: 12, killed }), 0.5);
  expect(words(1)).toBe(
    'Its 1 fallen man still weighs on it a little, but only half as much as before the break.',
  );
  expect(words(4)).toContain('4 fallen men still weigh on it noticeably');
  expect(words(7)).toContain('heavily');
  expect(lossesWords(tally(1, { killed: 1 }), 0.4)).toContain('only 40% as much');

  expect(shiftWords(0)).toBeNull();
  expect(shiftWords(100)).toContain('moved 100 m east');
  expect(shiftWords(100)).toContain('100 m further west');
  expect(shiftWords(-60)).toContain('moved 60 m west');

  expect(verdictWords({ kind: 'goesOn', secured: false }).reason).toContain('driven off');
  const reasons: EndReason[] = ['stopped', 'drawn', 'lost', 'notSecured', 'noCommander', 'noSquad'];
  const endings = reasons.map((reason) => verdictWords({ kind: 'ends', reason }));
  expect(new Set(endings.map((e) => e.reason)).size).toBe(reasons.length);
  expect(endings.every((e) => e.title === 'The operation is over')).toBe(true);
});

test('a lost squad leader is named, a slightly wounded one is not', () => {
  const man = { definitionId: 'fr-infantry-1914', rounds: 90, lowOnRounds: false };
  const r = report({
    men: [
      { ...man, id: 1, group: 1, led: 1, fate: 'incapacitated', walkingWounded: false },
      { ...man, id: 2, group: 1, led: null, fate: 'killed', walkingWounded: false },
      { ...man, id: 5, group: 2, led: 2, fate: 'fit', walkingWounded: true },
    ],
  });
  expect(leadersLostInFirst(r)).toEqual([{ id: 1, groupId: 1 }]);
});
