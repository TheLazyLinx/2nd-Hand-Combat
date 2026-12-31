// Squad plates on a zoomed-out map (#140): one per squad the viewer knows of, gone once the map is
// zoomed in on the soldiers, and under fog of war never more than the viewer has in sight.
import { expect, test } from '@playwright/test';
import type { CompactSnapshotView } from '../../apps/web/src/lib/compact-snapshot';
import {
  clearOf,
  MARKER_MAX_SCALE,
  squadMarker,
} from '../../apps/web/src/lib/renderer/squad-markers-layer';
import type { Behavior, MoraleStateKind } from '../../apps/web/src/lib/types';

interface Soldier {
  id: number;
  behavior?: Behavior;
  morale?: MoraleStateKind;
  withheld?: boolean;
  reportAge?: number;
}

/** A frame holding only `soldiers`; anyone else is hidden by fog of war. */
function frame(soldiers: Soldier[]): CompactSnapshotView {
  const find = (id: number) => soldiers.find((s) => s.id === id);
  const out: Behavior[] = ['dead', 'incapacitated', 'surrendered', 'fled'];
  return {
    has: (id: number) => !!find(id),
    isFit: (id: number) => !!find(id) && !out.includes(find(id)!.behavior ?? 'holding'),
    isWithheld: (id: number) => !!find(id)?.withheld,
    unitSummary: (id: number) => {
      const s = find(id);
      return s
        ? {
            hp: 100,
            behavior: s.behavior ?? 'holding',
            morale: s.morale ?? 'steady',
            reportAge: s.reportAge ?? null,
          }
        : null;
    },
  } as unknown as CompactSnapshotView;
}

const squad = { id: 7, faction: 0 };

test('a plate gives the strength and state of a squad the viewer knows in full', () => {
  expect(squadMarker(squad, [1, 2, 3], null)).toMatchObject({ text: '3', tone: 'steady' });
  const text = (soldiers: Soldier[]) => squadMarker(squad, [1, 2, 3], frame(soldiers))?.text;
  expect(text([{ id: 1 }, { id: 2 }, { id: 3, behavior: 'dead' }])).toBe('2/3');
  expect(text([{ id: 1, morale: 'shaken' }, { id: 2 }, { id: 3 }])).toBe('3/3 ~');
  expect(text([{ id: 1, morale: 'wary' }, { id: 2 }, { id: 3 }])).toBe('3/3 ·');
  expect(text([{ id: 1, morale: 'wary' }, { id: 2, morale: 'shaken' }, { id: 3 }])).toBe('3/3 ~');
  expect(text([1, 2, 3].map((id) => ({ id, behavior: 'pinned' as const })))).toBe('3/3 ▾');
  // Broken men are on the field but cannot fight (#309).
  expect(text([1, 2, 3].map((id) => ({ id, morale: 'broken' as const })))).toBe('0/3 !');
  expect(text([1, 2, 3].map((id) => ({ id, behavior: 'dead' as const })))).toBe('0/3 ×');
  const reported = squadMarker(squad, [1, 2], frame([{ id: 1 }, { id: 2, reportAge: 30 }]));
  expect(reported?.reported).toBe(true);
});

test('an enemy squad under fog shows the men in sight, never its full strength', () => {
  const marker = (soldiers: Soldier[]) =>
    squadMarker(squad, [1, 2, 3], frame(soldiers.map((s) => ({ ...s, withheld: true }))));
  expect(marker([])).toBeNull();
  expect(marker([{ id: 1 }])).toMatchObject({ text: '1', at: [1] });
  // Every man in sight: still no "3/3", which would say that there are no more of them.
  expect(marker([{ id: 1 }, { id: 2 }, { id: 3 }])?.text).toBe('3');
  // A body in sight does not say what became of the rest.
  expect(marker([{ id: 1, behavior: 'dead' }])).toBeNull();
});

test('plates that would cover one another are set apart', () => {
  const box = { x: 0, y: 0, width: 40, height: 16 };
  const first = clearOf(box, []);
  const second = clearOf(box, [first]);
  const third = clearOf(box, [first, second]);
  expect(first).toEqual(box);
  expect(second.y).toBeGreaterThanOrEqual(first.y + 16);
  expect(third.y).toBeGreaterThanOrEqual(second.y + 16);
  expect(clearOf({ ...box, x: 60 }, [first])).toEqual({ ...box, x: 60 });
});

test('the hamlet opens with a plate per known squad, and zooming in brings back the soldiers', async ({
  page,
}) => {
  await page.goto('/');
  await page.getByTestId('open-officer-mode').click();
  await page.getByTestId('officer-scenario-select').selectOption('scenario:hamlet-1914');
  await page.getByTestId('start-battle').click();
  await expect(page.getByTestId('officer-battle-status')).toHaveText('RUNNING');
  await page.getByTestId('pause-battle').click();
  const field = page.getByTestId('battlefield');
  // The player's own squads at full strength.
  await expect(field).toHaveAttribute('data-squad-markers', /=15\/15.*=15\/15.*=15\/15.*=15\/15/);

  const zoomIn = page.getByRole('button', { name: 'Zoom in' });
  for (let i = 0; i < 8; i++) await zoomIn.click();
  expect(1.25 ** 8 * 2).toBeGreaterThan(MARKER_MAX_SCALE);
  await expect(field).toHaveAttribute('data-squad-markers', '');
  await page.getByRole('button', { name: 'Fit map' }).click();
  await expect(field).toHaveAttribute('data-squad-markers', /=15\/15/);

  await page.getByTestId('layers-button').click();
  await page.getByTestId('layer-squad-cues').uncheck();
  await expect(field).toHaveAttribute('data-squad-markers', '');
});
