/**
 * Map Maker scenario edits for doctrine and command structure: per-unit, per-group and
 * per-faction doctrine overrides and presets, group/faction names, group parent and leader links,
 * objective patches, and the Officer Mode block. Each function mutates a draft scenario in place
 * (the caller wraps it in an undoable edit); unknown ids are ignored. Rust validates the result.
 */
import { copy } from './editor';
import type {
  Doctrine,
  DoctrineOverrides,
  ObjectiveZoneDefinition,
  OfficerModeConfig,
  Scenario,
} from './types';

/** Which doctrine layer an override belongs to (unit over group over faction). */
export type DoctrineLevel = 'unit' | 'group' | 'faction';

/** Longest accepted group or faction name, matching Rust validation. */
export const NAME_MAX = 64;

function holder(s: Scenario, level: DoctrineLevel, id: number) {
  switch (level) {
    case 'unit':
      return s.units.find((u) => u.id === id);
    case 'group':
      return s.groups.find((g) => g.id === id);
    case 'faction':
      return s.factions.find((f) => f.id === id);
  }
}

/** Sets one doctrine override on the unit, group or faction `id`. */
export function setDoctrineField<K extends keyof Doctrine>(
  s: Scenario,
  level: DoctrineLevel,
  id: number,
  field: K,
  value: Doctrine[K],
) {
  const target = holder(s, level, id);
  if (target) target.doctrine = { ...target.doctrine, [field]: value };
}

/** Removes these doctrine overrides so each field inherits from the next layer up. */
export function resetDoctrineFields(
  s: Scenario,
  level: DoctrineLevel,
  id: number,
  fields: readonly (keyof Doctrine)[],
) {
  const target = holder(s, level, id);
  if (!target) return;
  const next = { ...target.doctrine };
  for (const field of fields) delete next[field];
  target.doctrine = next;
}

/** Merges a doctrine preset's overrides over the existing ones. */
export function applyDoctrinePreset(
  s: Scenario,
  level: DoctrineLevel,
  id: number,
  overrides: DoctrineOverrides,
) {
  const target = holder(s, level, id);
  if (target) target.doctrine = { ...target.doctrine, ...copy(overrides) };
}

/** Whether `name` (already trimmed) is an acceptable group or faction name. */
export function validName(name: string): boolean {
  return name.length > 0 && name.length <= NAME_MAX;
}

/** Renames group or faction `id`; the caller checks `validName` first. */
export function renameEntity(s: Scenario, kind: 'group' | 'faction', id: number, name: string) {
  const target =
    kind === 'group' ? s.groups.find((g) => g.id === id) : s.factions.find((f) => f.id === id);
  if (target) target.name = name;
}

/** Sets or clears a group's parent group or leader soldier. */
export function setGroupLink(
  s: Scenario,
  groupId: number,
  link: 'parent' | 'leader',
  value: number | undefined,
) {
  const target = s.groups.find((g) => g.id === groupId);
  if (!target) return;
  if (value !== undefined) target[link] = value;
  else delete target[link];
}

/** Applies `patch` to objective `id`; an explicit `initialOwner: undefined` clears the owner. */
export function patchObjective(s: Scenario, id: number, patch: Partial<ObjectiveZoneDefinition>) {
  const target = (s.objectiveZones ?? []).find((z) => z.id === id);
  if (!target) return;
  Object.assign(target, patch);
  if ('initialOwner' in patch && patch.initialOwner === undefined) delete target.initialOwner;
}

/** Sets or removes the scenario's Officer Mode block. */
export function setOfficerMode(s: Scenario, cfg: OfficerModeConfig | undefined) {
  if (cfg === undefined) delete s.officerMode;
  else s.officerMode = copy(cfg);
}
