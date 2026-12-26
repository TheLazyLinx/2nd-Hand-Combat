/**
 * Map Maker canvas gestures: brush strokes (interpolated along the drag), select/drag (Shift/Ctrl
 * adds soldiers to a multi-selection, a drag from empty ground box-selects soldiers, and a
 * multi-selection drags together, whole metres at a time), obstacle rectangles, patrol points,
 * soldier / squad template / objective / heavy MG placement, standing-plan step recording, and
 * the keyboard "Apply at coordinates" equivalent. A gesture edits the session's document in
 * place and ends with one `commit`, so a whole stroke is a single undo step; an interrupted one
 * puts the document and selection back. Recording a standing plan for the selected group replaces
 * the active tool for the whole gesture.
 */
import { applyBrushStroke, copy, isBrushTool, type EditorSelection } from '../../lib/editor';
import {
  placeEmplaced,
  placeObjectiveZone,
  placeObstacle,
  placeSoldier,
} from '../../lib/editor-entities';
import { dragSelection, pickSelection } from '../../lib/editor-selection';
import type { PointerModifiers } from '../../lib/battlefield';
import { defaultFacing, withSquad } from '../../lib/squads';
import { boxSelection, clickSelection, unitsInBox, withUnitsMoved } from '../../lib/unit-selection';
import {
  appendStep,
  EMPTY_PLAN,
  ENGINE_MAX_BRANCHES,
  ENGINE_MAX_STEPS,
  payloadForTool,
  type ArmedOrderTool,
  type PlanSlot,
} from '../../lib/order-plan';
import type { Formation, Point, Scenario, ScenarioDocument, Surface } from '../../lib/types';
import type { MakerSession } from './maker-session.svelte';

/** Toolbar choices a gesture reads when it starts. */
export interface GestureTools {
  surface: Surface;
  amount: number;
  setValue: number;
  brushRadius: number;
  roomMaterial: import('../../lib/types').Material | 'remove' | 'none';
  obstacleHeight: number;
  faction: number;
  unitDefinitionId: string;
  objectiveShape: 'circle' | 'rect';
  objectiveRadius: number;
  emplacedDefinitionId: string;
  squadTemplateId: string;
  squadFormation: Formation | null;
  planRecording: PlanSlot | null;
  planTool: ArmedOrderTool;
}

/** Beaten-zone radius for standing-plan steps, matching the Officer Mode default. */
const STANDING_BEATEN_RADIUS_M = 8;

export class MakerGestures {
  private before: ScenarioDocument | null = null;
  /** The selection when the gesture began, for `cancel`. */
  private selected: { entity: EditorSelection | null; units: number[] } = {
    entity: null,
    units: [],
  };
  private start: Point | null = null;
  private last: Point | null = null;
  private visited = new Set<string>();
  /** This gesture records a plan step, so its drag and release leave the armed tool out. */
  private recording = false;
  /** What a select-tool drag does: move the multi-selection, or box-select from empty ground. */
  private selectDrag: { kind: 'move'; ids: number[] } | { kind: 'box'; additive: boolean } | null =
    null;

  constructor(
    private readonly m: MakerSession,
    private readonly tools: () => GestureTools,
  ) {}

  begin(point: Point, modifiers: PointerModifiers = { additive: false }) {
    const session = this.m.session;
    const catalog = this.m.catalog;
    if (!session || !catalog) return;
    const tools = this.tools();
    this.before = copy(session.document);
    this.selected = { entity: session.selection, units: this.m.multiUnits };
    session.document = copy(session.document);
    const current = session.document.scenario;
    this.start = point;
    this.last = point;
    this.visited = new Set();
    const recordingGroup = session.selection?.kind === 'group' ? session.selection.index : null;
    this.recording = tools.planRecording !== null && recordingGroup !== null;
    if (tools.planRecording !== null && recordingGroup !== null) {
      recordPlanStep(current, recordingGroup, tools.planRecording, tools.planTool, point);
    } else if (isBrushTool(session.tool)) {
      this.brush(point);
    } else if (session.tool === 'select') {
      this.beginSelect(current, point, modifiers);
    } else if (session.tool === 'patrol') {
      current.map.patrol.push({ x: Math.floor(point.x) + 0.5, y: Math.floor(point.y) + 0.5 });
      session.selection = { kind: 'patrol', index: current.map.patrol.length - 1 };
    } else if (session.tool === 'soldier') {
      const definition = tools.unitDefinitionId || catalog.units[0].id;
      const id = placeSoldier(current, tools.faction, point, catalog, definition);
      if (id !== null) session.selection = { kind: 'unit', index: id };
    } else if (session.tool === 'squad') {
      const template = catalog.squadTemplates.find((t) => t.id === tools.squadTemplateId);
      if (template) {
        const facing = defaultFacing(current, tools.faction, point);
        const placed = withSquad(
          current,
          template,
          tools.faction,
          point,
          facing,
          tools.squadFormation,
        );
        session.document.scenario = placed.scenario;
        session.selection = null;
        this.m.multiUnits = placed.unitIds;
      }
    } else if (session.tool === 'objective') {
      const id = placeObjectiveZone(current, point, tools.objectiveShape, tools.objectiveRadius);
      session.selection = { kind: 'objective', index: id };
    } else if (session.tool === 'emplaced') {
      const def = tools.emplacedDefinitionId || catalog.emplacedWeapons[0]?.id;
      const id = def ? placeEmplaced(current, catalog, def, tools.faction, point) : null;
      if (id !== null) session.selection = { kind: 'emplaced', index: id };
    }
    if (this.m.session) this.m.session = { ...this.m.session };
  }

  move(point: Point) {
    if (this.selectDrag?.kind === 'box' && this.start) {
      this.m.selectionBox = { a: this.start, b: point };
      return;
    }
    if (!this.before || !this.m.session || this.recording) return;
    if (!isBrushTool(this.m.session.tool)) return;
    const from = this.last ?? point;
    const steps = Math.max(1, Math.ceil(Math.hypot(point.x - from.x, point.y - from.y) * 2));
    for (let i = 1; i <= steps; i++) {
      this.brush({
        x: from.x + ((point.x - from.x) * i) / steps,
        y: from.y + ((point.y - from.y) * i) / steps,
      });
    }
    this.last = point;
  }

  end(point: Point, modifiers: PointerModifiers = { additive: false }) {
    const session = this.m.session;
    if (!this.before || !this.start || !session) return;
    const current = session.document.scenario;
    const drag = this.selectDrag;
    this.selectDrag = null;
    this.m.selectionBox = null;
    const moved = Math.hypot(point.x - this.start.x, point.y - this.start.y) > 0.1;
    if (this.recording) {
      // The step was added on the press.
    } else if (session.tool === 'obstacle') {
      const material = this.tools().roomMaterial;
      if (material === 'none') {
        const index = placeObstacle(current, this.start, point, this.tools().obstacleHeight);
        session.selection = { kind: 'obstacle', index };
      } else {
        const { map } = current;
        const x = Math.floor(this.start.x),
          y = Math.floor(this.start.y);
        if (material === 'remove') {
          if (map.battlefield)
            map.battlefield.rooms = map.battlefield.rooms.filter(
              (r) => x < r.x || y < r.y || x >= r.x + 7 || y >= r.y + 7,
            );
        } else if (x + 7 <= map.width && y + 7 <= map.height) {
          const field = (map.battlefield ??= { rooms: [], batteries: [] });
          if (!field.rooms.some((r) => Math.abs(x - r.x) < 7 && Math.abs(y - r.y) < 7))
            field.rooms.push({ x, y, material });
        }
        session.selection = null;
      }
    } else if (drag?.kind === 'box') {
      const boxed = moved ? unitsInBox(current.units, this.start, point) : [];
      const ids = boxSelection(this.m.unitSelection, boxed, modifiers);
      this.m.selectUnits(ids);
    } else if (drag?.kind === 'move') {
      const dx = Math.round(point.x - this.start.x);
      const dy = Math.round(point.y - this.start.y);
      if (dx !== 0 || dy !== 0) {
        session.document.scenario = withUnitsMoved(current, drag.ids, dx, dy);
      }
    } else if (
      session.tool === 'select' &&
      session.selection &&
      Math.hypot(point.x - this.start.x, point.y - this.start.y) > 0.1
    ) {
      dragSelection(current, session.selection, point);
    }
    const before = this.before;
    this.before = null;
    this.start = null;
    this.m.commit(before);
  }

  /** The gesture was interrupted: takes back everything it did, leaving no undo step. */
  cancel() {
    if (!this.before) return;
    this.m.multiUnits = this.selected.units;
    this.m.selectionBox = null;
    this.m.update({ document: this.before, selection: this.selected.entity });
    this.selectDrag = null;
    this.before = null;
    this.start = null;
  }

  /**
   * Select-tool press: Shift/Ctrl toggles a soldier in the multi-selection; a press on a soldier
   * of the multi-selection drags it as a whole; empty ground starts a box; anything else selects
   * the entity under the pointer.
   */
  private beginSelect(current: Scenario, point: Point, modifiers: PointerModifiers) {
    const hit = pickSelection(current, point);
    const unit = hit?.kind === 'unit' ? hit.index : null;
    const chosen = this.m.unitSelection;
    if (unit !== null && (modifiers.additive || (chosen.length > 1 && chosen.includes(unit)))) {
      const ids = modifiers.additive ? clickSelection(chosen, unit, modifiers) : chosen;
      this.m.selectUnits(ids);
      if (ids.length > 1 && ids.includes(unit)) this.selectDrag = { kind: 'move', ids };
      return;
    }
    if (hit === null) {
      this.selectDrag = { kind: 'box', additive: modifiers.additive };
      if (!modifiers.additive) this.m.select(null);
      return;
    }
    this.m.select(hit);
  }

  /** A click at the centre of cell (`column`, `row`), when it lies on the map. */
  applyAt(column: number, row: number) {
    const s = this.m.scenario;
    if (!s || !Number.isInteger(column) || !Number.isInteger(row)) return;
    if (column < 0 || row < 0 || column >= s.map.width || row >= s.map.height) return;
    const point = { x: column + 0.5, y: row + 0.5 };
    this.begin(point);
    this.end(point);
  }

  private brush(point: Point) {
    const session = this.m.session;
    const catalog = this.m.catalog;
    if (!session || !catalog) return;
    const { surface, amount, setValue, brushRadius } = this.tools();
    const nextDoc = copy(session.document);
    const applied = applyBrushStroke(
      nextDoc.scenario.map,
      session.tool,
      point,
      { surface, amount, setValue, brushRadius },
      catalog,
      this.visited,
    );
    if (!applied) return;
    this.m.session = { ...session, document: nextDoc };
  }
}

/** Appends a `tool` step at `point` to group `groupId`'s standing plan `slot`. */
function recordPlanStep(
  scenario: Scenario,
  groupId: number,
  slot: PlanSlot,
  tool: ArmedOrderTool,
  point: Point,
) {
  const group = scenario.groups.find((g) => g.id === groupId);
  const pt = { x: Number(point.x.toFixed(2)), y: Number(point.y.toFixed(2)) };
  const payload = payloadForTool(tool, pt, {
    moveRoute: 'doctrine',
    beatenRadius: STANDING_BEATEN_RADIUS_M,
  });
  if (!group || !payload) return;
  const plan = appendStep(group.standingPlan ?? EMPTY_PLAN, slot, payload, {
    steps: ENGINE_MAX_STEPS,
    branches: ENGINE_MAX_BRANCHES,
  });
  group.standingPlan = { steps: plan.steps, contingencies: plan.contingencies };
}
