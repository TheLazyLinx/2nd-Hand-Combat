/**
 * Map Maker entity placement and grouping: objective zones, soldiers, obstacles, emplaced heavy
 * MGs (schema v7, ADR 0022), and group create / delete / membership. Pure, bounds-checked
 * mutations of a draft `Scenario`; Rust revalidates placement, references and values.
 */
import type { EditorSelection } from './editor';
import type {
  Catalog,
  EmplacedWeaponPlacement,
  ObjectiveZoneShape,
  OfficerModeConfig,
  Point,
  Scenario,
  UnitPlacement,
} from './types';

/** Smallest positive integer not already in `used`. */
function nextId(used: Iterable<number>): number {
  const taken = new Set(used);
  let id = 1;
  while (taken.has(id)) id++;
  return id;
}

/**
 * The zone a click at `point` would place: a circle of `radius` m, or a square of side `2 × radius`,
 * centred on the clicked cell and kept inside the map. Also the objective tool's placement ghost.
 */
export function objectiveShapeAt(
  scenario: Scenario,
  point: Point,
  shapeKind: 'circle' | 'rect',
  radius = 8,
): ObjectiveZoneShape {
  const r = Math.max(1, Math.min(radius, Math.min(scenario.map.width, scenario.map.height) / 2));
  const cx = Math.max(r, Math.min(scenario.map.width - r, Math.floor(point.x) + 0.5));
  const cy = Math.max(r, Math.min(scenario.map.height - r, Math.floor(point.y) + 0.5));
  return shapeKind === 'circle'
    ? { kind: 'circle', center: { x: cx, y: cy }, radius: r }
    : {
        kind: 'rect',
        x: Math.max(0, Math.min(scenario.map.width - r * 2, Math.floor(cx - r))),
        y: Math.max(0, Math.min(scenario.map.height - r * 2, Math.floor(cy - r))),
        width: Math.min(scenario.map.width, Math.round(r * 2)),
        height: Math.min(scenario.map.height, Math.round(r * 2)),
      };
}

export function placeObjectiveZone(
  scenario: Scenario,
  point: Point,
  shapeKind: 'circle' | 'rect',
  radius = 8,
): number {
  const zones = scenario.objectiveZones ?? [];
  const id = nextId(zones.map((z) => z.id));
  const shape = objectiveShapeAt(scenario, point, shapeKind, radius);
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
  const id = nextId(scenario.units.map((u) => u.id));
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
  const id = nextId(scenario.groups.map((g) => g.id));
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
  for (const mount of scenario.emplacedWeapons ?? []) {
    if (mount.assignedGroup === groupId) delete mount.assignedGroup;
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

/** Starting rounds for gun `definitionId`: what its gun team template carries, else one feed. */
export function startingAmmo(catalog: Catalog, definitionId: string): number {
  const team = catalog.squadTemplates.find((t) => t.gun?.definitionId === definitionId);
  const def = catalog.emplacedWeapons.find((d) => d.id === definitionId);
  return team?.gun?.ammoRounds ?? def?.feedCapacity ?? 0;
}

/**
 * Places a gun of `definitionId` at `point`, packed, held by `faction`, with its
 * `startingAmmo` and facing the map centre. Returns its ID, or `null` for an unknown definition.
 */
export function placeEmplaced(
  scenario: Scenario,
  catalog: Catalog,
  definitionId: string,
  faction: number,
  point: Point,
): number | null {
  const def = catalog.emplacedWeapons.find((d) => d.id === definitionId);
  if (!def) return null;
  const mounts = scenario.emplacedWeapons ?? [];
  const id = nextId(mounts.map((m) => m.id));
  const position = { x: Math.floor(point.x) + 0.5, y: Math.floor(point.y) + 0.5 };
  const facingRad = Math.atan2(
    scenario.map.height / 2 - position.y,
    scenario.map.width / 2 - position.x,
  );
  const mount: EmplacedWeaponPlacement = {
    id,
    definitionId: def.id,
    position,
    facingRad: Number(facingRad.toFixed(3)),
    initialState: 'packed',
    ammoRounds: startingAmmo(catalog, def.id),
    // A packed gun has not ranged its ground; Map Maker sets this with the starting state.
    rangedIn: false,
  };
  if (scenario.factions.some((f) => f.id === faction)) mount.initialFaction = faction;
  scenario.emplacedWeapons = [...mounts, mount];
  return id;
}

/** Removes mount `id`. */
export function deleteEmplaced(scenario: Scenario, id: number): void {
  scenario.emplacedWeapons = (scenario.emplacedWeapons ?? []).filter((m) => m.id !== id);
}

/**
 * `config` without a starting commander who is not among `units` or not on the player's side, as
 * after his removal; Officer Mode then picks one itself.
 */
export function withCommanderIn(
  config: OfficerModeConfig | undefined,
  units: readonly UnitPlacement[],
): OfficerModeConfig | undefined {
  const id = config?.commanderUnitId;
  if (!config || id === undefined) return config;
  if (units.some((u) => u.id === id && u.faction === config.playerFaction)) return config;
  const rest = { ...config };
  delete rest.commanderUnitId;
  return rest;
}

/** Applies `withCommanderIn` to a draft whose soldiers changed. */
export function dropMissingCommander(scenario: Scenario): void {
  const config = withCommanderIn(scenario.officerMode, scenario.units);
  if (config) scenario.officerMode = config;
}

/** Removes the selected soldier, obstacle, patrol point, objective zone or heavy MG. */
export function removeSelectionFrom(scenario: Scenario, selection: EditorSelection): void {
  if (selection.kind === 'unit') {
    scenario.units = scenario.units.filter((u) => u.id !== selection.index);
    for (const g of scenario.groups) {
      if (g.leader === selection.index) delete g.leader;
    }
    dropMissingCommander(scenario);
  } else if (selection.kind === 'obstacle') scenario.map.obstacles.splice(selection.index, 1);
  else if (selection.kind === 'patrol') scenario.map.patrol.splice(selection.index, 1);
  else if (selection.kind === 'objective') {
    scenario.objectiveZones = (scenario.objectiveZones ?? []).filter(
      (z) => z.id !== selection.index,
    );
  } else if (selection.kind === 'emplaced') deleteEmplaced(scenario, selection.index);
}

/**
 * Removes faction `id` with its groups and soldiers; its objectives become neutral, its heavy
 * MGs unclaimed and unassigned, and an Officer Mode block that commanded it is dropped.
 */
export function removeFactionFrom(scenario: Scenario, id: number): void {
  const removedGroups = new Set(scenario.groups.filter((g) => g.faction === id).map((g) => g.id));
  scenario.factions = scenario.factions.filter((f) => f.id !== id);
  scenario.groups = scenario.groups.filter((g) => g.faction !== id);
  scenario.units = scenario.units.filter((u) => u.faction !== id);
  for (const z of scenario.objectiveZones ?? []) {
    if (z.initialOwner === id) delete z.initialOwner;
  }
  for (const m of scenario.emplacedWeapons ?? []) {
    if (m.initialFaction === id) delete m.initialFaction;
    if (m.assignedGroup !== undefined && removedGroups.has(m.assignedGroup)) delete m.assignedGroup;
  }
  const field = scenario.map.battlefield;
  if (field) field.batteries = field.batteries.filter((battery) => battery.faction !== id);
  if (scenario.officerMode?.playerFaction === id) delete scenario.officerMode;
}
