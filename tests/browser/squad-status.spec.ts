// A squad's strength and state in the roster, the Officer Mode strip and on its map plate (#309):
// the men on the field, those of them able to fight, and how they hold up, kept apart. A broken man
// is not counted as able to fight, but the squad still shows that he broke. Pure: no page.
import { expect, test } from '@playwright/test';
import { COMPACT_LAYOUT } from '../../apps/web/src/generated/sim-types';
import { CompactSnapshotView } from '../../apps/web/src/lib/compact-snapshot';
import { squadMarker } from '../../apps/web/src/lib/renderer/squad-markers-layer';
import { squadStatus } from '../../apps/web/src/lib/squad-status';
import type { Behavior, MoraleStateKind } from '../../apps/web/src/lib/types';

interface Man {
  id: number;
  behavior?: Behavior;
  /** `null`: the viewer is not told it. */
  morale?: MoraleStateKind | null;
  hp?: number;
  /** When he was last seen or reported; now (tick 100) unless given. */
  knownTick?: number;
  /** An enemy whose supply and state fog of war withholds. */
  enemy?: boolean;
}

function frame(men: Man[]): CompactSnapshotView {
  const { unitBytes, offset: O, flag } = COMPACT_LAYOUT;
  const buffer = new ArrayBuffer(unitBytes * men.length);
  const view = new DataView(buffer);
  men.forEach((man, i) => {
    const base = i * unitBytes;
    view.setUint32(base + O.id, man.id, true);
    view.setFloat64(base + O.hp, man.hp ?? 100, true);
    view.setUint8(base + O.behavior, COMPACT_LAYOUT.behaviors.indexOf(man.behavior ?? 'defending'));
    const morale = man.morale === undefined ? 'steady' : man.morale;
    view.setUint8(base + O.morale, COMPACT_LAYOUT.moraleStates.indexOf(morale));
    const hidden = man.morale === null || man.enemy ? flag.stateWithheld : 0;
    view.setUint8(base + O.flags, hidden | (man.enemy ? flag.supplyWithheld : 0));
    view.setUint32(base + O.knownTick, man.knownTick ?? 100, true);
  });
  return new CompactSnapshotView(100, 10, men.length, buffer, null);
}

const routing = { behavior: 'routing', morale: 'broken' } as const;
const status = (men: Man[]) => squadStatus(frame(men), [1, 2, 3]);

test('a router is on the field but not counted able to fight', () => {
  expect(status([{ id: 1 }, { id: 2 }, { id: 3, ...routing }])).toMatchObject({
    fit: 2,
    broken: 1,
    total: 3,
    tone: 'steady',
    label: 'Steady, 1 broken',
  });
  expect(status([1, 2, 3].map((id) => ({ id, ...routing })))).toMatchObject({
    fit: 0,
    broken: 3,
    tone: 'broken',
    label: 'Broken',
  });
  // A broken man waiting beside his leader instead of running is broken all the same.
  const waiting = { behavior: 'defending', morale: 'broken' } as const;
  expect(status([{ id: 1 }, { id: 2, ...waiting }, { id: 3, ...waiting }])).toMatchObject({
    fit: 1,
    broken: 2,
    tone: 'broken',
  });
  // He rallies: shaken, and able to fight again.
  expect(status([{ id: 1 }, { id: 2, morale: 'shaken' }, { id: 3 }])).toMatchObject({
    fit: 3,
    broken: 0,
    label: 'Shaken',
  });
  // The dead are not on the field: two dead and a router is no squad left to fight.
  const dead = { behavior: 'dead' } as const;
  expect(
    status([
      { id: 1, ...dead },
      { id: 2, ...dead },
      { id: 3, ...routing },
    ]),
  ).toMatchObject({
    fit: 0,
    broken: 1,
    tone: 'broken',
  });
});

test('pinned and lightly wounded men still count while they can fight', () => {
  const pinned = { behavior: 'pinned', morale: 'pinned' } as const;
  expect(
    status([
      { id: 1, ...pinned },
      { id: 2, ...pinned },
      { id: 3, hp: 40 },
    ]),
  ).toMatchObject({
    fit: 3,
    broken: 0,
    tone: 'pinned',
  });
});

test('what the viewer is not told stays unknown, and an old report keeps its date', () => {
  // His morale withheld and his behaviour plain: not broken, and not steady either.
  expect(status([{ id: 1, morale: null }, { id: 2 }, { id: 3 }])).toMatchObject({
    fit: 3,
    tone: 'untold',
  });
  // A router as last reported counts as he was then, with the report's age.
  const old = status([{ id: 1 }, { id: 2 }, { id: 3, ...routing, knownTick: 40 }]);
  expect(old).toMatchObject({ fit: 2, broken: 1 });
  expect(old.reportAge).toBeCloseTo(3);
  // Out of the viewer's frame altogether: neither fit nor broken nor lost.
  expect(squadStatus(frame([{ id: 1 }]), [1, 2, 3])).toMatchObject({ fit: 1, broken: 0 });
});

test('a squad plate counts the men able to fight and stays over them', () => {
  const squad = { id: 7, faction: 0 };
  const plate = (men: Man[]) => squadMarker(squad, [1, 2, 3], frame(men));
  expect(plate([{ id: 1 }, { id: 2 }, { id: 3, ...routing }])).toMatchObject({
    text: '2/3',
    at: [1, 2],
  });
  // All three running: the plate goes with them, and says so.
  expect(plate([1, 2, 3].map((id) => ({ id, ...routing })))).toMatchObject({
    text: '0/3 !',
    tone: 'broken',
    at: [1, 2, 3],
  });
  // An enemy is seen running: no morale of his is read, but his running shows.
  const enemy = (men: Man[]) => plate(men.map((m) => ({ ...m, enemy: true, morale: null })));
  // Half of those in sight running: the squad reads as broken.
  expect(enemy([{ id: 1 }, { id: 2, behavior: 'routing' }])).toMatchObject({
    text: '1 !',
    tone: 'broken',
    at: [1],
  });
  expect(enemy([{ id: 1 }, { id: 2 }])).toMatchObject({ text: '2', tone: 'untold' });
});
