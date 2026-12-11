/**
 * Map Maker squad actions on the soldier selection (form, join, remove with the squads and guns
 * it empties) and the placement ghost for the soldier and squad tools. Edits run through
 * `MakerSession.edit` as single undoable steps; the scenario changes are the pure
 * `lib/squads.ts` / `lib/unit-selection.ts` helpers, and Rust validates the result.
 */
import type { PlacementGhost } from '../../lib/battlefield';
import type { EditorTool } from '../../lib/editor';
import { factionColor } from '../../lib/factions';
import { defaultFacing, squadFootprint, withSquadFormed, withSquadJoined } from '../../lib/squads';
import type { Catalog, Formation, Point, Scenario } from '../../lib/types';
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

/** The soldier and squad tools' settings: deploying faction, template and drill formation. */
export interface SquadTool {
  faction: number;
  squadTemplateId: string;
  formation: Formation | null;
}

/** What the soldier or squad tool would place under `pointer`, or `null` for other tools. */
export function placementGhost(
  scenario: Scenario,
  catalog: Catalog,
  tool: EditorTool | undefined,
  pointer: Point | null,
  { faction, squadTemplateId, formation }: SquadTool,
): PlacementGhost | null {
  if (!pointer || (tool !== 'soldier' && tool !== 'squad')) return null;
  const color = factionColor(scenario.factions, faction);
  const template = catalog.squadTemplates.find((t) => t.id === squadTemplateId);
  if (tool === 'soldier' || !template) {
    const cell = { x: Math.floor(pointer.x) + 0.5, y: Math.floor(pointer.y) + 0.5 };
    return { color, soldiers: [cell], gun: null, facingRad: null };
  }
  const facing = defaultFacing(scenario, faction, pointer);
  const fp = squadFootprint(template, pointer, facing, formation);
  return {
    color,
    soldiers: fp.members.map((x) => x.position),
    gun: fp.gun ? { position: fp.gun.position, facingRad: fp.facingRad } : null,
    facingRad: fp.facingRad,
  };
}
