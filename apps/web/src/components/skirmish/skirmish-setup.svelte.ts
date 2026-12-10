/**
 * Skirmish setup controller (Svelte 5 runes): the setup scenario and its source (built-in map,
 * built-in scenario, saved record or Map Maker document), soldier selection and placement,
 * per-soldier edits, time limit, fog-of-war viewer, and terrain inspection coordinates. Starts
 * and resets battles through the shared `LiveBattle`; scenario edits use the pure
 * `lib/skirmish-setup.ts` helpers, and Rust validates placements, saved records and starts.
 * Invariant: async results apply only within the battle session (`LiveBattle.generation`) that
 * requested them, and setup edits are refused while a request is in flight (`busy`).
 */
import { nearestLiveUnit } from '../../lib/live-frame';
import {
  emptySkirmishScenario,
  skirmishRun,
  timeLimitSeconds,
  withoutUnit,
  withPlacedUnit,
  withUnitPatch,
} from '../../lib/skirmish-setup';
import type { Catalog, Scenario, ScenarioDocument, UnitPlacement, Viewer } from '../../lib/types';
import type { LiveBattle } from '../live-battle.svelte';

/** Click radius (metres) for selecting a soldier on the map. */
const PICK_RADIUS_M = 0.65;

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

export interface Placement {
  faction: number;
  definitionId: string;
}

export class SkirmishSetup {
  scenario = $state.raw<Scenario | null>(null);
  description = $state('');
  selected = $state<number | null>(null);
  /** The soldier type waiting for a map click, if any. */
  placement = $state.raw<Placement | null>(null);
  /** `editor`, a map id, `scenario:<id>` or `saved:<id>`. */
  mapId = $state('');
  viewer = $state.raw<Viewer>({ kind: 'allSeeing' });
  inspectX = $state(0);
  inspectY = $state(0);

  readonly selectedUnit = $derived(
    this.scenario?.units.find((unit) => unit.id === this.selected) ?? null,
  );

  private startingMapId = '';
  /** The setup as it stood when the battle started, Officer Mode defaults included. */
  private startingSetup: Scenario | null = null;
  private lastNumericTimeLimit = 600;

  constructor(private readonly battle: LiveBattle) {}

  private get editable() {
    return !!this.scenario && this.battle.phase === 'setup' && !this.battle.busy;
  }

  /** The first setup once the catalog arrives: `initial` (from Map Maker) or the first map. */
  fromCatalog(catalog: Catalog, initial: ScenarioDocument | null) {
    this.mapId = initial ? 'editor' : (catalog.maps[0]?.id ?? '');
    this.description = initial?.description ?? catalog.maps[0]?.description ?? '';
    const next = initial
      ? structuredClone(initial.scenario)
      : emptySkirmishScenario(catalog, catalog.maps[0].map);
    this.scenario = next;
    this.lastNumericTimeLimit = next.timeLimit ?? catalog.defaultTimeLimit;
    this.selected = null;
    this.placement = null;
  }

  clear() {
    this.scenario = null;
    this.selected = null;
    this.placement = null;
    this.viewer = { kind: 'allSeeing' };
  }

  select(id: number | null) {
    this.selected = id;
    this.placement = null;
  }

  async mapClick(x: number, y: number) {
    const scenario = this.scenario;
    if (!scenario || !this.battle.catalog || this.battle.busy) return;
    if (this.battle.phase !== 'setup') {
      this.selected = nearestLiveUnit(this.battle.snapshot, x, y, PICK_RADIUS_M);
    } else if (this.placement !== null) {
      await this.place(scenario, this.placement, x, y);
    } else {
      const nearest = scenario.units.find(
        (unit) => Math.hypot(unit.position.x - x, unit.position.y - y) < PICK_RADIUS_M,
      );
      this.selected = nearest?.id ?? null;
    }
  }

  /** Adds a soldier at the clicked cell if Rust accepts the resulting setup. */
  private async place(
    current: Scenario,
    { faction, definitionId }: Placement,
    x: number,
    y: number,
  ) {
    const battle = this.battle;
    const client = battle.client;
    if (!client) return;
    const { scenario: candidate, id } = withPlacedUnit(current, faction, definitionId, { x, y });
    const token = battle.generation;
    battle.busy = true;
    battle.error = '';
    try {
      const validation = await client.validate(candidate, false);
      if (token !== battle.generation) return;
      if (validation.valid) {
        this.scenario = candidate;
        this.selected = id;
        this.placement = null;
      } else battle.error = validation.issues.map((issue) => issue.message).join(' ');
    } catch (e) {
      if (token === battle.generation) battle.error = message(e);
    } finally {
      if (token === battle.generation) battle.busy = false;
    }
  }

  editUnit(id: number, patch: Partial<UnitPlacement>) {
    if (this.scenario && this.editable) this.scenario = withUnitPatch(this.scenario, id, patch);
  }

  removeSelected() {
    if (!this.scenario || this.selected === null || this.battle.busy) return;
    this.scenario = withoutUnit(this.scenario, this.selected);
    this.selected = null;
  }

  changeTimeLimitMinutes(input: HTMLInputElement) {
    const scenario = this.scenario;
    if (!scenario || !this.editable) return;
    const seconds = timeLimitSeconds(input.value);
    if (seconds === null) {
      this.battle.error = 'Time limit must be between 1 second and 60 minutes.';
      const limit = scenario.timeLimit;
      input.value = limit === null ? '' : String(Number((limit / 60).toFixed(2)));
      return;
    }
    this.battle.error = '';
    this.lastNumericTimeLimit = seconds;
    this.scenario = { ...scenario, timeLimit: seconds };
  }

  toggleNoTimeLimit(unlimited: boolean) {
    const scenario = this.scenario;
    const catalog = this.battle.catalog;
    if (!scenario || !catalog || !this.editable) return;
    this.battle.error = '';
    if (unlimited && scenario.timeLimit !== null) this.lastNumericTimeLimit = scenario.timeLimit;
    const limit = unlimited ? null : this.lastNumericTimeLimit || catalog.defaultTimeLimit;
    this.scenario = { ...scenario, timeLimit: limit };
  }

  /** Loads a built-in map (`<id>`), built-in scenario (`scenario:<id>`) or saved record. */
  async changeMap(id: string) {
    const catalog = this.battle.catalog;
    if (!catalog || !this.battle.client || !this.editable) return;
    const preset = catalog.maps.find((map) => map.id === id);
    const builtIn = catalog.scenarios.find((p) => `scenario:${p.id}` === id);
    const entry = this.battle.saved.find((item) => `saved:${item.id}` === id);
    let next: Scenario;
    if (builtIn) {
      next = structuredClone(builtIn.scenario);
      this.description = builtIn.description;
    } else if (preset) {
      next = emptySkirmishScenario(catalog, preset.map);
      this.description = preset.description;
    } else if (entry) {
      const loaded = await this.loadSaved(entry.document);
      if (!loaded) return;
      next = loaded;
      this.description = entry.document.description;
    } else return;
    this.scenario = next;
    if (!preset) this.lastNumericTimeLimit = next.timeLimit ?? catalog.defaultTimeLimit;
    this.mapId = id;
    this.viewer = { kind: 'allSeeing' };
    this.selected = null;
    this.placement = null;
    this.inspectX = 0;
    this.inspectY = 0;
    this.battle.error = '';
  }

  /** A saved record's scenario if Rust finds it structurally valid, else `null` (error shown). */
  private async loadSaved(document: ScenarioDocument): Promise<Scenario | null> {
    const battle = this.battle;
    battle.busy = true;
    const token = battle.generation;
    try {
      const candidate = structuredClone(document.scenario);
      const validation = await battle.checkStructure(candidate);
      if (token !== battle.generation) return null;
      if (validation.structuralValid) return candidate;
      battle.error = validation.issues.map((issue) => issue.message).join(' ');
    } catch (e) {
      if (token === battle.generation) battle.error = message(e);
    } finally {
      if (token === battle.generation) battle.busy = false;
    }
    return null;
  }

  async start() {
    if (!this.scenario) return;
    const mapAtStart = this.mapId;
    const setup = this.scenario;
    if (!(await this.battle.start(structuredClone(skirmishRun(setup)), this.viewer))) return;
    this.startingMapId = mapAtStart;
    this.startingSetup = setup;
    // A soldier selected in setup stays selected, so the inspector follows him into the battle.
    this.placement = null;
  }

  reset() {
    if (!this.battle.reset() || !this.startingSetup) return;
    // The battle ran `skirmishRun(setup)`; setup gets back the scenario as it was, Officer Mode
    // defaults included.
    this.scenario = structuredClone(this.startingSetup);
    this.mapId = this.startingMapId;
    this.selected = null;
    this.placement = null;
  }

  changeViewer(next: Viewer) {
    this.viewer = next;
    this.battle.setViewer(next);
  }
}
