/**
 * Map Maker squad actions on the soldier selection (form, join, remove with the squads and guns
 * it empties). The placement ghosts are in `maker-ghost.ts`. Edits run through
 * `MakerSession.edit` as single undoable steps; the scenario changes are the pure
 * `lib/squads.ts` / `lib/unit-selection.ts` helpers, and Rust validates the result.
 */
import { withSquadFormed, withSquadJoined } from '../../lib/squads';
import { withUnitsRemoved } from '../../lib/unit-selection';
import * as edits from './maker-edits';
import type { MakerSession } from './maker-session.svelte';

/** Removes the multi-selection (with squads and guns it empties) or the selected entity. */
export function removeSelection(m: MakerSession) {
  const ids = m.multiUnits;
  if (ids.length > 0) {
    m.edit((d) => (d.scenario = withUnitsRemoved(d.scenario, ids)));
    m.select(null);
  } else edits.removeSelected(m);
}

/** Forms the selected soldiers into a new squad (they must share a faction). */
export function formSquad(m: MakerSession) {
  const ids = m.unitSelection;
  const s = m.scenario;
  if (!s || ids.length === 0) return;
  const formed = withSquadFormed(s, ids);
  if (!formed) {
    m.error = 'A squad can only be formed from soldiers of one faction.';
    return;
  }
  m.error = '';
  m.edit((d) => (d.scenario = formed.scenario));
}

/** Moves the selected soldiers into squad `groupId` of their own faction. */
export function joinSquad(m: MakerSession, groupId: number) {
  const s = m.scenario;
  const next = s && withSquadJoined(s, m.unitSelection, groupId);
  if (!next) {
    m.error = 'Soldiers can only join a squad of their own faction.';
    return;
  }
  m.error = '';
  m.edit((d) => (d.scenario = next));
}
