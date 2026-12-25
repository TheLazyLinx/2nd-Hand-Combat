/**
 * Pure scenario-document editing utilities for MapMaker.
 * Owns session types, cloning/fingerprinting, documents, map resizing and brush painting with
 * zero Svelte/DOM/Worker imports. Hit-testing and selection edits live in `editor-selection.ts`;
 * entity placement and grouping in `editor-entities.ts`.
 */
import { withCommanderIn } from './editor-entities';
import type {
  ArenaMap,
  Catalog,
  Formation,
  Material,
  Point,
  Scenario,
  ScenarioDocument,
  ScenarioPreset,
  Surface,
} from './types';
import { SCENARIO_SCHEMA_VERSION } from './scenario-document';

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
  | 'squad'
  | 'objective'
  | 'emplaced';

export type EditorSelection = {
  kind: 'unit' | 'obstacle' | 'patrol' | 'group' | 'faction' | 'objective' | 'emplaced';
  index: number;
};

export interface EditorSettings {
  surface: Surface;
  amount: number;
  setValue: number;
  obstacleHeight: number;
  faction: number;
  unitDefinitionId?: string;
  squadTemplateId?: string;
  /** `null` is open order. */
  squadFormation: Formation | null;
  emplacedDefinitionId?: string;
  objectiveShape: 'circle' | 'rect';
  objectiveRadius: number;
  roomMaterial: Material | 'remove' | 'none';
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

/** Undo history depth kept per session. */
export const HISTORY_LIMIT = 100;

/**
 * `session` moved one step back (`undo`) or forward (`redo`) through its history, with the
 * selection cleared; `null` when there is nothing to step to.
 */
export function stepHistory(
  session: EditorSession,
  direction: 'undo' | 'redo',
): EditorSession | null {
  const from = direction === 'undo' ? session.undo : session.redo;
  const to = direction === 'undo' ? session.redo : session.undo;
  const target = from[from.length - 1];
  if (!target) return null;
  const pushed = [...to, copy(session.document)].slice(-HISTORY_LIMIT);
  return {
    ...session,
    document: copy(target),
    undo: direction === 'undo' ? from.slice(0, -1) : pushed,
    redo: direction === 'undo' ? pushed : from.slice(0, -1),
    selection: null,
  };
}

export const BRUSH_TOOLS: readonly EditorTool[] = ['surface', 'raise', 'lower', 'set', 'smooth'];

export function isBrushTool(tool: EditorTool): boolean {
  return BRUSH_TOOLS.includes(tool);
}
export const copy = <T>(value: T): T => structuredClone(value);
export const fingerprint = (value: ScenarioDocument) => JSON.stringify(value);
/** The document differs from its saved record, or has none. */
export const isUnsaved = (session: EditorSession) =>
  fingerprint(session.document) !== session.savedSnapshot;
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
    schemaVersion: SCENARIO_SCHEMA_VERSION,
    name: preset.name,
    description: preset.description,
    scenario: copy(scenario),
  };
}

export function blankDocument(catalog: Catalog, width = 128, height = 80): ScenarioDocument {
  return {
    format: '2nd-hand-combat-scenario',
    schemaVersion: SCENARIO_SCHEMA_VERSION,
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
    ...(map.battlefield
      ? {
          battlefield: {
            rooms: map.battlefield.rooms.filter((r) => r.x + 7 <= width && r.y + 7 <= height),
            batteries: map.battlefield.batteries.filter(
              (a) => a.target.x < width && a.target.y < height,
            ),
          },
        }
      : {}),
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
  const emplacedWeapons = (scenario.emplacedWeapons ?? []).filter(
    (m) => m.position.x >= 0 && m.position.y >= 0 && m.position.x < width && m.position.y < height,
  );
  const officerMode = withCommanderIn(scenario.officerMode, units);
  return {
    ...scenario,
    map: resizeMap(scenario.map, width, height),
    groups,
    units,
    objectiveZones,
    emplacedWeapons,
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
