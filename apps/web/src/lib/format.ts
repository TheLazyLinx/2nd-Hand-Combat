/**
 * Shared display formatting for simulation numbers across UI components and canvas labels.
 *
 * Simulation calculations remain full-precision `f64` in Rust and `number` in TypeScript;
 * this module formats them for presentation as whole numbers or up to 1–2 decimal places,
 * suppressing IEEE-754 noise, `-0`, and non-finite strings (`NaN`, `Infinity`).
 */

const NON_FINITE = '—';

/** Nearest whole number (`0` decimals), normalizing `-0` to `"0"`. */
export function formatWhole(value: number): string {
  if (!Number.isFinite(value)) return NON_FINITE;
  const rounded = Math.round(value);
  return String(rounded === 0 ? 0 : rounded);
}

/**
 * Whole HP / condition display: `"0"` at or below zero, otherwise at least `"1"` so a living
 * soldier bleeding below `0.5` never renders as `0 HP`.
 */
export function formatHp(value: number): string {
  if (!Number.isFinite(value)) return NON_FINITE;
  if (value <= 0) return '0';
  return String(Math.max(1, Math.round(value)));
}

/** Fixed `1` or `2` decimal places (weights, multipliers, live clocks), normalizing `-0`. */
export function formatFixed(value: number, decimals: 1 | 2): string {
  if (!Number.isFinite(value)) return NON_FINITE;
  const text = value.toFixed(decimals);
  return Number(text) === 0 && text.startsWith('-') ? text.slice(1) : text;
}

/**
 * Up to `1` or `2` decimal places with trailing zeros stripped (`100.0` → `"100"`,
 * `2.50` → `"2.5"`, `1.25` → `"1.25"`). Useful for distances, speeds, and doctrine settings.
 */
export function formatDecimal(value: number, maxDecimals: 1 | 2 = 1): string {
  if (!Number.isFinite(value)) return NON_FINITE;
  const fixed = formatFixed(value, maxDecimals);
  const dot = fixed.indexOf('.');
  if (dot === -1) return fixed;
  let end = fixed.length;
  while (end > dot + 1 && fixed[end - 1] === '0') end--;
  if (end === dot + 1) end = dot;
  return fixed.slice(0, end);
}
