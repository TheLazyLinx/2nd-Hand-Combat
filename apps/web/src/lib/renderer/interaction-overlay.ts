/**
 * Deployment interaction overlay: the ghost of a soldier, squad, heavy MG or objective zone about
 * to be placed (or of a selection being dragged), with its facing arrow and gun wedge; the box-selection
 * rectangle; and the crew focus of a gun being placed or selected: its crew radius and a line to
 * the squad that will crew it; and the selected squad's doctrine rings (engage and charge).
 * Line widths are divided by the camera scale so they stay crisp at any zoom.
 *
 * Invariant: presentation only. It draws what the screen hands it and never decides whether a
 * placement is valid; Rust validates the scenario when the screen applies it.
 */

import { Graphics } from 'pixi.js';
import type { DoctrineMarks } from '../doctrine-marks';
import type { ObjectiveZoneShape, Point } from '../types';
import type { MapView } from './map-view';

/** Soldiers (and optionally a gun) shown where they would stand. */
export interface PlacementGhost {
  color: number;
  soldiers: readonly Point[];
  gun: { position: Point; facingRad: number } | null;
  /** Facing arrow from the squad's centre, when the placement has a facing. */
  facingRad: number | null;
  /** For a lone gun: who would crew it. */
  focus?: GunFocus | null;
  /** For an objective zone: its outline. */
  zone?: ObjectiveZoneShape | null;
}

/** A gun's crew reach: the radius its squad crews it from, and that squad's nearest soldier. */
export interface GunFocus {
  position: Point;
  radius: number;
  /** The crew squad's soldier nearest the gun; `null` when it has no squad. */
  crew: Point | null;
}

export interface SelectionBox {
  a: Point;
  b: Point;
}

const GHOST_ALPHA = 0.55;
const BOX_COLOR = 0xf6e3ad;
const CREW_COLOR = 0xb8e0a0;

export class InteractionOverlay {
  readonly layer = new Graphics();
  private ghost: PlacementGhost | null = null;
  private box: SelectionBox | null = null;
  private focus: GunFocus | null = null;
  private doctrine: DoctrineMarks | null = null;

  constructor(private readonly mapView: MapView) {}

  setGhost(ghost: PlacementGhost | null): boolean {
    if (ghost === this.ghost) return false;
    this.ghost = ghost;
    this.redraw();
    return true;
  }

  setBox(box: SelectionBox | null): boolean {
    if (box === this.box) return false;
    this.box = box;
    this.redraw();
    return true;
  }

  /** The selected squad's doctrine rings, or `null`. */
  setDoctrine(marks: DoctrineMarks | null): boolean {
    if (marks === this.doctrine) return false;
    this.doctrine = marks;
    this.redraw();
    return true;
  }

  /** The selected gun's crew focus (drawn with a selection ring), or `null`. */
  setFocus(focus: GunFocus | null): boolean {
    if (focus === this.focus) return false;
    this.focus = focus;
    this.redraw();
    return true;
  }

  redraw() {
    const g = this.layer;
    g.clear();
    const px = 1 / Math.max(1e-6, this.mapView.scene.scale.x);
    if (this.doctrine) this.drawDoctrine(g, this.doctrine, px);
    if (this.focus) {
      this.drawFocus(g, this.focus, px);
      g.circle(this.focus.position.x, this.focus.position.y, 0.8).stroke({
        color: BOX_COLOR,
        width: 2 * px,
        alpha: 0.95,
      });
    }
    if (this.ghost) this.drawGhost(g, this.ghost, px);
    if (this.box) {
      const { a, b } = this.box;
      const x = Math.min(a.x, b.x);
      const y = Math.min(a.y, b.y);
      g.rect(x, y, Math.abs(a.x - b.x), Math.abs(a.y - b.y))
        .fill({ color: BOX_COLOR, alpha: 0.08 })
        .stroke({ color: BOX_COLOR, width: 1.5 * px, alpha: 0.9 });
    }
  }

  private drawDoctrine(g: Graphics, marks: DoctrineMarks, px: number) {
    const { centre: c, color } = marks;
    g.circle(c.x, c.y, marks.engage)
      .fill({ color, alpha: 0.04 })
      .stroke({ color, width: 2 * px, alpha: 0.7 });
    if (marks.charge <= 0) return;
    // Dashed: about 24 dashes round the ring, whatever its size.
    const dashes = 24;
    for (let k = 0; k < dashes; k++) {
      const a0 = (k / dashes) * Math.PI * 2;
      const a1 = a0 + (Math.PI / dashes) * 1.2;
      g.moveTo(c.x + Math.cos(a0) * marks.charge, c.y + Math.sin(a0) * marks.charge).arc(
        c.x,
        c.y,
        marks.charge,
        a0,
        a1,
      );
    }
    g.stroke({ color: 0xe0a060, width: 2 * px, alpha: 0.85 });
  }

  private drawFocus(g: Graphics, focus: GunFocus, px: number) {
    const { position: p, radius, crew } = focus;
    g.circle(p.x, p.y, radius)
      .fill({ color: CREW_COLOR, alpha: 0.05 })
      .stroke({ color: CREW_COLOR, width: 1 * px, alpha: 0.6 });
    if (crew) {
      g.moveTo(p.x, p.y)
        .lineTo(crew.x, crew.y)
        .stroke({ color: CREW_COLOR, width: 1.5 * px, alpha: 0.9 });
      g.circle(crew.x, crew.y, 0.5).stroke({ color: CREW_COLOR, width: 1.5 * px, alpha: 0.9 });
    }
  }

  private drawGhost(g: Graphics, ghost: PlacementGhost, px: number) {
    if (ghost.focus) this.drawFocus(g, ghost.focus, px);
    if (ghost.zone) drawZone(g, ghost.zone, px);
    for (const p of ghost.soldiers) {
      g.circle(p.x, p.y, 0.32)
        .fill({ color: ghost.color, alpha: GHOST_ALPHA })
        .stroke({ color: 0xffffff, width: 1.2 * px, alpha: 0.8 });
    }
    if (ghost.gun) {
      const { position: p, facingRad } = ghost.gun;
      const reach = 3;
      const half = Math.PI / 6;
      g.moveTo(p.x, p.y)
        .lineTo(p.x + Math.cos(facingRad - half) * reach, p.y + Math.sin(facingRad - half) * reach)
        .lineTo(p.x + Math.cos(facingRad + half) * reach, p.y + Math.sin(facingRad + half) * reach)
        .closePath()
        .fill({ color: ghost.color, alpha: 0.18 });
      g.rect(p.x - 0.3, p.y - 0.3, 0.6, 0.6).fill({ color: 0x2b2b22, alpha: 0.8 });
    }
    if (ghost.facingRad !== null && ghost.soldiers.length > 0) {
      const n = ghost.soldiers.length;
      const cx = ghost.soldiers.reduce((s, p) => s + p.x, 0) / n;
      const cy = ghost.soldiers.reduce((s, p) => s + p.y, 0) / n;
      const len = 2.5;
      const tip = {
        x: cx + Math.cos(ghost.facingRad) * len,
        y: cy + Math.sin(ghost.facingRad) * len,
      };
      const back = ghost.facingRad + Math.PI;
      g.moveTo(cx, cy)
        .lineTo(tip.x, tip.y)
        .moveTo(tip.x, tip.y)
        .lineTo(tip.x + Math.cos(back - 0.5) * 0.8, tip.y + Math.sin(back - 0.5) * 0.8)
        .moveTo(tip.x, tip.y)
        .lineTo(tip.x + Math.cos(back + 0.5) * 0.8, tip.y + Math.sin(back + 0.5) * 0.8)
        .stroke({ color: 0xffffff, width: 2 * px, alpha: 0.9 });
    }
  }
}

/** A zone marked out on the map: a pale fill under a dashed outline, so it reads as not yet there. */
export function drawZone(g: Graphics, zone: ObjectiveZoneShape, px: number) {
  const dash = 10 * px;
  const outline: Point[] = [];
  if (zone.kind === 'circle') {
    const { center: c, radius } = zone;
    g.circle(c.x, c.y, radius).fill({ color: BOX_COLOR, alpha: 0.12 });
    const steps = Math.max(24, Math.ceil((2 * Math.PI * radius) / dash));
    for (let k = 0; k <= steps; k++) {
      const a = (k / steps) * Math.PI * 2;
      outline.push({ x: c.x + Math.cos(a) * radius, y: c.y + Math.sin(a) * radius });
    }
  } else {
    const { x, y, width, height } = zone;
    g.rect(x, y, width, height).fill({ color: BOX_COLOR, alpha: 0.12 });
    const corners = [
      { x, y },
      { x: x + width, y },
      { x: x + width, y: y + height },
      { x, y: y + height },
      { x, y },
    ];
    for (let i = 0; i + 1 < corners.length; i++) {
      const a = corners[i];
      const b = corners[i + 1];
      const n = Math.max(1, Math.ceil(Math.hypot(b.x - a.x, b.y - a.y) / dash));
      for (let k = 0; k <= n; k++)
        outline.push({ x: a.x + ((b.x - a.x) * k) / n, y: a.y + ((b.y - a.y) * k) / n });
    }
  }
  // Every other segment of the outline: a dashed line whatever the zoom.
  for (let i = 0; i + 1 < outline.length; i += 2)
    g.moveTo(outline[i].x, outline[i].y).lineTo(outline[i + 1].x, outline[i + 1].y);
  g.stroke({ color: BOX_COLOR, width: 2 * px, alpha: 0.95 });
}
