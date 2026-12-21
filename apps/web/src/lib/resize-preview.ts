/**
 * What a map resize would remove or clip, for Map Maker's preview. Counts by running the real
 * `resizeScenario`, so the preview cannot disagree with the resize.
 */
import { resizeScenario } from './editor';
import type { Scenario } from './types';

/** What the resize takes away, as "3 soldiers", in the order shown; kinds it leaves alone are absent. */
export interface ResizeLosses {
  removed: string[];
  /** Obstacles that stay but lose part of their width or depth. */
  clipped: number;
}

const count = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

export function resizeLosses(scenario: Scenario, width: number, height: number): ResizeLosses {
  const after = resizeScenario(scenario, width, height);
  const lost = (of: (s: Scenario) => readonly unknown[] | undefined) =>
    (of(scenario)?.length ?? 0) - (of(after)?.length ?? 0);
  const removed: [number, string, string?][] = [
    [lost((s) => s.units), 'soldier'],
    [lost((s) => s.emplacedWeapons), 'crewed gun'],
    [lost((s) => s.objectiveZones), 'objective'],
    [lost((s) => s.map.patrol), 'patrol point'],
    [lost((s) => s.map.obstacles), 'obstacle'],
    [lost((s) => s.map.battlefield?.rooms), 'room'],
    [lost((s) => s.map.battlefield?.batteries), 'battery', 'batteries'],
  ];
  const kept = scenario.map.obstacles.filter((o) => o.x < width && o.y < height);
  return {
    removed: removed.filter(([n]) => n > 0).map(([n, one, many]) => count(n, one, many)),
    clipped: kept.filter((o, i) => {
      const now = after.map.obstacles[i];
      return now.width < o.width || now.height < o.height;
    }).length,
  };
}

/** The preview sentence: "Removes 1 soldier and 2 objectives. Clips 1 obstacle." */
export function describeResize({ removed, clipped }: ResizeLosses): string {
  const list = [removed.slice(0, -1).join(', '), ...removed.slice(-1)].filter(Boolean);
  return [
    removed.length > 0 ? `Removes ${list.join(' and ')}.` : 'Nothing is removed.',
    ...(clipped > 0 ? [`Clips ${count(clipped, 'obstacle')}.`] : []),
  ].join(' ');
}
