/**
 * Map Maker canvas gestures: brush strokes (interpolated along the drag), select/drag, obstacle
 * rectangles, patrol points, soldier / objective / heavy MG placement, standing-plan step
 * recording, and the keyboard "Apply at coordinates" equivalent. A gesture edits the session's
 * document in place and ends with one `commit`, so a whole stroke is a single undo step.
 * Recording a standing plan for the selected group takes priority over the active tool.
 */
import { applyBrushStroke, copy, isBrushTool } from '../../lib/editor';
import {
  placeEmplaced,
  placeObjectiveZone,
  placeObstacle,
  placeSoldier,
} from '../../lib/editor-entities';
import { dragSelection, pickSelection } from '../../lib/editor-selection';
import {
  appendStep,
  EMPTY_PLAN,
  ENGINE_MAX_BRANCHES,
  ENGINE_MAX_STEPS,
  payloadForTool,
  type ArmedOrderTool,
  type PlanSlot,
} from '../../lib/order-plan';
import type { Point, Scenario, ScenarioDocument, Surface } from '../../lib/types';
import type { MakerSession } from './maker-session.svelte';

/** Toolbar choices a gesture reads when it starts. */
export interface GestureTools {
  surface: Surface;
  amount: number;
  setValue: number;
  brushRadius: number;
  obstacleHeight: number;
  faction: number;
  unitDefinitionId: string;
  objectiveShape: 'circle' | 'rect';
  objectiveRadius: number;
  emplacedDefinitionId: string;
  planRecording: PlanSlot | null;
  planTool: ArmedOrderTool;
}

/** Beaten-zone radius for standing-plan steps, matching the Officer Mode default. */
const STANDING_BEATEN_RADIUS_M = 8;

export class MakerGestures {
  private before: ScenarioDocument | null = null;
  private start: Point | null = null;
  private last: Point | null = null;
  private visited = new Set<string>();

  constructor(
    private readonly m: MakerSession,
    private readonly tools: () => GestureTools,
  ) {}

  begin(point: Point) {
    const session = this.m.session;
    const catalog = this.m.catalog;
    if (!session || !catalog) return;
    const tools = this.tools();
    this.before = copy(session.document);
    session.document = copy(session.document);
    const current = session.document.scenario;
    this.start = point;
    this.last = point;
    this.visited = new Set();
    const recordingGroup = session.selection?.kind === 'group' ? session.selection.index : null;
    if (tools.planRecording !== null && recordingGroup !== null) {
      recordPlanStep(current, recordingGroup, tools.planRecording, tools.planTool, point);
    } else if (isBrushTool(session.tool)) {
      this.brush(point);
    } else if (session.tool === 'select') {
      this.m.update({ selection: pickSelection(current, point) });
    } else if (session.tool === 'patrol') {
      current.map.patrol.push({ x: Math.floor(point.x) + 0.5, y: Math.floor(point.y) + 0.5 });
      session.selection = { kind: 'patrol', index: current.map.patrol.length - 1 };
    } else if (session.tool === 'soldier') {
      const definition = tools.unitDefinitionId || catalog.units[0].id;
      const id = placeSoldier(current, tools.faction, point, catalog, definition);
      if (id !== null) session.selection = { kind: 'unit', index: id };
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
    if (!this.before || !this.m.session || !isBrushTool(this.m.session.tool)) return;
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

  end(point: Point) {
    const session = this.m.session;
    if (!this.before || !this.start || !session) return;
    const current = session.document.scenario;
    if (session.tool === 'obstacle') {
      const index = placeObstacle(current, this.start, point, this.tools().obstacleHeight);
      session.selection = { kind: 'obstacle', index };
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
