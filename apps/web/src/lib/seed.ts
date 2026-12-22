/**
 * The battle seed as the setup screens edit it: parsing a typed seed and drawing a new one. The
 * simulation is deterministic, so the same seed, setup and orders give the same battle.
 */

export const MAX_SEED = 0xffffffff;
export const SEED_ERROR = `Seed must be a whole number from 0 to ${MAX_SEED}.`;

/** The seed typed as `raw`, or `null` when it is not one. */
export function parseSeed(raw: string): number | null {
  const value = Number(raw);
  const valid = raw.trim() !== '' && Number.isSafeInteger(value) && value >= 0 && value <= MAX_SEED;
  return valid ? value : null;
}

/** A random seed other than `current`. */
export function newSeed(current: number): number {
  const [drawn] = crypto.getRandomValues(new Uint32Array(1));
  return drawn === current ? (drawn + 1) % (MAX_SEED + 1) : drawn;
}
