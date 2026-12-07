/**
 * Static terrain painting for `MapView` (split out in review ARCH-1): surface colours and
 * texture marks, elevation shading and contour lines (with the cell grid) when the terrain
 * overlay is on, and obstacles. The result is cached as one texture until the map changes.
 *
 * Invariant: presentation only. Shading samples the same NW-SE triangles as the simulation's
 * ground height, so what the player sees matches the ground the soldiers stand on.
 */

import type { Graphics } from 'pixi.js';
import type { Catalog, Point, Scenario } from '../types';

/** Repaints `g` with the scenario's static terrain and caches it as a texture. */
export function paintTerrain(g: Graphics, scenario: Scenario, catalog: Catalog, overlay: boolean) {
  const { map } = scenario;
  g.clear();
  const colors = new Map(catalog.surfaces.map((surface) => [surface.id, surface.color]));
  let min = Infinity;
  let max = -Infinity;
  for (let i = 0; i < map.elevations.length; i++) {
    const e = map.elevations[i];
    if (e < min) min = e;
    if (e > max) max = e;
  }
  if (!Number.isFinite(min)) {
    min = 0;
    max = 0;
  }
  for (let y = 0; y < map.height; y++) {
    for (let x = 0; x < map.width; x++) {
      const surface = map.surfaces[y * map.width + x];
      g.rect(x, y, 1, 1).fill(colors.get(surface) ?? 0xaaa27f);
      if (overlay && max > min) {
        const a = map.elevations[y * (map.width + 1) + x];
        const b = map.elevations[y * (map.width + 1) + x + 1];
        const c = map.elevations[(y + 1) * (map.width + 1) + x];
        const d = map.elevations[(y + 1) * (map.width + 1) + x + 1];
        // Sample the same two linear triangles as the simulation for smooth visual shading.
        const subdivisions = map.width * map.height > 4096 ? 1 : 4;
        for (let sy = 0; sy < subdivisions; sy++) {
          for (let sx = 0; sx < subdivisions; sx++) {
            const u = (sx + 0.5) / subdivisions;
            const v = (sy + 0.5) / subdivisions;
            const elevation =
              u >= v ? a + (b - a) * u + (d - b) * v : a + (d - c) * u + (c - a) * v;
            g.rect(
              x + sx / subdivisions,
              y + sy / subdivisions,
              1 / subdivisions,
              1 / subdivisions,
            ).fill({ color: 0xffffff, alpha: (0.22 * (elevation - min)) / (max - min) });
          }
        }
      }
      if (surface === 'brush' || surface === 'woodland') {
        g.circle(x + 0.3, y + 0.3, 0.06)
          .circle(x + 0.7, y + 0.65, 0.08)
          .fill({ color: 0x263b27, alpha: 0.45 });
      } else if (surface === 'mud') {
        g.moveTo(x + 0.2, y + 0.7)
          .lineTo(x + 0.5, y + 0.4)
          .stroke({ color: 0x463c30, alpha: 0.35, width: 0.05 });
      }
    }
  }
  if (overlay) {
    // Intersect each constant-height plane with the map's NW-SE triangles.
    type Vertex = { x: number; y: number; z: number };
    const contour = (vertices: Vertex[], level: number) => {
      const points: Point[] = [];
      for (let i = 0; i < 3; i++) {
        const a = vertices[i];
        const b = vertices[(i + 1) % 3];
        if ((a.z < level && b.z >= level) || (b.z < level && a.z >= level)) {
          const t = (level - a.z) / (b.z - a.z);
          points.push({ x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t });
        }
      }
      if (points.length === 2) g.moveTo(points[0].x, points[0].y).lineTo(points[1].x, points[1].y);
    };
    // Keep contour work bounded for steep, large authored maps.
    const interval = Math.max(1, Math.ceil(((max - min) * map.width * map.height) / 100000));
    for (let y = 0; y < map.height; y++) {
      for (let x = 0; x < map.width; x++) {
        const at = (vx: number, vy: number): Vertex => ({
          x: vx,
          y: vy,
          z: map.elevations[vy * (map.width + 1) + vx],
        });
        const a = at(x, y);
        const b = at(x + 1, y);
        const c = at(x, y + 1);
        const d = at(x + 1, y + 1);
        const lo = Math.ceil(Math.min(a.z, b.z, c.z, d.z));
        const hi = Math.floor(Math.max(a.z, b.z, c.z, d.z));
        for (let level = Math.ceil(lo / interval) * interval; level <= hi; level += interval) {
          contour([a, b, d], level);
          contour([a, d, c], level);
        }
      }
    }
    g.stroke({ color: 0x343e30, alpha: 0.45, width: 0.05 });
    for (let x = 0; x <= map.width; x++) g.moveTo(x, 0).lineTo(x, map.height);
    for (let y = 0; y <= map.height; y++) g.moveTo(0, y).lineTo(map.width, y);
    g.stroke({ color: 0x404a38, alpha: 0.22, width: 0.025 });
  }
  for (const obstacle of map.obstacles) {
    const full = obstacle.heightMetres >= catalog.fullObstacleHeight;
    g.rect(obstacle.x + 0.04, obstacle.y + 0.04, obstacle.width - 0.08, obstacle.height - 0.08)
      .fill(full ? 0x555b4b : 0x91815f)
      .stroke({ color: 0x373e34, width: 0.07 });
    if (!full) {
      g.moveTo(obstacle.x + 0.1, obstacle.y + 0.5)
        .lineTo(obstacle.x + obstacle.width - 0.1, obstacle.y + 0.5)
        .stroke({ color: 0xe5d6b1, width: 0.08 });
    }
  }
  g.updateCacheTexture();
}
