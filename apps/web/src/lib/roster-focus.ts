/**
 * Roster presentation helpers: when a faction's squads start collapsed, and the map point a
 * roster row stands for when the player double-clicks it to centre the camera.
 *
 * Invariant: during a battle the point comes from the live frame only, so a soldier or gun the
 * viewer has not spotted (absent from the fog-filtered frame) gives no point and the camera
 * never reveals where it is. In setup, the scenario's placements are used.
 */
import type { CompactSnapshotView } from './compact-snapshot';
import { gunsOf } from './guns';
import type { Point, Scenario } from './types';

/** A faction with more soldiers than this starts a live battle with its squads collapsed. */
export const AUTO_COLLAPSE_UNIT_THRESHOLD = 12;

/** What a roster row stands for. */
export type RosterTarget =
  { kind: 'unit'; id: number } | { kind: 'squad'; groupId: number } | { kind: 'gun'; id: number };

function unitPoint(
  scenario: Scenario,
  frame: CompactSnapshotView | null,
  id: number,
): Point | null {
  if (frame) {
    const index = frame.indexOf(id);
    return index === undefined ? null : { x: frame.x(index), y: frame.y(index) };
  }
  return scenario.units.find((u) => u.id === id)?.position ?? null;
}

/** The point to centre on for `target`: a squad's is the centre of its members in view. */
export function rosterPoint(
  target: RosterTarget,
  scenario: Scenario,
  frame: CompactSnapshotView | null,
): Point | null {
  switch (target.kind) {
    case 'unit':
      return unitPoint(scenario, frame, target.id);
    case 'squad': {
      const points = scenario.units
        .filter((u) => u.group === target.groupId)
        .map((u) => unitPoint(scenario, frame, u.id))
        .filter((p): p is Point => p !== null);
      if (points.length === 0) return null;
      const sum = points.reduce((a, p) => ({ x: a.x + p.x, y: a.y + p.y }), { x: 0, y: 0 });
      return { x: sum.x / points.length, y: sum.y / points.length };
    }
    case 'gun': {
      const guns = frame ? frame.emplacedWeapons : gunsOf(scenario);
      return guns.find((g) => g.id === target.id)?.position ?? null;
    }
  }
}
