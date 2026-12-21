/**
 * Map Maker's tool settings: what the brush paints, what the placing tools put down, the
 * coordinate entry, the terrain overlay and the inspected cell. One reactive object shared by the
 * tool palette, the gestures and the placement ghost, and saved on the session so a return from a
 * test battle restores it.
 */
import type { EditorSettings } from '../../lib/editor';
import type { ArmedOrderTool, PlanSlot } from '../../lib/order-plan';
import type { Catalog, Formation, Surface } from '../../lib/types';
import type { PlacementTools } from './maker-ghost';
import type { GestureTools } from './maker-gestures';

export class MakerTools {
  surface = $state<Surface>('open');
  amount = $state(0.5);
  setValue = $state(0);
  roomMaterial = $state<import('../../lib/types').Material | 'remove' | 'none'>('none');
  obstacleHeight = $state(0.9);
  faction = $state(0);
  unitDefinitionId = $state('');
  objectiveShape = $state<'circle' | 'rect'>('circle');
  objectiveRadius = $state(8);
  emplacedDefinitionId = $state('');
  squadTemplateId = $state('');
  /** Drill formation for the squad tool; `null` is open order. */
  squadFormation = $state<Formation | null>(null);
  brushRadius = $state(0);
  terrainOverlay = $state(true);
  /** The coordinate entry's cell. */
  x = $state(0);
  y = $state(0);
  /** The cell the terrain readout describes: the one under the pointer, or typed in. */
  inspectX = $state(0);
  inspectY = $state(0);

  /** The settings that change what a placing tool puts down. */
  get placement(): PlacementTools {
    return {
      faction: this.faction,
      unitDefinitionId: this.unitDefinitionId,
      squadTemplateId: this.squadTemplateId,
      formation: this.squadFormation,
      emplacedDefinitionId: this.emplacedDefinitionId,
      objectiveShape: this.objectiveShape,
      objectiveRadius: this.objectiveRadius,
    };
  }

  /** What a gesture reads when it starts, with the standing-plan recording state. */
  gestureTools(planRecording: PlanSlot | null, planTool: ArmedOrderTool): GestureTools {
    return {
      surface: this.surface,
      amount: this.amount,
      setValue: this.setValue,
      brushRadius: this.brushRadius,
      roomMaterial: this.roomMaterial,
      obstacleHeight: this.obstacleHeight,
      faction: this.faction,
      unitDefinitionId: this.unitDefinitionId,
      objectiveShape: this.objectiveShape,
      objectiveRadius: this.objectiveRadius,
      emplacedDefinitionId: this.emplacedDefinitionId,
      squadTemplateId: this.squadTemplateId,
      squadFormation: this.squadFormation,
      planRecording,
      planTool,
    };
  }

  /** What the session keeps across a test battle. */
  get saved(): EditorSettings {
    return {
      surface: this.surface,
      amount: this.amount,
      setValue: this.setValue,
      obstacleHeight: this.obstacleHeight,
      faction: this.faction,
      unitDefinitionId: this.unitDefinitionId,
      squadTemplateId: this.squadTemplateId,
      squadFormation: this.squadFormation,
      emplacedDefinitionId: this.emplacedDefinitionId,
      objectiveShape: this.objectiveShape,
      objectiveRadius: this.objectiveRadius,
      roomMaterial: this.roomMaterial,
      brushRadius: this.brushRadius,
      terrainOverlay: this.terrainOverlay,
    };
  }

  restore(saved: EditorSettings | undefined) {
    if (!saved) return;
    this.surface = saved.surface;
    this.amount = saved.amount;
    this.setValue = saved.setValue;
    this.obstacleHeight = saved.obstacleHeight;
    this.faction = saved.faction;
    this.squadFormation = saved.squadFormation;
    this.objectiveShape = saved.objectiveShape;
    this.objectiveRadius = saved.objectiveRadius;
    this.roomMaterial = saved.roomMaterial;
    this.brushRadius = saved.brushRadius;
    this.terrainOverlay = saved.terrainOverlay;
    if (saved.unitDefinitionId) this.unitDefinitionId = saved.unitDefinitionId;
    if (saved.squadTemplateId) this.squadTemplateId = saved.squadTemplateId;
    if (saved.emplacedDefinitionId) this.emplacedDefinitionId = saved.emplacedDefinitionId;
  }

  /** Points the soldier and squad tools at entries the catalog has. */
  fitCatalog(catalog: Catalog) {
    if (!catalog.units.some((u) => u.id === this.unitDefinitionId)) {
      this.unitDefinitionId = catalog.units[0]?.id ?? '';
    }
    if (!catalog.squadTemplates.some((t) => t.id === this.squadTemplateId)) {
      this.squadTemplateId = catalog.squadTemplates[0]?.id ?? '';
    }
  }
}
