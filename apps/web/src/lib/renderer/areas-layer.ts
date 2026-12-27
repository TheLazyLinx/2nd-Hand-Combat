/**
 * The ground a side may post its squads on between two linked battles: each area outlined with its
 * name, and the finished rifle pits there. Exposes `data-posting-areas` for tests.
 *
 * Invariant: presentation only. Rust decides who may stand where.
 */
import { Container, Graphics, Text } from 'pixi.js';
import type { DeploymentArea, Point } from '../types';
import { drawZone } from './interaction-overlay';
import type { MapView } from './map-view';

export interface PostingGround {
  areas: readonly DeploymentArea[];
  pits: readonly Point[];
}

const NAME_COLOR = 0xf4efdf;
const NAME_OUTLINE = 0x262b20;
const PIT = 0xb8e0a0;

export class AreasLayer {
  private readonly graphics = new Graphics();
  private readonly labels = new Container();
  private ground: PostingGround | null = null;

  constructor(private readonly mapView: MapView) {}

  get layers(): Container[] {
    return [this.graphics, this.labels];
  }

  set(ground: PostingGround | null): boolean {
    if (ground === this.ground) return false;
    this.ground = ground;
    for (const label of this.labels.removeChildren()) label.destroy();
    for (const area of ground?.areas ?? []) {
      const label = new Text({
        text: area.name,
        style: {
          fontFamily: 'sans-serif',
          fontSize: 12,
          fontWeight: '700',
          fill: NAME_COLOR,
          stroke: { color: NAME_OUTLINE, width: 3 },
        },
      });
      const { shape } = area;
      const [x, y] =
        shape.kind === 'circle'
          ? [shape.center.x, shape.center.y - shape.radius]
          : [shape.x + shape.width / 2, shape.y];
      label.anchor.set(0.5, 0);
      label.position.set(x, y);
      this.labels.addChild(label);
    }
    this.mapView.host.dataset.postingAreas = (ground?.areas ?? []).map((a) => a.name).join(';');
    this.redraw();
    return true;
  }

  redraw() {
    const g = this.graphics;
    g.clear();
    const px = 1 / Math.max(1e-6, this.mapView.scene.scale.x);
    for (const label of this.labels.children) label.scale.set(px);
    if (!this.ground) return;
    for (const { shape } of this.ground.areas) drawZone(g, shape, px);
    for (const p of this.ground.pits)
      g.rect(p.x - 0.5, p.y - 0.5, 1, 1).stroke({ color: PIT, width: 1.5 * px, alpha: 0.9 });
  }
}
