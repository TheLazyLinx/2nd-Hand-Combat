/**
 * Shape check for partial `DoctrineOverrides` read from scenario JSON (v4+ units, v3+ faction
 * and group doctrine). Only types are checked here, in a fixed field order so the first error is
 * stable; Rust validates values, enums, and numeric limits.
 */

import type { DoctrineOverrides } from './types';

type Shape = 'number' | 'string' | 'boolean' | 'object';

/** Field, expected JSON type, and the error shown when the type is wrong. */
const FIELDS: ReadonlyArray<readonly [keyof DoctrineOverrides, Shape, string]> = [
  ['engagementDistance', 'number', 'Engagement distance doctrine must be a number.'],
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
];

function isPlainObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

/** Returns a shallow copy of `raw` (`{}` when absent), or throws on the first mistyped field. */
export function normalizeOverrides(raw: unknown, label: string): DoctrineOverrides {
  if (raw === undefined) return {};
  if (!isPlainObject(raw)) throw new Error(`${label} must be an object.`);
  for (const [field, shape, message] of FIELDS) {
    const value = raw[field];
    if (value === undefined) continue;
    const ok = shape === 'object' ? isPlainObject(value) : typeof value === shape;
    if (!ok) throw new Error(message);
  }
  return { ...raw } as DoctrineOverrides;
}
