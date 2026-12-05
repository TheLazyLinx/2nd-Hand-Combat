/**
 * Pure scenario-document editing utilities for MapMaker.
 * Owns session types, cloning/fingerprinting, map resizing, brush painting,
 * hit-testing, and bounds-checked entity mutations with zero Svelte/DOM/Worker imports.
 */
import type {
  ArenaMap,
  Catalog,
  Point,
  Scenario,
  ScenarioDocument,
  ScenarioPreset,
  Surface,
} from './types';

export type EditorTool =
  | 'surface'
  | 'raise'
  | 'lower'
  | 'set'
  | 'smooth'
  | 'obstacle'
  | 'select'
  | 'patrol'
  | 'soldier'
  | 'objective';

export type EditorSelection = {
  kind: 'unit' | 'obstacle' | 'patrol' | 'group' | 'faction' | 'objective';
  index: number;
};

export interface EditorSettings {
  surface: Surface;
  amount: number;
  setValue: number;
  obstacleHeight: number;
  faction: number;
  unitDefinitionId?: string;
  brushRadius: number;
  terrainOverlay: boolean;
}

export interface EditorSession {
  document: ScenarioDocument;
  savedId: string | null;
  savedSnapshot: string | null;
  undo: ScenarioDocument[];
  redo: ScenarioDocument[];
  tool: EditorTool;
  selection: EditorSelection | null;
  camera: { x: number; y: number; zoom: number } | null;
  settings?: EditorSettings;
}

export const BRUSH_TOOLS: readonly EditorTool[] = ['surface', 'raise', 'lower', 'set', 'smooth'];

export function isBrushTool(tool: EditorTool): boolean {
  return BRUSH_TOOLS.includes(tool);
}
export const copy = <T>(value: T): T => structuredClone(value);
export const fingerprint = (value: ScenarioDocument) => JSON.stringify(value);
export function createSession(
  document: ScenarioDocument,
  savedId: string | null = null,
): EditorSession {
  return {
    document: copy(document),
    savedId,
    savedSnapshot: savedId ? fingerprint(document) : null,
    undo: [],
    redo: [],
    tool: 'surface',
    selection: null,
    camera: null,
  };
}
/** A portable document for a built-in scenario (or an edited copy of its scenario). */
export function presetDocument(
  preset: ScenarioPreset,
  scenario: Scenario = preset.scenario,
): ScenarioDocument {
  return {
    format: '2nd-hand-combat-scenario',
    schemaVersion: 6,
    name: preset.name,
    description: preset.description,
    scenario: copy(scenario),
  };
}

export function blankDocument(catalog: Catalog, width = 128, height = 80): ScenarioDocument {
  return {
    format: '2nd-hand-combat-scenario',
    schemaVersion: 6,
    name: 'Untitled scenario',
    description: '',
    scenario: {
      map: {
        width,
        height,
        surfaces: Array(width * height).fill('open') as Surface[],
        elevations: Array((width + 1) * (height + 1)).fill(0) as number[],
        obstacles: [],
        patrol: [],
      },
      seed: catalog.defaultSeed,
      factions: copy(catalog.defaultFactions),
      groups: [],
      units: [],
      loadouts: [],
      objectiveZones: [],
      emplacedWeapons: [],
      timeLimit: catalog.defaultTimeLimit,
    },
  };
}
export function resizeMap(map: ArenaMap, width: number, height: number): ArenaMap {
  const surfaces: Surface[] = [],
    elevations: number[] = [];
  for (let y = 0; y < height; y++)
    for (let x = 0; x < width; x++)
      surfaces.push(x < map.width && y < map.height ? map.surfaces[y * map.width + x] : 'open');
  for (let y = 0; y <= height; y++)
    for (let x = 0; x <= width; x++)
      elevations.push(
        map.elevations[Math.min(y, map.height) * (map.width + 1) + Math.min(x, map.width)],
      );
  return {
    width,
    height,
    surfaces,
    elevations,
    obstacles: map.obstacles
      .filter((o) => o.x < width && o.y < height)
      .map((o) => ({
        ...o,
        width: Math.min(o.width, width - o.x),
        height: Math.min(o.height, height - o.y),
      })),
    patrol: map.patrol.filter((p) => p.x >= 0 && p.y >= 0 && p.x < width && p.y < height),
  };
}
export function resizeScenario(scenario: Scenario, width: number, height: number): Scenario {
  const units = scenario.units.filter(
    (u) => u.position.x >= 0 && u.position.y >= 0 && u.position.x < width && u.position.y < height,
  );
  const surviving = new Set(units.map((u) => u.id));
  const groups = scenario.groups.map((g) => {
    if (g.leader === undefined || surviving.has(g.leader)) return g;
    const rest = { ...g };
    delete rest.leader;
    return rest;
  });
  const objectiveZones = (scenario.objectiveZones ?? []).filter((z) => {
    if (z.shape.kind === 'circle') {
      return (
        z.shape.center.x >= 0 &&
        z.shape.center.y >= 0 &&
        z.shape.center.x <= width &&
        z.shape.center.y <= height
      );
    }
    return (
      z.shape.x >= 0 &&
      z.shape.y >= 0 &&
      z.shape.x + z.shape.width <= width &&
      z.shape.y + z.shape.height <= height
    );
  });
  let officerMode = scenario.officerMode;
  if (
    officerMode &&
    officerMode.commanderUnitId !== undefined &&
    !surviving.has(officerMode.commanderUnitId)
  ) {
    const rest = { ...officerMode };
    delete rest.commanderUnitId;
    officerMode = rest;
  }
  return {
    ...scenario,
    map: resizeMap(scenario.map, width, height),
    groups,
    units,
    objectiveZones,
    ...(officerMode !== undefined ? { officerMode } : {}),
  };
}
export function paint(
  map: ArenaMap,
  tool: EditorTool,
  point: Point,
  surface: Surface,
  amount: number,
  setValue: number,
  minElevation: number,
  maxElevation: number,
) {
  const x = Math.max(0, Math.min(map.width - 1, Math.floor(point.x))),
    y = Math.max(0, Math.min(map.height - 1, Math.floor(point.y)));
  if (tool === 'surface') {
    map.surfaces[y * map.width + x] = surface;
    return;
  }
  const vx = Math.max(0, Math.min(map.width, Math.round(point.x))),
    vy = Math.max(0, Math.min(map.height, Math.round(point.y))),
    index = vy * (map.width + 1) + vx;
  let value = map.elevations[index];
  if (tool === 'raise') value += amount;
  if (tool === 'lower') value -= amount;
  if (tool === 'set') value = setValue;
  if (tool === 'smooth') {
    const neighbors: number[] = [];
    for (const [dx, dy] of [
      [-1, 0],
      [1, 0],
      [0, -1],
      [0, 1],
    ]) {
      const nx = vx + dx,
        ny = vy + dy;
      if (nx >= 0 && nx <= map.width && ny >= 0 && ny <= map.height)
        neighbors.push(map.elevations[ny * (map.width + 1) + nx]);
    }
    if (neighbors.length) value = neighbors.reduce((a, b) => a + b, 0) / neighbors.length;
  }
  map.elevations[index] = Math.max(minElevation, Math.min(maxElevation, value));
}

export function applyBrushStroke(
  map: ArenaMap,
  tool: EditorTool,
  point: Point,
  settings: Pick<EditorSettings, 'surface' | 'amount' | 'setValue' | 'brushRadius'>,
  catalog: Catalog,
  visited: Set<string>,
): boolean {
  const { surface, amount, setValue, brushRadius } = settings;
  if (
    !Number.isInteger(brushRadius) ||
    brushRadius < 0 ||
    brushRadius > 5 ||
    !Number.isFinite(amount) ||
    amount <= 0 ||
    !Number.isFinite(setValue)
  ) {
    return false;
  }
  for (let dy = -brushRadius; dy <= brushRadius; dy++) {
    for (let dx = -brushRadius; dx <= brushRadius; dx++) {
      const p = { x: point.x + dx, y: point.y + dy };
      if (p.x < 0 || p.y < 0 || p.x >= map.width || p.y >= map.height) continue;
      const key =
        tool === 'surface'
          ? `${Math.floor(p.x)},${Math.floor(p.y)}`
          : `${Math.round(p.x)},${Math.round(p.y)}`;
      if (visited.has(key)) continue;
      visited.add(key);
      paint(
        map,
        tool,
        p,
        surface,
        amount,
        setValue,
        catalog.editorRules.minElevation,
        catalog.editorRules.maxElevation,
      );
    }
  }
  return true;
}

export function pickSelection(scenario: Scenario, point: Point): EditorSelection | null {
  const unit = scenario.units.find(
    (u) => Math.hypot(u.position.x - point.x, u.position.y - point.y) < 0.7,
  );
  if (unit) return { kind: 'unit', index: unit.id };
  const patrol = scenario.map.patrol.findIndex(
    (p) => Math.hypot(p.x - point.x, p.y - point.y) < 0.5,
  );
  if (patrol >= 0) return { kind: 'patrol', index: patrol };
  const obstacle = scenario.map.obstacles.findIndex(
    (o) => point.x >= o.x && point.x < o.x + o.width && point.y >= o.y && point.y < o.y + o.height,
  );
  if (obstacle >= 0) return { kind: 'obstacle', index: obstacle };
  const objective = (scenario.objectiveZones ?? []).find((z) =>
    z.shape.kind === 'circle'
      ? Math.hypot(z.shape.center.x - point.x, z.shape.center.y - point.y) <= z.shape.radius
      : point.x >= z.shape.x &&
        point.x <= z.shape.x + z.shape.width &&
        point.y >= z.shape.y &&
        point.y <= z.shape.y + z.shape.height,
  );
  return objective ? { kind: 'objective', index: objective.id } : null;
}

export function placeObjectiveZone(
  scenario: Scenario,
  point: Point,
  shapeKind: 'circle' | 'rect',
  radius = 8,
): number {
  const zones = scenario.objectiveZones ?? [];
  const used = new Set(zones.map((z) => z.id));
  let id = 1;
  while (used.has(id)) id++;
  const r = Math.max(1, Math.min(radius, Math.min(scenario.map.width, scenario.map.height) / 2));
  const cx = Math.max(r, Math.min(scenario.map.width - r, Math.floor(point.x) + 0.5));
  const cy = Math.max(r, Math.min(scenario.map.height - r, Math.floor(point.y) + 0.5));
  const shape =
    shapeKind === 'circle'
      ? ({ kind: 'circle', center: { x: cx, y: cy }, radius: r } as const)
      : ({
          kind: 'rect',
          x: Math.max(0, Math.min(scenario.map.width - r * 2, Math.floor(cx - r))),
          y: Math.max(0, Math.min(scenario.map.height - r * 2, Math.floor(cy - r))),
          width: Math.min(scenario.map.width, Math.round(r * 2)),
          height: Math.min(scenario.map.height, Math.round(r * 2)),
        } as const);
  zones.push({
    id,
    name: `Objective ${id}`,
    shape,
    holdSeconds: 20,
  });
  scenario.objectiveZones = zones;
  return id;
}

export function placeSoldier(
  scenario: Scenario,
  faction: number,
  point: Point,
  catalog: Catalog,
  definitionId: string = catalog.units[0].id,
): number | null {
  if (
    !scenario.factions.some((f) => f.id === faction) ||
    scenario.units.filter((u) => u.faction === faction).length >= catalog.maxPerFaction
  ) {
    return null;
  }
  const resolvedDef = catalog.units.some((u) => u.id === definitionId)
    ? definitionId
    : catalog.units[0].id;
  const ids = new Set(scenario.units.map((u) => u.id));
  let id = 1;
  while (ids.has(id)) id++;
  scenario.units.push({
    id,
    faction,
    definitionId: resolvedDef,
    position: { x: Math.floor(point.x) + 0.5, y: Math.floor(point.y) + 0.5 },
    doctrine: {},
  });
  return id;
}

export function addGroup(scenario: Scenario, faction: number, parent?: number): number {
  const used = new Set(scenario.groups.map((g) => g.id));
  let id = 1;
  while (used.has(id)) id++;
  const sameFactionCount = scenario.groups.filter((g) => g.faction === faction).length;
  scenario.groups.push({
    id,
    name: `Group ${sameFactionCount + 1}`,
    faction,
    ...(parent !== undefined ? { parent } : {}),
    doctrine: {},
  });
  return id;
}

export function deleteGroup(scenario: Scenario, groupId: number): void {
  const target = scenario.groups.find((g) => g.id === groupId);
  if (!target) return;
  scenario.groups = scenario.groups
    .filter((g) => g.id !== groupId)
    .map((g) => {
      if (g.parent !== groupId) return g;
      const next = { ...g };
      if (target.parent !== undefined) next.parent = target.parent;
      else delete next.parent;
      return next;
    });
  for (const unit of scenario.units) {
    if (unit.group === groupId) delete unit.group;
  }
}

export function assignUnitGroup(scenario: Scenario, unitId: number, groupId?: number): void {
  const unit = scenario.units.find((u) => u.id === unitId);
  if (!unit) return;
  const previousGroup = unit.group;
  if (previousGroup === groupId) return;
  if (previousGroup !== undefined) {
    const oldGroup = scenario.groups.find((g) => g.id === previousGroup);
    if (oldGroup?.leader === unitId) delete oldGroup.leader;
  }
  if (groupId !== undefined) unit.group = groupId;
  else delete unit.group;
}

export function placeObstacle(
  scenario: Scenario,
  start: Point,
  end: Point,
  heightMetres: number,
): number {
  const x1 = Math.floor(Math.min(start.x, end.x));
  const y1 = Math.floor(Math.min(start.y, end.y));
  const x2 = Math.floor(Math.max(start.x, end.x));
  const y2 = Math.floor(Math.max(start.y, end.y));
  scenario.map.obstacles.push({
    x: x1,
    y: y1,
    width: x2 - x1 + 1,
    height: y2 - y1 + 1,
    heightMetres,
  });
  return scenario.map.obstacles.length - 1;
}

export function dragSelection(scenario: Scenario, selection: EditorSelection, point: Point): void {
  const snapped = { x: Math.floor(point.x) + 0.5, y: Math.floor(point.y) + 0.5 };
  if (selection.kind === 'unit') {
    const unit = scenario.units.find((u) => u.id === selection.index);
    if (unit) unit.position = snapped;
  } else if (selection.kind === 'patrol') {
    scenario.map.patrol[selection.index] = snapped;
  } else if (selection.kind === 'obstacle') {
    const obstacle = scenario.map.obstacles[selection.index];
    if (obstacle) {
      obstacle.x = Math.max(0, Math.min(scenario.map.width - obstacle.width, Math.floor(point.x)));
      obstacle.y = Math.max(
        0,
        Math.min(scenario.map.height - obstacle.height, Math.floor(point.y)),
      );
    }
  } else if (selection.kind === 'objective') {
    const zone = (scenario.objectiveZones ?? []).find((z) => z.id === selection.index);
    if (zone) {
      if (zone.shape.kind === 'circle') {
        zone.shape.center.x = Math.max(
          zone.shape.radius,
          Math.min(scenario.map.width - zone.shape.radius, snapped.x),
        );
        zone.shape.center.y = Math.max(
          zone.shape.radius,
          Math.min(scenario.map.height - zone.shape.radius, snapped.y),
        );
      } else {
        zone.shape.x = Math.max(
          0,
          Math.min(
            scenario.map.width - zone.shape.width,
            Math.floor(point.x - zone.shape.width / 2),
          ),
        );
        zone.shape.y = Math.max(
          0,
          Math.min(
            scenario.map.height - zone.shape.height,
            Math.floor(point.y - zone.shape.height / 2),
          ),
        );
      }
    }
  }
}

export function moveSelectedAxis(
  scenario: Scenario,
  selection: EditorSelection,
  axis: 'x' | 'y',
  value: number,
): boolean {
  if (!Number.isFinite(value)) return false;
  const limit = axis === 'x' ? scenario.map.width : scenario.map.height;
  if (value < 0 || value >= limit) return false;
  if (selection.kind === 'unit') {
    const unit = scenario.units.find((u) => u.id === selection.index);
    if (!unit) return false;
    unit.position[axis] = value;
    return true;
  }
  if (selection.kind === 'patrol') {
    const point = scenario.map.patrol[selection.index];
    if (!point) return false;
    point[axis] = value;
    return true;
  }
  if (selection.kind === 'objective') {
    const zone = (scenario.objectiveZones ?? []).find((z) => z.id === selection.index);
    if (!zone) return false;
    if (zone.shape.kind === 'circle') {
      zone.shape.center[axis] = value;
    } else {
      const size = axis === 'x' ? zone.shape.width : zone.shape.height;
      if (value + size > limit) return false;
      zone.shape[axis] = value;
    }
    return true;
  }
  if (selection.kind !== 'obstacle') return false;
  const obstacle = scenario.map.obstacles[selection.index];
  if (!obstacle) return false;
  const size = axis === 'x' ? obstacle.width : obstacle.height;
  if (!Number.isInteger(value) || value + size > limit) return false;
  obstacle[axis] = value;
  return true;
}

export function resizeObstacleAxis(
  scenario: Scenario,
  index: number,
  axis: 'width' | 'height',
  value: number,
): boolean {
  const obstacle = scenario.map.obstacles[index];
  if (!obstacle || !Number.isInteger(value) || value < 1) return false;
  const limit =
    axis === 'width' ? scenario.map.width - obstacle.x : scenario.map.height - obstacle.y;
  if (value > limit) return false;
  obstacle[axis] = value;
  return true;
}
