/**
 * Officer Mode v2 route chains (ADR 0024 §2): dashed lines through a plan's movement steps with
 * a dot per step, a ring on the final stop, and a step-number label ("1", "2" for the main
 * queue; "B1" for Plan B) drawn at constant screen size.
 *
 * Invariant: presentation only. Draws the stops it is given; never reads or changes game state.
 */

import { Container, Graphics, Text } from 'pixi.js';
import type { RouteStop } from '../order-plan';
import type { Point } from '../types';
import type { MapView } from './map-view';

/** Label height on screen in pixels, whatever the zoom. */
const LABEL_SCREEN_PX = 12;
const LABEL_FONT_PX = 16;

export class RouteChainPainter {
  readonly labels = new Container();

  private labelPool: Text[] = [];
  private used = 0;

  constructor(private readonly mapView: MapView) {}

  /** Hides every label; call before drawing a new frame of chains. */
  begin() {
    for (const label of this.labelPool) label.visible = false;
    this.used = 0;
  }

  /** Number of step labels drawn since `begin`. */
  get labelCount(): number {
    return this.used;
  }

  /** Draws one chain through `stops` in `color` onto `g` and labels each stop. */
  draw(g: Graphics, stops: readonly RouteStop[], color: number, alpha: number) {
    if (stops.length === 0) return;
    dashedPolyline(
      g,
      stops.map((s) => s.point),
      color,
      alpha,
    );
    const pxPerMetre = Math.max(1e-6, this.mapView.scene.scale.x);
    stops.forEach((stop, i) => {
      const { x, y } = stop.point;
      g.circle(x, y, 0.28).fill({ color, alpha: 0.9 });
      if (i === stops.length - 1) {
        g.circle(x, y, 0.6).stroke({ color, width: 0.08, alpha: 0.85 });
      }
      const label = this.borrowLabel();
      label.text = stop.label;
      label.style.fill = color;
      label.scale.set(LABEL_SCREEN_PX / LABEL_FONT_PX / pxPerMetre);
      // Sit just above-right of the ring, a few pixels clear at any zoom.
      label.position.set(x + 0.6 + 3 / pxPerMetre, y - 0.6 - 3 / pxPerMetre);
      label.visible = true;
    });
  }

  private borrowLabel(): Text {
    let label = this.labelPool[this.used];
    if (!label) {
      label = new Text({
        text: '',
        resolution: 2,
        style: {
          fontFamily: 'sans-serif',
          fontSize: LABEL_FONT_PX,
          fontWeight: 'bold',
          fill: 0xffffff,
          stroke: { color: 0x262b20, width: 3 },
        },
      });
      label.anchor.set(0, 1);
      this.labels.addChild(label);
      this.labelPool.push(label);
    }
    this.used++;
    return label;
  }
}

/** Dashed polyline through `points` (world metres). */
function dashedPolyline(g: Graphics, points: readonly Point[], color: number, alpha: number) {
  const dash = 0.8;
  const gap = 0.5;
  for (let i = 1; i < points.length; i++) {
    const a = points[i - 1];
    const b = points[i];
    const len = Math.hypot(b.x - a.x, b.y - a.y);
    if (len < 1e-6) continue;
    const ux = (b.x - a.x) / len;
    const uy = (b.y - a.y) / len;
    for (let d = 0; d < len; d += dash + gap) {
      const e = Math.min(len, d + dash);
      g.moveTo(a.x + ux * d, a.y + uy * d).lineTo(a.x + ux * e, a.y + uy * e);
    }
  }
  if (points.length > 1) g.stroke({ color, width: 0.09, alpha });
}
