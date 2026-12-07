/**
 * The simulation Worker's wall-clock pacing (review ARCH-1): how many fixed 50 ms steps a pump
 * may run, when a frame is published, the behind-real-time indicator, and the step timing a
 * publish reports.
 *
 * Invariant: presentation only. Pacing decides when steps run and when frames are published,
 * never what a step does, so playback speed and frame rate cannot change outcomes.
 */
import type { PlaybackSpeed, WorkerStepTiming } from './types';

/** One fixed simulation step (20 Hz). */
export const STEP_MS = 50;
/** Most steps one pump may owe; older lag is dropped, not replayed. */
export const MAX_CATCHUP_STEPS = 5;
/** Wall-clock budget for one pump's steps. */
export const MAX_PUMP_COMPUTE_MS = 32;
/** Pumps without a clamp before the behind-real-time indicator clears. */
const CAUGHT_UP_PUMPS_TO_CLEAR = 10;
/** Wall-clock publish interval when playing faster than real time. */
const FAST_PUBLISH_MS = 90;

/** Adds `elapsedMs` of wall time at `speed`, capped at `MAX_CATCHUP_STEPS` steps owed. */
export function accrue(accumulator: number, elapsedMs: number, speed: PlaybackSpeed) {
  const raw = accumulator + elapsedMs * speed;
  const max = STEP_MS * MAX_CATCHUP_STEPS;
  const clamped = raw > max;
  const next = clamped ? max : raw;
  return { accumulator: next, steps: Math.floor(next / STEP_MS), clamped };
}

export interface PublishState {
  finished: boolean;
  tick: number;
  lastPublishedTick: number;
  speed: PlaybackSpeed;
  /** Pause-on-contact is armed and has not fired yet: publish every two ticks to catch contact. */
  watchingForContact: boolean;
  msSincePublish: number;
}

/**
 * Whether to publish after a pump: at once when the battle finishes, every tick below 1×, every
 * two ticks at 1× (or while watching for contact), otherwise at ~10 Hz wall clock.
 */
export function shouldPublish(s: PublishState): boolean {
  if (s.finished) return true;
  if (s.speed < 1) return s.tick !== s.lastPublishedTick;
  if (s.speed === 1 || s.watchingForContact) {
    return Math.floor(s.tick / 2) !== Math.floor(s.lastPublishedTick / 2);
  }
  return (
    s.msSincePublish >= FAST_PUBLISH_MS || s.tick - s.lastPublishedTick >= Math.round(2 * s.speed)
  );
}

/** The behind-real-time indicator: set by any clamped pump, cleared after a run of clean ones. */
export class LagTracker {
  private behind = false;
  private caughtUpPumps = 0;

  constructor(private readonly onChange: (behind: boolean) => void) {}

  update(clamped: boolean) {
    if (clamped) {
      this.caughtUpPumps = 0;
      this.set(true);
    } else if (this.behind && ++this.caughtUpPumps >= CAUGHT_UP_PUMPS_TO_CLEAR) {
      this.caughtUpPumps = 0;
      this.set(false);
    }
  }

  clear() {
    this.caughtUpPumps = 0;
    this.set(false);
  }

  private set(next: boolean) {
    if (this.behind === next) return;
    this.behind = next;
    this.onChange(next);
  }
}

/** Step counts and batch times accumulated between publishes. */
export class StepTimingTracker {
  private steps = 0;
  private totalMs = 0;
  private worstBatchMs = 0;

  record(steps: number, batchMs: number) {
    this.steps += steps;
    this.totalMs += batchMs;
    if (batchMs > this.worstBatchMs) this.worstBatchMs = batchMs;
  }

  /** The timing since the last publish (`undefined` when no step ran), then starts afresh. */
  consume(): WorkerStepTiming | undefined {
    if (this.steps === 0) return undefined;
    const timing = { steps: this.steps, totalMs: this.totalMs, worstBatchMs: this.worstBatchMs };
    this.reset();
    return timing;
  }

  reset() {
    this.steps = 0;
    this.totalMs = 0;
    this.worstBatchMs = 0;
  }
}
