/** Separate overlay so the cached terrain texture survives each shell. */
import type { Graphics } from 'pixi.js';
import type { ArenaMap, TerrainDelta } from '../types';

const materials = { stone: 0x606465, brick: 0x954d36, timber: 0x85603d, earth: 0x746044 };

export function paintChanges(g: Graphics, map: ArenaMap, delta?: TerrainDelta) {
  g.clear();
  if (!map.battlefield && !delta) return;
  const walls = new Map(delta?.walls);
  for (const id of delta?.cleared ?? []) {
    g.rect(id % map.width, Math.floor(id / map.width), 1, 1).fill(0xaba574);
  }
  for (const r of map.battlefield?.rooms ?? []) {
    const roof = !delta?.roofs.includes(r.y * map.width + r.x);
    g.rect(r.x, r.y, 7, 7).fill({ color: roof ? 0xd4b68c : 0x63554a, alpha: 0.72 });
    if (roof) {
      for (let j = 1; j <= 5; j++)
        g.moveTo(r.x + j, r.y + 1)
          .lineTo(r.x + j, r.y + 6)
          .stroke({ color: 0x604e3f, width: 0.05, alpha: 0.45 });
    }
    for (let i = 0; i < 49; i++) {
      const dx = i % 7,
        dy = Math.floor(i / 7);
      if ((dx !== 0 && dx !== 6 && dy !== 0 && dy !== 6) || (dx === 3 && (dy === 0 || dy === 6)))
        continue;
      const x = r.x + dx,
        y = r.y + dy;
      const h = walls.get(y * map.width + x) ?? (dy === 3 || dx === 1 || dx === 5 ? 85 : 300);
      if (!h) {
        g.circle(x + 0.27, y + 0.28, 0.23)
          .circle(x + 0.68, y + 0.7, 0.25)
          .fill(0x6a6153);
        continue;
      }
      g.rect(x, y, 1, 1)
        .fill(h === 300 ? materials[r.material] : 0xae9174)
        .stroke({ color: 0x312c29, width: 0.07 });
      if (h <= 85) g.rect(x + 0.2, y + 0.2, 0.6, 0.6).fill(h === 85 ? 0xbddadd : 0x584e42);
    }
  }
  for (const id of delta?.craters ?? []) {
    g.circle((id % map.width) + 0.5, Math.floor(id / map.width) + 0.5, 0.57)
      .fill(0x534638)
      .stroke({ color: 0x95764a, width: 0.13 });
  }
}
