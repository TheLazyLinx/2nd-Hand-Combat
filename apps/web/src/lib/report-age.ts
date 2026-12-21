/**
 * How old what the player is shown is. In Officer Mode's Commander view his own soldiers and guns
 * out of his sight appear as last seen or reported (ADR 0021 section 8): the frame says which tick
 * each describes, and these turn it into the age every readout uses. Presentation only.
 */

/** Seconds in one simulation tick. */
export const STEP_SECONDS = 0.05;

/** Seconds since `knownTick` in a frame of `tick`; `null` when it is seen live. */
export function reportAgeSeconds(knownTick: number, tick: number): number | null {
  return knownTick < tick ? (tick - knownTick) * STEP_SECONDS : null;
}

/** "23 s ago", then whole minutes: "3 min ago". */
export function reportAgeText(seconds: number): string {
  return seconds < 60 ? `${Math.floor(seconds)} s ago` : `${Math.floor(seconds / 60)} min ago`;
}
