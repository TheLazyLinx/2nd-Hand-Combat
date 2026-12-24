/**
 * Labels and one-line readouts for the live inspectors (`LiveUnitStatus`, `LiveGunStatus`) and
 * the hover card: postures, injuries, morale states, gun states and status pills, the ready
 * weapon, field dressing and rifle-pit work, the ground a soldier stands on, and a gun's bearing.
 *
 * Invariant: pure presentation over what the frame or inspection reply already holds. It never
 * fills in what fog of war withheld: a `null` stays a `null` for the caller to explain.
 */
import { formatDecimal, formatFixed, formatWhole } from './format';
import type { Posture } from './live-frame';
import type {
  Catalog,
  EmplacedWeaponSnapshot,
  FieldworkSnapshot,
  FieldworkTask,
  HitZone,
  InjuryState,
  MoraleStateKind,
  MountStateKind,
  NonBattleCondition,
  Scenario,
  TerrainStatus,
  UnitPlacement,
  WeaponStatusSnapshot,
} from './types';

export const POSTURE_LABELS: Record<Posture, string> = {
  standing: 'Standing',
  kneeling: 'Kneeling',
  crouched: 'Crouched',
  ducked: 'Ducked',
  prone: 'Prone',
};

export const INJURY_LABELS: Record<InjuryState, string> = {
  healthy: 'Healthy',
  lightlyWounded: 'Walking wounded',
  incapacitated: 'WIA',
  killed: 'KIA',
};

export const NON_BATTLE_LABELS: Record<NonBattleCondition, string> = {
  dysentery: 'Dysentery',
  exhausted: 'Exhausted',
  chronicStress: 'Chronic stress',
};

export const HIT_ZONE_LABELS: Record<HitZone, string> = {
  head: 'Head wound',
  torso: 'Torso wound',
  limb: 'Limb wound',
};

export const MORALE_LABELS: Record<MoraleStateKind, string> = {
  steady: 'Steady',
  wary: 'Wary',
  shaken: 'Shaken',
  pinned: 'Pinned down',
  broken: 'Broken',
  surrendered: 'Surrendered',
};

export const MOUNT_STATE_LABELS: Record<MountStateKind, string> = {
  emplaced: 'Emplaced',
  pivoting: 'Turning',
  packing: 'Packing up',
  packed: 'Packed',
  settingUp: 'Setting up',
};

/** Status tone of a badge or meter; always shown beside a text label, never alone. */
export type Tone = 'steady' | 'wary' | 'shaken' | 'pinned' | 'broken' | 'neutral';

export const MORALE_TONES: Record<MoraleStateKind, Tone> = {
  steady: 'steady',
  wary: 'wary',
  shaken: 'shaken',
  pinned: 'pinned',
  broken: 'broken',
  surrendered: 'broken',
};

export const INJURY_TONES: Record<InjuryState, Tone> = {
  healthy: 'steady',
  lightlyWounded: 'shaken',
  incapacitated: 'pinned',
  killed: 'broken',
};

/** Tone of a `0–100` reading where more is better (condition) or worse (suppression, heat). */
export function levelTone(value: number, higherIsWorse: boolean): Tone {
  const bad = higherIsWorse ? value : 100 - value;
  return bad >= 67 ? 'broken' : bad >= 34 ? 'shaken' : 'steady';
}

/** The catalog name of an item, `Unarmed` for none. */
export function itemName(catalog: Catalog, itemId: string | null): string {
  if (!itemId) return 'Unarmed';
  return catalog.items.find((item) => item.id === itemId)?.name ?? itemId;
}

/** The squad a soldier belongs to, or `null` when he has none. */
export function squadOf(scenario: Scenario | null, unit: UnitPlacement): string | null {
  if (!scenario || unit.group === undefined) return null;
  return scenario.groups.find((g) => g.id === unit.group)?.name ?? null;
}

/**
 * The ready weapon (`Ready: Lebel Mle 1886 · Magazine: 6 / 8`) and what it is doing, if anything
 * (`Reloading…`, `Bayonet fixed`, `Drawing…`).
 */
export function weaponReadout(
  catalog: Catalog,
  weapon: WeaponStatusSnapshot,
): { text: string; tag: string | null } {
  const name = itemName(catalog, weapon.readyItemId);
  const parts = [weapon.sheathing ? `Sheathing: ${name}` : `Ready: ${name}`];
  if (weapon.magazineCapacity !== null) {
    parts.push(`Magazine: ${weapon.magazineLoaded ?? 0} / ${weapon.magazineCapacity}`);
  }
  let tag: string | null = null;
  if (weapon.sheathing) tag = 'Sheathing…';
  else if (weapon.bladeDrawn) tag = weapon.switching ? 'Drawing…' : 'Blade drawn';
  else if (weapon.reloading) tag = 'Reloading…';
  else if (weapon.fixedBayonet) {
    tag = weapon.switching ? 'Fixing bayonet…' : `${itemName(catalog, weapon.fixedBayonet)} fixed`;
  }
  return { text: parts.join(' · '), tag };
}

/**
 * The ground under a soldier: `Woodland · 2.4 m · ×0.70 · 65% cover`. Cover is his directional
 * protection against his current target, left out when he has none.
 */
export function terrainReadout(catalog: Catalog, terrain: TerrainStatus): string {
  const surface = catalog.surfaces.find((s) => s.id === terrain.surface)?.name ?? terrain.surface;
  const parts = [
    surface,
    `${formatDecimal(terrain.elevation, 1)} m`,
    `×${formatFixed(terrain.movementMultiplier, 2)}`,
  ];
  if (terrain.protection !== null) parts.push(`${formatWhole(terrain.protection * 100)}% cover`);
  return parts.join(' · ');
}

/** Compass bearing in whole degrees (0° north, clockwise) of a facing; map y grows southward. */
export function compassBearing(facingRad: number): number {
  return Math.round(((((facingRad * 180) / Math.PI + 90) % 360) + 360) % 360);
}

export const FIELDWORK_LABELS: Record<FieldworkTask, string> = {
  dressingOwnWound: 'Dressing own wound',
  dressingComrade: 'Dressing comrade',
  digging: 'Digging in',
  inScrape: 'In rifle pit',
};

/** A dressing's seconds left, a scrape's share dug, or nothing once he lies in the pit. */
export function fieldworkReadout(work: FieldworkSnapshot): { text: string; tag: string | null } {
  const text = FIELDWORK_LABELS[work.task];
  if (work.remainingSeconds !== null) {
    return { text, tag: `${formatFixed(work.remainingSeconds, 1)} s left` };
  }
  if (work.task === 'digging') return { text, tag: `${formatWhole(work.progress * 100)}%` };
  return { text, tag: null };
}

/** A gun's live trouble, in the order the crew deals with it. */
export function gunStatusPills(gun: EmplacedWeaponSnapshot): string[] {
  const pills: string[] = [];
  if (gun.destroyed) return pills;
  if (gun.jammed) pills.push(gun.clearingJam ? 'Clearing jam' : 'Jammed');
  if (gun.overheated) pills.push('Overheated');
  if (gun.reloading) pills.push('Reloading');
  return pills;
}
