/**
 * Map Maker edits that depend on the current selection or need input checks before an undoable
 * change: selected-entity move/delete/resize, patrol order, unit faction changes, groups,
 * group/faction names, factions, map resize, seed and time limit. Each runs through
 * `MakerSession.edit`; the scenario mutations live in the pure `lib/editor-*.ts` helpers.
 * Invalid input sets `MakerSession.error` (and restores the input) instead of editing.
 */
import { resizeScenario } from '../../lib/editor';
import { NAME_MAX, renameEntity, validName } from '../../lib/editor-doctrine';
import {
  addGroup,
  assignUnitGroup,
  deleteGroup,
  dropMissingCommander,
  removeFactionFrom,
  removeSelectionFrom,
} from '../../lib/editor-entities';
import { moveSelectedAxis, resizeObstacleAxis } from '../../lib/editor-selection';
import type { Scenario } from '../../lib/types';
import type { MakerSession } from './maker-session.svelte';

/** Runs `change` on the selected soldier as one undoable edit. */
export function editSelectedUnit(m: MakerSession, change: (s: Scenario, id: number) => void) {
  const id = m.selectedUnit?.id;
  if (id !== undefined) m.editScenario((s) => change(s, id));
}

/**
 * Applies the number typed in `input` as one undoable edit. When `change` turns it down (or the
 * field is empty) nothing changes: `refusal` is shown and the field goes back to `current`.
 */
function editNumber(
  m: MakerSession,
  input: HTMLInputElement,
  current: number,
  refusal: string,
  change: (s: Scenario, value: number) => boolean,
) {
  const value = input.value.trim() === '' ? NaN : Number(input.value);
  let accepted = false;
  if (Number.isFinite(value)) m.editScenario((s) => (accepted = change(s, value)));
  m.error = accepted ? '' : refusal;
  if (!accepted) input.value = String(current);
}

/** Moves the selected soldier, gun, patrol point or obstacle to the coordinate in `input`. */
export function moveSelected(m: MakerSession, axis: 'x' | 'y', input: HTMLInputElement) {
  const selection = m.session?.selection;
  const at =
    m.selectedUnit?.position ??
    m.selectedEmplaced?.position ??
    m.selectedPatrol ??
    m.selectedObstacle;
  if (!selection || !at || !m.scenario) return;
  const { map } = m.scenario;
  const limit = axis === 'x' ? map.width : map.height;
  const obstacle = m.selectedObstacle;
  const refusal = obstacle
    ? `Obstacle ${axis.toUpperCase()} must be a whole number from 0 to ${limit - (axis === 'x' ? obstacle.width : obstacle.height)}.`
    : `${axis.toUpperCase()} must be at least 0 and less than ${limit}.`;
  editNumber(m, input, at[axis], refusal, (s, value) =>
    moveSelectedAxis(s, selection, axis, value),
  );
}

export function removeSelected(m: MakerSession) {
  const selection = m.session?.selection;
  if (!selection) return;
  m.editScenario((s) => removeSelectionFrom(s, selection));
  m.select(null);
}

export function reorderPatrol(m: MakerSession, direction: number) {
  const from = m.selectedPatrolIndex;
  const patrol = m.scenario?.map.patrol;
  if (from === null || !patrol) return;
  const to = from + direction;
  if (to < 0 || to >= patrol.length) return;
  m.editScenario((s) => {
    const point = s.map.patrol.splice(from, 1)[0];
    s.map.patrol.splice(to, 0, point);
  });
  m.select({ kind: 'patrol', index: to });
}

export function sizeObstacle(m: MakerSession, axis: 'width' | 'height', input: HTMLInputElement) {
  const sel = m.session?.selection;
  const obstacle = m.selectedObstacle;
  if (sel?.kind !== 'obstacle' || !obstacle || !m.scenario) return;
  const { map } = m.scenario;
  const max = axis === 'width' ? map.width - obstacle.x : map.height - obstacle.y;
  const label = axis === 'width' ? 'width' : 'depth';
  editNumber(
    m,
    input,
    obstacle[axis],
    `Obstacle ${label} must be a whole number from 1 to ${max}.`,
    (s, value) => resizeObstacleAxis(s, sel.index, axis, value),
  );
}

export function setObstacleHeight(m: MakerSession, input: HTMLInputElement) {
  const sel = m.session?.selection;
  const obstacle = m.selectedObstacle;
  const max = m.catalog?.editorRules.maxObstacleHeight;
  if (sel?.kind !== 'obstacle' || !obstacle || max === undefined) return;
  editNumber(
    m,
    input,
    obstacle.heightMetres,
    `Obstacle height must be more than 0 and at most ${max} m.`,
    (s, value) => {
      if (value <= 0 || value > max) return false;
      s.map.obstacles[sel.index].heightMetres = value;
      return true;
    },
  );
}

/** Moves the selected soldier to faction `value`, leaving its group, within the faction cap. */
export function changeUnitFaction(m: MakerSession, value: number) {
  const unit = m.selectedUnit;
  const s = m.scenario;
  const catalog = m.catalog;
  if (!unit || !s || !catalog || unit.faction === value) return;
  if (!s.factions.some((f) => f.id === value)) return;
  if (s.units.filter((u) => u.faction === value).length >= catalog.maxPerFaction) {
    m.error = 'That faction already has the maximum number of soldiers.';
    return;
  }
  editSelectedUnit(m, (draft, id) => {
    const target = draft.units.find((entry) => entry.id === id);
    if (!target) return;
    assignUnitGroup(draft, id, undefined);
    target.faction = value;
    dropMissingCommander(draft);
  });
}

export function createGroup(m: MakerSession, factionId: number) {
  let createdId: number | null = null;
  m.editScenario((s) => (createdId = addGroup(s, factionId)));
  if (createdId !== null) m.select({ kind: 'group', index: createdId });
}

export function removeGroup(m: MakerSession, groupId: number) {
  m.editScenario((s) => deleteGroup(s, groupId));
  if (m.session?.selection?.kind === 'group' && m.session.selection.index === groupId)
    m.select(null);
}

/** Renames a group or faction from `input`, restoring the old name when invalid. */
export function rename(
  m: MakerSession,
  kind: 'group' | 'faction',
  id: number,
  input: HTMLInputElement,
) {
  const s = m.scenario;
  if (!s) return;
  const name = input.value.trim();
  const list: readonly { id: number; name: string }[] = kind === 'group' ? s.groups : s.factions;
  const existing = list.find((entry) => entry.id === id);
  if (!existing) return;
  if (!validName(name)) {
    const label = kind === 'group' ? 'Group' : 'Faction';
    m.error = `${label} names must be non-empty and at most ${NAME_MAX} characters.`;
    input.value = existing.name;
    return;
  }
  m.editScenario((draft) => renameEntity(draft, kind, id, name));
}

/** Removes a faction (never below two) and clears a selection that belonged to it. */
export function removeFaction(m: MakerSession, id: number) {
  if (!m.scenario || m.scenario.factions.length <= 2) return;
  const owned =
    m.selectedUnit?.faction === id ||
    m.selectedGroup?.faction === id ||
    m.selectedFaction?.id === id;
  m.editScenario((s) => removeFactionFrom(s, id));
  if (owned) m.select(null);
}

/** Resizes the map to the sidebar's width × height, anchored at the northwest corner. */
export function applyResize(m: MakerSession) {
  const rules = m.catalog?.editorRules;
  const { width, height } = m;
  if (!m.scenario || !rules || !Number.isInteger(width) || !Number.isInteger(height)) return;
  if (width < rules.minDimension || height < rules.minDimension) return;
  if (width > rules.maxWidth || height > rules.maxHeight) return;
  m.edit((d) => {
    d.scenario = resizeScenario(d.scenario, width, height);
  });
  m.select(null);
  m.resizePreview = false;
}

export function changeNumber(
  m: MakerSession,
  field: 'seed' | 'timeLimit',
  input: HTMLInputElement,
) {
  const s = m.scenario;
  if (!s) return;
  const value = Number(input.value);
  const valid =
    input.value.trim() !== '' &&
    Number.isFinite(value) &&
    (field === 'seed'
      ? Number.isSafeInteger(value) && value >= 0 && value <= 0xffffffff
      : value >= 1 && value <= 3600);
  if (!valid) {
    m.error =
      field === 'seed'
        ? 'Seed must be a whole number from 0 to 4294967295.'
        : 'Time limit must be between 1 and 3600 seconds.';
    input.value = s[field] === null ? '' : String(s[field]);
    return;
  }
  if (field === 'timeLimit') m.lastTimeLimit = value;
  m.editScenario((draft) => {
    draft[field] = value;
  });
}

/** Switches between no time limit and the last numeric limit (or the catalog default). */
export function toggleNoTimeLimit(m: MakerSession, unlimited: boolean) {
  const s = m.scenario;
  if (!s || !m.catalog) return;
  if (unlimited && s.timeLimit !== null) m.lastTimeLimit = s.timeLimit;
  const fallback = m.lastTimeLimit || m.catalog.defaultTimeLimit;
  m.editScenario((draft) => {
    draft.timeLimit = unlimited ? null : fallback;
  });
}
