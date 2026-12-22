/**
 * Short-lived impact effects (ADR 0011 impacts): tracers only when `origin !== null`, melee
 * slash / parry cues, impact marks and blast rings, driven solely by snapshot `ImpactEvent`s and
 * expired on wall-clock time. Exposes `data-rendered-impacts` / `data-active-tracers` for tests.
 *
 * Invariant: presentation only; never feeds anything back into the simulation.
 */

import { Graphics } from 'pixi.js';
import type { ImpactEvent, ImpactKind, ImpactSource, Point } from '../types';
import type { MapView } from './map-view';

const MAX_ACTIVE_EFFECTS = 256;
const SHOT_EFFECT_MS = 250;
const BLAST_EFFECT_MS = 400;
/** The share of its life a blast ring grows for; it then fades at full size. */
const BLAST_GROWTH = 0.4;

/**
 * Ring radius in metres of a blast `age` (0 to 1) through its life. It reaches the simulation's
 * harm radius while still bright, so the player sees who was inside it.
 */
export function blastRingRadius(blastRadius: number, age: number): number {
  return blastRadius * Math.min(1, 0.25 + (0.75 * age) / BLAST_GROWTH);
}

interface ActiveImpact {
  origin: Point | null;
  impact: Point;
  source: ImpactSource;
  kind: ImpactKind;
  friendlyFire: boolean;
  /** Harm radius in metres; 0 when nothing burst. */
  blastRadius: number;
  startedAt: number;
  expiresAt: number;
}

export class ImpactEffectsLayer {
  readonly graphics = new Graphics();

  private active: ActiveImpact[] = [];
  private lastImpactTick = 0;
  private renderedCount = 0;

  constructor(private readonly mapView: MapView) {}

  /** Forgets every effect (battle cleared or reset). */
  reset() {
    this.lastImpactTick = 0;
    this.renderedCount = 0;
    this.active = [];
    this.graphics.clear();
    this.mapView.host.dataset.renderedImpacts = '0';
    this.mapView.host.dataset.activeTracers = '0';
  }

  /** Starts effects for impacts newer than the last frame's; draws them while running. */
  ingest(impacts: readonly ImpactEvent[], tick: number, now: number, running: boolean) {
    if (tick < this.lastImpactTick) {
      this.lastImpactTick = 0;
      this.renderedCount = 0;
      this.active = [];
    }
    let maxTick = this.lastImpactTick;
    for (const ev of impacts) {
      if (ev.tick <= this.lastImpactTick) continue;
      const ttl = ev.source === 'blast' ? BLAST_EFFECT_MS : SHOT_EFFECT_MS;
      this.active.push({
        origin: ev.origin,
        impact: ev.impact,
        source: ev.source,
        kind: ev.kind,
        friendlyFire: ev.friendlyFire,
        blastRadius: ev.blastRadius ?? 0,
        startedAt: now,
        expiresAt: now + ttl,
      });
      this.renderedCount++;
      if (ev.tick > maxTick) maxTick = ev.tick;
    }
    if (this.active.length > MAX_ACTIVE_EFFECTS) {
      this.active.splice(0, this.active.length - MAX_ACTIVE_EFFECTS);
    }
    this.lastImpactTick = Math.max(maxTick, tick);
    if (!running) {
      this.active = [];
      this.graphics.clear();
      this.mapView.host.dataset.renderedImpacts = String(this.renderedCount);
      this.mapView.host.dataset.activeTracers = '0';
    } else {
      this.draw(now);
    }
  }

  /** Draws live effects at `now`, dropping expired ones. */
  draw(now: number) {
    this.graphics.clear();
    let write = 0;
    for (let i = 0; i < this.active.length; i++) {
      const e = this.active[i];
      if (e.expiresAt <= now) continue;
      this.active[write++] = e;
      if (
        !(e.origin !== null && this.mapView.inView(e.origin.x, e.origin.y)) &&
        !this.mapView.inView(e.impact.x, e.impact.y, e.blastRadius)
      ) {
        continue;
      }
      const alpha = Math.max(0, Math.min(1, (e.expiresAt - now) / (e.expiresAt - e.startedAt)));
      if (e.source === 'blast') {
        const radius = blastRingRadius(e.blastRadius, 1 - alpha);
        const color = e.friendlyFire ? 0xff4f3d : 0xff9b42;
        this.graphics
          .circle(e.impact.x, e.impact.y, radius)
          .fill({ color, alpha: 0.22 * alpha })
          .stroke({ color, width: Math.max(0.1, 0.03 * e.blastRadius), alpha: 0.9 * alpha });
        continue;
      }
      if (e.source === 'melee') {
        const color = e.kind === 'parried' ? 0xdbe7f2 : e.friendlyFire ? 0xff4f3d : 0xd94b3d;
        if (e.origin !== null) {
          this.graphics
            .moveTo(e.origin.x, e.origin.y)
            .lineTo(e.impact.x, e.impact.y)
            .stroke({ color: 0xe6edf2, width: 0.09, alpha: 0.85 * alpha });
        }
        this.graphics
          .circle(e.impact.x, e.impact.y, e.kind === 'parried' ? 0.2 : 0.28)
          .stroke({ color, width: 0.08, alpha: 0.95 * alpha });
        continue;
      }
      const tracerColor = e.friendlyFire ? 0xff6b57 : e.kind === 'soldier' ? 0xffe08a : 0xf4e3b2;
      if (e.origin !== null) {
        this.graphics
          .moveTo(e.origin.x, e.origin.y)
          .lineTo(e.impact.x, e.impact.y)
          .stroke({ color: tracerColor, width: 0.08, alpha: 0.85 * alpha });
      }
      if (e.kind === 'soldier') {
        this.graphics
          .circle(e.impact.x, e.impact.y, 0.22)
          .stroke({ color: e.friendlyFire ? 0xff3b30 : 0xff7a5c, width: 0.07, alpha: 0.9 * alpha });
      } else if (e.kind === 'obstacle') {
        this.graphics
          .circle(e.impact.x, e.impact.y, 0.14)
          .fill({ color: 0xfff3c4, alpha: 0.9 * alpha });
      } else if (e.kind === 'ground') {
        this.graphics
          .circle(e.impact.x, e.impact.y, 0.12)
          .fill({ color: 0xc8b58a, alpha: 0.8 * alpha });
      } else if (e.kind === 'vegetation') {
        this.graphics
          .circle(e.impact.x, e.impact.y, 0.13)
          .fill({ color: 0x9ad47d, alpha: 0.85 * alpha });
      }
    }
    this.active.length = write;
    this.mapView.host.dataset.renderedImpacts = String(this.renderedCount);
    this.mapView.host.dataset.activeTracers = String(write);
  }
}
