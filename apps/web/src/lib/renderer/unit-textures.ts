/**
 * Procedural unit role texture cache (Sprint E Phase 25):
 * bakes distinct silhouettes for riflemen, squad leaders (NCO chevron), and physical
 * commanders/officers (double gold command rim + 4-point command star) without art assets.
 *
 * Invariant: pure PixiJS texture synthesis; never mutates simulation state.
 */

import { Graphics, Rectangle, Texture } from 'pixi.js';
import type { MapView } from './map-view';

export type UnitRole = 'rifleman' | 'leader' | 'commander';

export class UnitTextureCache {
  private readonly cache = new Map<string, Texture>();

  constructor(private readonly mapView: MapView) {}

  get size(): number {
    return this.cache.size;
  }

  get(color: number, role: UnitRole): Texture {
    const key = `${color}:${role}`;
    const cached = this.cache.get(key);
    if (cached) return cached;

    const g = new Graphics();
    // Bake in a 100x100 px template centered at (50, 50); sprites scale by 0.01 into world units.
    if (role === 'commander') {
      g.circle(50, 50, 44).fill({ color: 0x20271f, alpha: 0.34 });
      g.circle(50, 46, 36).fill(color).stroke({ color: 0xf6df9b, width: 7 });
      g.circle(50, 46, 28).stroke({ color: 0x262b20, width: 3, alpha: 0.65 });
      // Crisp 4-point command star emblem.
      g.poly([50, 26, 55, 41, 70, 46, 55, 51, 50, 66, 45, 51, 30, 46, 45, 41]).fill(0xf6e6b8);
    } else if (role === 'leader') {
      g.circle(50, 50, 40).fill({ color: 0x20271f, alpha: 0.32 });
      g.circle(50, 46, 32).fill(color).stroke({ color: 0xf2d16b, width: 7 });
      g.circle(50, 48, 9).fill(0xe5d6b1);
      // Brass NCO rank chevron across the upper half.
      g.moveTo(32, 41).lineTo(50, 27).lineTo(68, 41).stroke({ color: 0xf6e3ad, width: 6 });
    } else {
      g.circle(50, 50, 38).fill({ color: 0x20271f, alpha: 0.3 });
      g.circle(50, 45, 30).fill(color).stroke({ color: 0xf4ead0, width: 7 });
      g.circle(50, 42, 10).fill(0xe5d6b1);
    }

    const texture = this.mapView.app.renderer.generateTexture({
      target: g,
      frame: new Rectangle(0, 0, 100, 100),
      resolution: 2,
      antialias: true,
    });
    g.destroy();
    this.cache.set(key, texture);
    return texture;
  }

  destroy() {
    for (const texture of this.cache.values()) texture.destroy(true);
    this.cache.clear();
  }
}
