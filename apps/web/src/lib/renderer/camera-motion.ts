/**
 * Camera motion for `MapView` (UI_IMPROVEMENTS U4): the keyboard pan loop, which moves the
 * camera while pan keys are held, and the glide that `centerOn` uses to look at a point.
 *
 * Invariants:
 * - Presentation only: moves the camera through `CameraHost.moveCamera`, never game state.
 * - One `requestAnimationFrame` loop at most, and only while a pan or glide is under way.
 * - Under `prefers-reduced-motion: reduce` a glide jumps straight to its target. (Held-key panning
 *   is the player's own continuous input, so it still moves.)
 */
import type { Point } from '../types';

export interface CameraState {
  x: number;
  y: number;
  zoom: number;
}

/** What camera motion needs from the map view. */
export interface CameraHost {
  readonly camera: CameraState;
  /** Map metres per CSS pixel at the current zoom. */
  metresPerPixel(): number;
  /** Sets the camera (clamped to the map) and notifies listeners. */
  moveCamera(camera: CameraState): void;
}

/** Keyboard pan speed at multiplier 1, in CSS pixels per second. */
const PAN_PIXELS_PER_SECOND = 720;
const GLIDE_MS = 320;
/** Longest frame step the pan loop takes, so a stalled tab does not leap. */
const MAX_STEP_S = 0.05;

function prefersReducedMotion(): boolean {
  return window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? false;
}

const easeOut = (t: number) => 1 - (1 - t) ** 3;

export class CameraMotion {
  private pan = { x: 0, y: 0, speed: 1 };
  private glide: { from: CameraState; to: CameraState; started: number } | null = null;
  private frame: number | null = null;
  private lastTime: number | null = null;

  constructor(private readonly host: CameraHost) {}

  /**
   * Pans along (`x`, `y`) in screen axes, each -1, 0 or 1, at `speed` times the base rate until
   * called again with a zero vector. Panning cancels a glide.
   */
  setPan(x: number, y: number, speed: number) {
    const length = Math.hypot(x, y);
    this.pan =
      length > 0 ? { x: x / length, y: y / length, speed } : { x: 0, y: 0, speed: this.pan.speed };
    if (length > 0) this.glide = null;
    this.schedule();
  }

  /** Glides the camera to look at `point`, zoomed to at least `minZoom`. */
  glideTo(point: Point, minZoom: number) {
    const from = { ...this.host.camera };
    const to = { x: point.x, y: point.y, zoom: Math.max(minZoom, from.zoom) };
    if (prefersReducedMotion()) {
      this.glide = null;
      this.host.moveCamera(to);
      return;
    }
    this.glide = { from, to, started: performance.now() };
    this.schedule();
  }

  /** Ends a glide where it is, e.g. when the player zooms or drags the map meanwhile. */
  cancelGlide() {
    if (!this.glide) return;
    this.glide = null;
    this.schedule();
  }

  /** Stops panning and gliding (where a glide stops, the camera stays). */
  stop() {
    this.pan = { x: 0, y: 0, speed: this.pan.speed };
    this.glide = null;
    if (this.frame !== null) cancelAnimationFrame(this.frame);
    this.frame = null;
    this.lastTime = null;
  }

  private get active(): boolean {
    return this.glide !== null || this.pan.x !== 0 || this.pan.y !== 0;
  }

  private schedule() {
    if (!this.active) {
      this.stop();
      return;
    }
    if (this.frame === null) this.frame = requestAnimationFrame(this.step);
  }

  private step = (now: number) => {
    this.frame = null;
    const dt = this.lastTime === null ? 1 / 60 : Math.min(MAX_STEP_S, (now - this.lastTime) / 1000);
    this.lastTime = now;
    if (this.glide) {
      const { from, to, started } = this.glide;
      const t = Math.min(1, Math.max(0, (now - started) / GLIDE_MS));
      const k = easeOut(t);
      this.host.moveCamera({
        x: from.x + (to.x - from.x) * k,
        y: from.y + (to.y - from.y) * k,
        zoom: from.zoom + (to.zoom - from.zoom) * k,
      });
      if (t >= 1) this.glide = null;
    } else if (this.pan.x !== 0 || this.pan.y !== 0) {
      const metres = PAN_PIXELS_PER_SECOND * this.pan.speed * dt * this.host.metresPerPixel();
      const camera = this.host.camera;
      this.host.moveCamera({
        x: camera.x + this.pan.x * metres,
        y: camera.y + this.pan.y * metres,
        zoom: camera.zoom,
      });
    }
    if (this.active) this.frame = requestAnimationFrame(this.step);
    else this.lastTime = null;
  };
}
