// The break between two linked battles, worked out from a report (lib/regroup.ts and
// lib/regroup-words.ts): posting whole squads, accounting for every man, and what the
// player is told, down to the squad leaders lost in each battle (#312).
import { expect, test } from '@playwright/test';
import { COMPACT_LAYOUT } from '../../apps/web/src/generated/sim-types';
import { CompactSnapshotView } from '../../apps/web/src/lib/compact-snapshot';
import {
  breakScenario,
  briefingScenario,
  deploy,
  freshMen,
  leadersLostInFirst,
  leadersLostInSecond,
  readySquads,
  secondScenario,
  spentSquads,
  withPost,
} from '../../apps/web/src/lib/regroup';
import {
  lossesWords,
  lostLeaderWords,
  missingMen,
  nerve,
  replacementWords,
  secondLeaderWords,
  shiftWords,
  verdictWords,
} from '../../apps/web/src/lib/regroup-words';
import type {
  Behavior,
  EndReason,
  Fate,
  GroupSnapshot,
  ManReport,
  MoraleStateKind,
  RegroupReport,
  SquadTally,
} from '../../apps/web/src/lib/types';
import { OUTPOST, RESERVE, twoSquads } from './operation-fixture';

const setup = twoSquads([]);
const FRENCH_GROUPS = [1, 2, 3];

function tally(group: number, rest: Partial<SquadTally> = {}): SquadTally {
  const none = { fitWounded: 0, fitWary: 0, fitShaken: 0, broken: 0, killed: 0 };
  const gone = { incapacitated: 0, fellBroken: 0, fled: 0, surrendered: 0 };
  return { faction: 0, group, leader: null, started: 4, fit: 4, ...none, ...gone, ...rest };
}

function report(rest: Partial<RegroupReport> = {}): RegroupReport {
  return {
    faction: 0,
    result: { winner: 0, reason: 'objective_held', elapsed: 10, factions: [] },
    verdict: { kind: 'goesOn', secured: true },
    squads: [tally(1), tally(2)],
    men: [],
    commander: null,
    lossesWeigh: 0.5,
    reinforcements: [3],
    replacements: [],
    mapShift: setup.mapShift,
    deploymentAreas: setup.deploymentAreas,
    pits: [],
    leaders: [
      { group: 1, leader: 1 },
      { group: 2, leader: 5 },
    ],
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

test('new men in the place of prisoners keep a squad in the fight', () => {
  // Three of the first squad and all of the second were taken, and one man of the first fell.
  const r = report({
    squads: [tally(1, { fit: 0, surrendered: 3, killed: 1 }), tally(2, { fit: 0, surrendered: 4 })],
  });
  const men = r.deployment!.units;
  const joining = men.filter((u) => u.group === 3).length;
  const [fallen, ...taken] = men.filter((u) => u.group === 1);
  r.deployment!.units = men.filter((u) => u !== fallen);
  const second = men.filter((u) => u.group === 2);
  r.replacements = [...taken, ...second].map((u) => u.id);
  const { fought, fresh } = readySquads(r, r.deployment!);
  expect(fought.map((s) => [s.group.id, s.men.length, s.replacements])).toEqual([
    [1, 3, 3],
    [2, 4, 4],
  ]);
  expect(fresh.map((s) => s.replacements)).toEqual([0]);
  expect(spentSquads(r)).toEqual([]);
  expect(freshMen(r)).toBe(joining + 7);
  expect(replacementWords(1)).toBe('A fresh man takes the place of the one taken prisoner.');
  expect(replacementWords(3)).toBe('3 fresh men take the places of those taken prisoner.');
});

test('nobody of the enemy is on the map of the break', () => {
  const r = report();
  const text = JSON.stringify(breakScenario(setup, r.deployment!));
  for (const secret of [RESERVE.name, ...RESERVE.men.map((id) => `:${id}`)])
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
  // Nor do those who were shot as they ran.
  const shotRunning = tally(1, { fit: 2, killed: 2, fellBroken: 1 });
  expect(lossesWords(shotRunning, 0.5)).toContain('1 fallen man');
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
  const man = { definitionId: 'fr-infantry-1914' };
  const r = report({
    men: [
      { ...man, id: 1, group: 1, led: 1, fate: 'incapacitated', walkingWounded: false },
      { ...man, id: 2, group: 1, led: null, fate: 'killed', walkingWounded: false },
      { ...man, id: 5, group: 2, led: 2, fate: 'fit', walkingWounded: true },
    ],
  });
  expect(leadersLostInFirst(r)).toEqual([{ id: 1, groupId: 1 }]);
});

/** How a man ends the second battle in the viewer's last frame, at tick 100. */
interface Seen {
  id: number;
  behavior?: Behavior;
  morale?: MoraleStateKind;
  hp?: number;
  /** When he was last seen or reported; now unless given. */
  knownTick?: number;
}

function lastFrame(men: Seen[], ledBy: Record<number, number[]> = {}): CompactSnapshotView {
  const O = COMPACT_LAYOUT.offset;
  const buffer = new ArrayBuffer(COMPACT_LAYOUT.unitBytes * men.length);
  const view = new DataView(buffer);
  men.forEach((man, i) => {
    const base = i * COMPACT_LAYOUT.unitBytes;
    view.setFloat64(base + O.hp, man.hp ?? 100, true);
    view.setUint32(base + O.id, man.id, true);
    view.setUint8(base + O.behavior, COMPACT_LAYOUT.behaviors.indexOf(man.behavior ?? 'defending'));
    view.setUint8(base + O.morale, COMPACT_LAYOUT.moraleStates.indexOf(man.morale ?? 'steady'));
    view.setUint32(base + O.knownTick, man.knownTick ?? 100, true);
  });
  const cues = Object.entries(ledBy).map(
    ([groupId, led]) =>
      ({ groupId: Number(groupId), leaderId: led.at(-1), ledBy: led }) as GroupSnapshot,
  );
  return new CompactSnapshotView(100, 10, men.length, buffer, null, [], [], [], null, cues);
}

const ids = (lost: { id: number }[]) => lost.map((l) => l.id);

test('a squad leader is lost by the same measure in either battle', () => {
  // Each man leads his own squad, and ends both battles the same way.
  const ends: [Fate, Omit<Seen, 'id'>, walkingWounded?: boolean][] = [
    ['broken', { behavior: 'routing', morale: 'broken' }],
    // Rallied before the end: shaken, but in the fight.
    ['fit', { behavior: 'defending', morale: 'shaken' }],
    ['fled', { behavior: 'fled', morale: 'broken' }],
    ['fit', { behavior: 'defending', hp: 60 }, true],
    ['incapacitated', { behavior: 'incapacitated' }],
    ['surrendered', { behavior: 'surrendered', morale: 'surrendered' }],
    ['killed', { behavior: 'dead' }],
  ];
  const man = (id: number, fate: Fate, walkingWounded = false): ManReport => {
    const kind = { definitionId: 'fr-infantry-1914', group: id, led: id };
    return { ...kind, id, fate, walkingWounded };
  };
  const r = report({
    men: ends.map(([fate, , wounded], i) => man(i + 1, fate, wounded)),
    leaders: ends.map((_, i) => ({ group: i + 1, leader: i + 1 })),
  });
  const frame = lastFrame(ends.map(([, seen], i) => ({ id: i + 1, ...seen })));
  const lost = [1, 3, 5, 6, 7];
  expect(ids(leadersLostInFirst(r))).toEqual(lost);
  const second = leadersLostInSecond(r, frame);
  expect(ids(second.lost)).toEqual(lost);
  expect(second.reportedLost).toEqual([]);
  expect(second.unknown).toEqual([]);
});

test('the man who led a squad into the second battle is the one looked for', () => {
  // The leader of the first squad broke and stayed behind; his deputy took the squad on and fell.
  const r = report({ squads: [tally(1, { leader: 1, fit: 3, broken: 1 }), tally(2)] });
  r.deployment!.units = r.deployment!.units.filter((u) => u.id !== 1);
  const fresh = r.deployment!.units.find((u) => u.group === 3)!;
  r.leaders = [
    { group: 1, leader: 2 },
    { group: 2, leader: 5 },
    { group: 3, leader: fresh.id },
  ];
  const { fought, fresh: joining } = readySquads(r, r.deployment!);
  expect(fought.map((s) => s.leader?.id)).toEqual([2, 5]);
  expect(joining.map((s) => s.leader?.id)).toEqual([fresh.id]);

  const frame = lastFrame([{ id: 2, behavior: 'dead' }, { id: 5 }, { id: fresh.id }]);
  expect(leadersLostInSecond(r, frame).lost).toEqual([{ id: 2, groupId: 1 }]);
  // Nobody of the deployment answers for a squad that came without a leader.
  r.leaders = [];
  expect(readySquads(r, r.deployment!).fought.map((s) => s.leader)).toEqual([null, null]);
});

test('a leader out of sight is not said to have come through', () => {
  const r = report();
  const fresh = r.deployment!.units.find((u) => u.group === 3)!;
  // #5 came in the place of a prisoner and led the second squad; he died out of the commander's sight.
  r.replacements = [5];
  r.leaders = [
    { group: 1, leader: 1 },
    { group: 2, leader: 5 },
    { group: 3, leader: fresh.id },
  ];
  const fog = lastFrame([
    { id: 1, behavior: 'dead', knownTick: 60 },
    { id: 5, behavior: 'defending', knownTick: 40 },
  ]);
  const known = leadersLostInSecond(r, fog);
  expect(known).toEqual({
    lost: [],
    reportedLost: [{ id: 1, groupId: 1 }],
    unknown: [
      { id: 5, groupId: 2 },
      { id: fresh.id, groupId: 3 },
    ],
  });
  expect(secondLeaderWords(setup, known)).toBe(
    '#1 (1re section) when last reported; no word of #5 (2e section), #' + `${fresh.id} (Renfort)`,
  );

  // Every leader seen standing: none lost, and that is known.
  const clear = lastFrame([{ id: 1 }, { id: 5, morale: 'shaken' }, { id: fresh.id }]);
  const none = leadersLostInSecond(r, clear);
  expect(none).toEqual({ lost: [], reportedLost: [], unknown: [] });
  expect(secondLeaderWords(setup, none)).toBe('none');
  expect(lostLeaderWords(setup, [])).toBe('none');
  expect(lostLeaderWords(setup, [{ id: 2, groupId: 1 }])).toBe('#2 (1re section)');
});

test('a man who took a squad over during the second battle is counted too', () => {
  const r = report();
  // #1 fell and #2 took the first squad on, then broke; #3 led it to the end. #6 took the second
  // squad over from #5 and was killed out of the commander's sight; #7 leads it now, unseen.
  const frame = lastFrame(
    [
      { id: 1, behavior: 'dead' },
      { id: 2, behavior: 'routing', morale: 'broken' },
      { id: 3 },
      { id: 5, behavior: 'incapacitated' },
      { id: 6, behavior: 'dead', knownTick: 80 },
      { id: 7, knownTick: 70 },
    ],
    { 1: [1, 2, 3], 2: [5, 6, 7] },
  );
  expect(leadersLostInSecond(r, frame)).toEqual({
    lost: [
      { id: 1, groupId: 1 },
      { id: 2, groupId: 1 },
      { id: 5, groupId: 2 },
    ],
    reportedLost: [{ id: 6, groupId: 2 }],
    unknown: [{ id: 7, groupId: 2 }],
  });
  // A frame without the squads' cues still has the men who led them in.
  expect(ids(leadersLostInSecond(r, lastFrame([{ id: 1, behavior: 'dead' }])).lost)).toEqual([1]);
});
