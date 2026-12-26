/**
 * The doctrine field table, and the shape check for partial `DoctrineOverrides` read from
 * scenario JSON (v4+ units, v3+ faction and group doctrine).
 *
 * `DOCTRINE_FIELDS` has one row per `DoctrineOverrides` key, checked at compile time, so adding a
 * Rust doctrine field without a row fails `npm run check`. `doctrine.ts` resolves doctrine over
 * it. Rows are in a fixed order so the first shape error is stable. Only types are checked here;
 * Rust validates values, enums, and numeric limits.
 */

import type { DoctrineOverrides } from './types';

export type FieldShape = 'number' | 'string' | 'boolean' | 'object';
type Row = readonly [keyof DoctrineOverrides, FieldShape, string];
type Missing<Rows extends readonly Row[]> = Exclude<keyof DoctrineOverrides, Rows[number][0]>;

/** Returns `rows` unchanged; a `DoctrineOverrides` key without a row is a type error naming it. */
function everyField<const Rows extends readonly Row[]>(
  rows: Rows & ([Missing<Rows>] extends [never] ? unknown : { missingRows: Missing<Rows> }),
): Rows {
  return rows;
}

/** Field, expected JSON type, and the error shown when the type is wrong. */
export const DOCTRINE_FIELDS = everyField([
  ['engagementDistance', 'number', 'Approach distance must be a number.'],
  ['fallbackHp', 'number', 'Fallback HP doctrine must be a number.'],
  ['positionPreference', 'string', 'Unknown position preference doctrine.'],
  ['routePreference', 'string', 'Unknown route preference doctrine.'],
  ['grenades', 'object', 'Grenade doctrine must be an object.'],
  ['medical', 'object', 'Medical doctrine must be an object.'],
  ['outOfAmmoBehavior', 'string', 'Unknown empty-rifle behavior.'],
  ['fireWhileMoving', 'boolean', 'Fire while moving doctrine must be a boolean.'],
  ['mission', 'string', 'Unknown mission doctrine.'],
  ['chargeDistance', 'number', 'Charge distance doctrine must be a number.'],
  ['bayonet', 'string', 'Unknown bayonet doctrine.'],
  ['maxShootersPerTarget', 'number', 'Shooters per target doctrine must be a number.'],
  ['fireAtSuspected', 'boolean', 'Fire at suspected doctrine must be a boolean.'],
  ['formation', 'string', 'Unknown formation doctrine.'],
  ['formationSpacing', 'number', 'Formation spacing doctrine must be a number.'],
  ['formationOverCover', 'boolean', 'Formation over cover doctrine must be a boolean.'],
  ['fireDiscipline', 'string', 'Unknown fire discipline doctrine.'],
  ['firePosture', 'string', 'Unknown fire posture doctrine.'],
  ['fireWhileRushing', 'boolean', 'Fire while rushing doctrine must be a boolean.'],
  ['initiative', 'string', 'Unknown initiative doctrine.'],
  ['deploymentInertia', 'number', 'Deployment inertia doctrine must be a number.'],
  ['fireTempo', 'string', 'Unknown fire tempo doctrine.'],
  ['tempoLatitude', 'string', 'Unknown tempo latitude doctrine.'],
  ['chargeTrigger', 'string', 'Unknown charge trigger doctrine.'],
  ['entrenchOnHold', 'boolean', 'Entrench on hold doctrine must be a boolean.'],
]);

function isPlainObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

/**
 * Returns a shallow copy of `raw` (`{}` when absent) with retired values replaced, or throws on the
 * first mistyped field.
 */
export function normalizeOverrides(raw: unknown, label: string): DoctrineOverrides {
  if (raw === undefined) return {};
  if (!isPlainObject(raw)) throw new Error(`${label} must be an object.`);
  for (const [field, shape, message] of DOCTRINE_FIELDS) {
    const value = raw[field];
    if (value === undefined) continue;
    const ok = shape === 'object' ? isPlainObject(value) : typeof value === shape;
    if (!ok) throw new Error(message);
  }
  const overrides = { ...raw } as DoctrineOverrides;
  // Files written before "Balanced" was removed: it was a near copy of cover.
  if (raw.positionPreference === 'balanced') overrides.positionPreference = 'cover';
  return overrides;
}
