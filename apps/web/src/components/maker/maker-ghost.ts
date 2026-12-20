/**
 * Map Maker's placement preview: the ghost of what the soldier, squad, heavy MG or objective tool
 * would place under the pointer, and the short "Click to place" label that follows the pointer
 * while one of the placing tools is armed. Pure presentation: placement itself is done by
 * `MakerGestures`, and Rust validates the result.
 */
import type { PlacementGhost } from '../../lib/battlefield';
import type { EditorTool } from '../../lib/editor';
import { objectiveShapeAt } from '../../lib/editor-entities';
import { factionColor } from '../../lib/factions';
import { formatWhole } from '../../lib/format';
import { defaultFacing, squadFootprint } from '../../lib/squads';
import type { Catalog, Formation, Point, Scenario } from '../../lib/types';

/** The placing tools' settings that change what would be placed. */
export interface PlacementTools {
  faction: number;
  unitDefinitionId: string;
  squadTemplateId: string;
  formation: Formation | null;
  emplacedDefinitionId: string;
  objectiveShape: 'circle' | 'rect';
  objectiveRadius: number;
}

const cellCentre = (p: Point): Point => ({ x: Math.floor(p.x) + 0.5, y: Math.floor(p.y) + 0.5 });

/** What `tool` would place under `pointer`, or `null` for a tool that places nothing. */
export function placementGhost(
  scenario: Scenario,
  catalog: Catalog,
  tool: EditorTool | undefined,
  pointer: Point | null,
  t: PlacementTools,
): PlacementGhost | null {
  if (!pointer) return null;
  const color = factionColor(scenario.factions, t.faction);
  if (tool === 'objective') {
    const zone = objectiveShapeAt(scenario, pointer, t.objectiveShape, t.objectiveRadius);
    return { color, soldiers: [], gun: null, facingRad: null, zone };
  }
  if (tool === 'emplaced') {
    // Faces the map's centre, as `placeEmplaced` sets it.
    const position = cellCentre(pointer);
    const facingRad = Math.atan2(
      scenario.map.height / 2 - position.y,
      scenario.map.width / 2 - position.x,
    );
    return { color, soldiers: [], gun: { position, facingRad }, facingRad: null };
  }
  if (tool !== 'soldier' && tool !== 'squad') return null;
  const template = catalog.squadTemplates.find((x) => x.id === t.squadTemplateId);
  if (tool === 'soldier' || !template) {
    return { color, soldiers: [cellCentre(pointer)], gun: null, facingRad: null };
  }
  const facing = defaultFacing(scenario, t.faction, pointer);
  const fp = squadFootprint(template, pointer, facing, t.formation);
  return {
    color,
    soldiers: fp.members.map((x) => x.position),
    gun: fp.gun ? { position: fp.gun.position, facingRad: fp.facingRad } : null,
    facingRad: fp.facingRad,
  };
}

/** The label beside the pointer for a placing tool, e.g. "Click to place · MG 08"; else `null`. */
export function placementHint(
  catalog: Catalog,
  tool: EditorTool | undefined,
  t: PlacementTools,
): string | null {
  const named = (list: { id: string; name: string }[], id: string) =>
    list.find((x) => x.id === id)?.name ?? list[0]?.name ?? '';
  switch (tool) {
    case 'soldier':
      return `Click to place · ${named(catalog.units, t.unitDefinitionId)}`;
    case 'squad':
      return `Click to place · ${named(catalog.squadTemplates, t.squadTemplateId)}`;
    case 'emplaced':
      return `Click to place · ${named(catalog.emplacedWeapons, t.emplacedDefinitionId)}`;
    case 'objective':
      return t.objectiveShape === 'circle'
        ? `Click to place · circle, radius ${formatWhole(t.objectiveRadius)} m`
        : `Click to place · square, ${formatWhole(t.objectiveRadius * 2)} m a side`;
    case 'patrol':
      return 'Click to add a patrol point';
    default:
      return null;
  }
}
