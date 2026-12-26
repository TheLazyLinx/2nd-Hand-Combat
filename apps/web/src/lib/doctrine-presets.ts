/**
 * Applying a doctrine preset to a soldier, group or faction (ADR 0018 §7). Scenarios store only
 * the settings, not the preset they came from, so the preset in force is recognised by them.
 */
import type { DoctrineOverrides, DoctrinePreset } from './types';

const entries = (doctrine: DoctrineOverrides) =>
  Object.entries(doctrine) as [keyof DoctrineOverrides, unknown][];

/** The settings of `preset` that `overrides` still holds unchanged. */
function unchanged(overrides: DoctrineOverrides, preset: DoctrinePreset) {
  return entries(preset.doctrine)
    .filter(([field, value]) => JSON.stringify(overrides[field]) === JSON.stringify(value))
    .map(([field]) => field);
}

/**
 * The settings left over from the preset applied before: those of the preset that `overrides`
 * matches best, if more than half of it is unchanged. Fewer are taken for settings made by hand.
 */
function leftFromPreset(overrides: DoctrineOverrides, presets: readonly DoctrinePreset[]) {
  let best: (keyof DoctrineOverrides)[] = [];
  let bestShare = 0.5;
  for (const preset of presets) {
    const fields = unchanged(overrides, preset);
    const share = fields.length / entries(preset.doctrine).length;
    if (share > bestShare || (share === bestShare && best.length && fields.length > best.length)) {
      best = fields;
      bestShare = share;
    }
  }
  return best;
}

/**
 * `overrides` after applying `preset`: what is left of the preset applied before goes back to
 * inheriting, settings changed by hand stay, and the new preset's settings are written over both.
 */
export function withPreset(
  overrides: DoctrineOverrides,
  preset: DoctrinePreset,
  presets: readonly DoctrinePreset[],
): DoctrineOverrides {
  const next = { ...overrides };
  for (const field of leftFromPreset(overrides, presets)) delete next[field];
  return { ...next, ...preset.doctrine };
}
