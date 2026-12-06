/**
 * Map Maker selection editing: hit-testing a map point to the entity under it, dragging the
 * selection, keyboard coordinate moves, and obstacle resizing. Pure functions over a mutable
 * draft `Scenario`; Rust revalidates every layout.
 */
import type { EditorSelection } from './editor';
import type { Point, Scenario } from './types';

export function pickSelection(scenario: Scenario, point: Point): EditorSelection | null {
  const unit = scenario.units.find(
    (u) => Math.hypot(u.position.x - point.x, u.position.y - point.y) < 0.7,
  );
  if (unit) return { kind: 'unit', index: unit.id };
  const mount = (scenario.emplacedWeapons ?? []).find(
    (m) => Math.hypot(m.position.x - point.x, m.position.y - point.y) < 0.8,
  );
  if (mount) return { kind: 'emplaced', index: mount.id };
  const patrol = scenario.map.patrol.findIndex(
    (p) => Math.hypot(p.x - point.x, p.y - point.y) < 0.5,
  );
  if (patrol >= 0) return { kind: 'patrol', index: patrol };
  const obstacle = scenario.map.obstacles.findIndex(
    (o) => point.x >= o.x && point.x < o.x + o.width && point.y >= o.y && point.y < o.y + o.height,
  );
  if (obstacle >= 0) return { kind: 'obstacle', index: obstacle };
  const objective = (scenario.objectiveZones ?? []).find((z) =>
    z.shape.kind === 'circle'
      ? Math.hypot(z.shape.center.x - point.x, z.shape.center.y - point.y) <= z.shape.radius
      : point.x >= z.shape.x &&
        point.x <= z.shape.x + z.shape.width &&
        point.y >= z.shape.y &&
        point.y <= z.shape.y + z.shape.height,
  );
  return objective ? { kind: 'objective', index: objective.id } : null;
}

export function dragSelection(scenario: Scenario, selection: EditorSelection, point: Point): void {
  const snapped = { x: Math.floor(point.x) + 0.5, y: Math.floor(point.y) + 0.5 };
  if (selection.kind === 'unit') {
    const unit = scenario.units.find((u) => u.id === selection.index);
    if (unit) unit.position = snapped;
  } else if (selection.kind === 'emplaced') {
    const mount = (scenario.emplacedWeapons ?? []).find((m) => m.id === selection.index);
    if (mount) mount.position = snapped;
  } else if (selection.kind === 'patrol') {
    scenario.map.patrol[selection.index] = snapped;
  } else if (selection.kind === 'obstacle') {
    const obstacle = scenario.map.obstacles[selection.index];
    if (obstacle) {
      obstacle.x = Math.max(0, Math.min(scenario.map.width - obstacle.width, Math.floor(point.x)));
      obstacle.y = Math.max(
        0,
        Math.min(scenario.map.height - obstacle.height, Math.floor(point.y)),
      );
    }
  } else if (selection.kind === 'objective') {
    const zone = (scenario.objectiveZones ?? []).find((z) => z.id === selection.index);
    if (zone) {
      if (zone.shape.kind === 'circle') {
        zone.shape.center.x = Math.max(
          zone.shape.radius,
          Math.min(scenario.map.width - zone.shape.radius, snapped.x),
        );
        zone.shape.center.y = Math.max(
          zone.shape.radius,
          Math.min(scenario.map.height - zone.shape.radius, snapped.y),
        );
      } else {
        zone.shape.x = Math.max(
          0,
          Math.min(
            scenario.map.width - zone.shape.width,
            Math.floor(point.x - zone.shape.width / 2),
          ),
        );
        zone.shape.y = Math.max(
          0,
          Math.min(
            scenario.map.height - zone.shape.height,
            Math.floor(point.y - zone.shape.height / 2),
          ),
        );
      }
    }
  }
}

export function moveSelectedAxis(
  scenario: Scenario,
  selection: EditorSelection,
  axis: 'x' | 'y',
  value: number,
): boolean {
  if (!Number.isFinite(value)) return false;
  const limit = axis === 'x' ? scenario.map.width : scenario.map.height;
  if (value < 0 || value >= limit) return false;
  if (selection.kind === 'unit') {
    const unit = scenario.units.find((u) => u.id === selection.index);
    if (!unit) return false;
    unit.position[axis] = value;
    return true;
  }
  if (selection.kind === 'emplaced') {
    const mount = (scenario.emplacedWeapons ?? []).find((m) => m.id === selection.index);
    if (!mount) return false;
    mount.position = { ...mount.position, [axis]: value };
    return true;
  }
  if (selection.kind === 'patrol') {
    const point = scenario.map.patrol[selection.index];
    if (!point) return false;
    point[axis] = value;
    return true;
  }
  if (selection.kind === 'objective') {
    const zone = (scenario.objectiveZones ?? []).find((z) => z.id === selection.index);
    if (!zone) return false;
    if (zone.shape.kind === 'circle') {
      zone.shape.center[axis] = value;
    } else {
      const size = axis === 'x' ? zone.shape.width : zone.shape.height;
      if (value + size > limit) return false;
      zone.shape[axis] = value;
    }
    return true;
  }
  if (selection.kind !== 'obstacle') return false;
  const obstacle = scenario.map.obstacles[selection.index];
  if (!obstacle) return false;
  const size = axis === 'x' ? obstacle.width : obstacle.height;
  if (!Number.isInteger(value) || value + size > limit) return false;
  obstacle[axis] = value;
  return true;
}

export function resizeObstacleAxis(
  scenario: Scenario,
  index: number,
  axis: 'width' | 'height',
  value: number,
): boolean {
  const obstacle = scenario.map.obstacles[index];
  if (!obstacle || !Number.isInteger(value) || value < 1) return false;
  const limit =
    axis === 'width' ? scenario.map.width - obstacle.x : scenario.map.height - obstacle.y;
  if (value > limit) return false;
  obstacle[axis] = value;
  return true;
}
