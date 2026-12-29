/**
 * Battle presentation layer: texture-batched unit sprites, batched HP/selection overlay,
 * engagement range indicator, interpolation, and camera viewport culling (per-soldier state from
 * `unit-state.ts`); composes the tactical,
 * officer, contacts, squad-marker and impact-effects (`effects-layer.ts`) layers.
 *
 * Invariant: consumes compact frames (`CompactSnapshotView`) read-only; never changes state.
 */

import { Container, Graphics, Sprite, Text } from 'pixi.js';
import type { CompactSnapshotView } from '../compact-snapshot';
import { resolveUnitDoctrineLocal } from '../doctrine';
import type { RouteStop } from '../order-plan';
import { factionColor, resolvedHeldWeaponRange, unitDefinition } from '../factions';
import type { Catalog, Point, Scenario, ScenarioAnalysis } from '../types';
import { ContactsLayer } from './contacts-layer';
import { ImpactEffectsLayer } from './effects-layer';
import type { MapView } from './map-view';
import { OfficerLayer } from './officer-layer';
import { SquadMarkersLayer } from './squad-markers-layer';
import { TacticalLayer } from './tactical-layer';
import { UnitTextureCache, type UnitRole } from './unit-textures';
import { readUnitState, unitRoleSets } from './unit-state';
import { bodySpriteStyle, drawUnitStatus, syncUnitVisibility, type UnitView } from './unit-view';

const DEAD_COLOR = 0x777368;
const WIA_COLOR = 0x9b5d47;
/** How strongly a soldier known only from a report is drawn. */
const REPORTED_ALPHA = 0.5;
const MAX_ALL_UNIT_LABELS = 64;

/**
 * Which presentation layers to draw (the Layers popover). Read-only display
 * choices: hiding a layer never changes what the simulation does.
 */
export interface LayerVisibility {
  /** Terrain grid and contours. */
  readonly terrainOverlay: boolean;
  /** Squad markers when zoomed out, cohesion links and formation cues. */
  readonly showSquadCues: boolean;
  /** Heavy MG traverse arcs. */
  readonly showMgArcs: boolean;
  /** Fog-of-war contact and ghost markers. */
  readonly showContacts: boolean;
  /** Soldiers' health bars. */
  readonly showHp: boolean;
}

export class BattleLayer {
  readonly range = new Graphics();
  readonly tacticalLayer: TacticalLayer;
  readonly contactsLayer: ContactsLayer;
  readonly officerLayer: OfficerLayer;
  readonly unitsLayer = new Container();
  readonly hpLayer = new Graphics();
  readonly labelsLayer = new Container();
  readonly squadMarkers: SquadMarkersLayer;
  readonly impactEffects: ImpactEffectsLayer;

  private readonly unitTextures: UnitTextureCache;
  private units = new Map<number, UnitView>();
  private selectedIds: ReadonlySet<number> = new Set();
  private activeCommanderId: number | null = null;
  private showHp = true;
  private snapshotTick: number | null = null;
  private running = false;

  constructor(private readonly mapView: MapView) {
    this.unitTextures = new UnitTextureCache(mapView);
    this.tacticalLayer = new TacticalLayer(mapView);
    this.contactsLayer = new ContactsLayer(mapView);
    this.officerLayer = new OfficerLayer(mapView);
    this.squadMarkers = new SquadMarkersLayer(mapView, this.lookupUnitPos);
    this.impactEffects = new ImpactEffectsLayer(mapView);
  }

  get layers(): Container[] {
    return [
      this.range,
      ...this.tacticalLayer.layers,
      ...this.officerLayer.layers,
      ...this.contactsLayer.layers,
      this.unitsLayer,
      this.hpLayer,
      this.labelsLayer,
      ...this.squadMarkers.layers,
      this.impactEffects.graphics,
    ];
  }

  private lookupUnitPos = (id: number) => this.units.get(id);

  squadPlateAt(point: Point): number | null {
    return this.squadMarkers.plateAt(point);
  }

  /** Draft Officer Mode plan route preview (ADR 0024 §2); presentation only. */
  setPlanPreview(chains: readonly (readonly RouteStop[])[]) {
    this.officerLayer.setPlanPreview(chains);
    this.officerLayer.redraw(this.activeCommanderPos());
  }

  private activeCommanderPos(): Point | null {
    if (this.activeCommanderId === null) return null;
    const view = this.units.get(this.activeCommanderId);
    return view && !view.hiddenByFog ? { x: view.x, y: view.y } : null;
  }

  private createLabel(id: number): Text {
    const label = new Text({
      text: String(id),
      resolution: 2,
      style: { fontFamily: 'sans-serif', fontSize: 16, fill: 0x292d21, fontWeight: 'bold' },
    });
    label.scale.set(0.025);
    label.anchor.set(0.5, 0);
    this.labelsLayer.addChild(label);
    return label;
  }

  private showUnitLabels(): boolean {
    return this.units.size <= MAX_ALL_UNIT_LABELS && this.mapView.scene.scale.x >= 8;
  }

  private drawUnitOverlays() {
    this.hpLayer.clear();
    let visibleUnits = 0;
    let culledUnits = 0;
    let crouchedUnits = 0;
    let duckedUnits = 0;
    let hpBars = 0;
    let reportedUnits = 0;
    const renderedIds: number[] = [];
    for (const view of this.units.values()) {
      if (view.hiddenByFog) continue;
      if (!view.visible) {
        culledUnits++;
        continue;
      }
      visibleUnits++;
      if (view.crouched) crouchedUnits++;
      if (view.ducked) duckedUnits++;
      if (view.reported) reportedUnits++;
      renderedIds.push(view.id);
      if (drawUnitStatus(this.hpLayer, view, this.selectedIds.has(view.id), this.showHp)) hpBars++;
    }
    renderedIds.sort((a, b) => a - b);
    let nonRifleRoles = 0;
    for (const view of this.units.values()) {
      if (!view.hiddenByFog && view.role !== 'rifleman') nonRifleRoles++;
    }
    this.mapView.host.dataset.visibleUnits = String(visibleUnits);
    this.mapView.host.dataset.culledUnits = String(culledUnits);
    this.mapView.host.dataset.renderedUnitIds = renderedIds.join(',');
    this.mapView.host.dataset.unitTextures = String(this.unitTextures.size);
    this.mapView.host.dataset.unitRoles = String(nonRifleRoles);
    this.mapView.host.dataset.crouchedUnits = String(crouchedUnits);
    this.mapView.host.dataset.duckedUnits = String(duckedUnits);
    this.mapView.host.dataset.reportedUnits = String(reportedUnits);
    this.mapView.host.dataset.renderedHpBars = String(hpBars);
  }

  applyCulling() {
    const showLabels = this.showUnitLabels();
    for (const view of this.units.values()) {
      syncUnitVisibility(view, this.mapView, showLabels, this.selectedIds);
    }
    this.drawUnitOverlays();
    this.tacticalLayer.redraw();
    this.officerLayer.redraw(this.activeCommanderPos());
    this.contactsLayer.redraw();
    this.squadMarkers.redraw();
  }

  update(
    scenario: Scenario,
    snapshot: CompactSnapshotView | null,
    selected: ReadonlySet<number>,
    layers: LayerVisibility,
    running: boolean,
    catalog: Catalog,
    analysis: ScenarioAnalysis | null = null,
  ) {
    this.running = running;
    this.selectedIds = selected;
    this.showHp = layers.showHp;
    this.tacticalLayer.setVisibility(layers.showSquadCues, layers.showMgArcs);
    this.contactsLayer.shown = layers.showContacts;
    this.squadMarkers.shown = layers.showSquadCues;
    if (!this.mapView.ready) return;

    const live = new Set(scenario.units.map((unit) => unit.id));
    for (const [id, view] of this.units) {
      if (!live.has(id)) {
        view.sprite.destroy();
        view.label?.destroy();
        this.units.delete(id);
      }
    }
    const officer = snapshot?.officer ?? null;
    this.activeCommanderId = officer?.activeCommanderId ?? null;
    const snapshotGroups = snapshot?.groups ?? [];
    const { commanderIds, leaderIds } = unitRoleSets(
      scenario,
      snapshotGroups,
      this.activeCommanderId,
    );
    const newTick = snapshot !== null && snapshot.tick !== this.snapshotTick;
    const now = performance.now();
    const allocateLabels = scenario.units.length <= MAX_ALL_UNIT_LABELS;
    const showLabels = allocateLabels && this.mapView.scene.scale.x >= 8;

    for (const placement of scenario.units) {
      const state = readUnitState(placement, snapshot);
      const { hasState, x: stateX, y: stateY } = state;
      const hiddenByFog = snapshot !== null && !hasState;
      const baseColor = factionColor(scenario.factions, placement.faction);
      const textureColor = state.dead ? DEAD_COLOR : state.incapacitated ? WIA_COLOR : baseColor;
      const role: UnitRole =
        commanderIds.has(placement.id) || placement.definitionId.includes('officer')
          ? 'commander'
          : leaderIds.has(placement.id)
            ? 'leader'
            : 'rifleman';
      const textureKey = `${textureColor}:${role}`;
      const unitMaxHp = unitDefinition(catalog, placement.definitionId).maxHp;
      let view = this.units.get(placement.id);
      const wasHidden = view?.hiddenByFog ?? false;
      if (!view) {
        const sprite = new Sprite(this.unitTextures.get(textureColor, role));
        sprite.anchor.set(0.5, 0.5);
        sprite.scale.set(0.01);
        this.unitsLayer.addChild(sprite);
        const label =
          allocateLabels || selected.has(placement.id) ? this.createLabel(placement.id) : null;
        view = {
          id: placement.id,
          sprite,
          label,
          from: { x: stateX, y: stateY },
          target: { x: stateX, y: stateY },
          started: now,
          textureKey,
          role,
          // Every UnitState field, including the current x and y.
          ...state,
          maxHp: unitMaxHp,
          hiddenByFog,
          visible: !hiddenByFog,
        };
        this.units.set(placement.id, view);
      }
      if (!view.label && (allocateLabels || selected.has(placement.id))) {
        view.label = this.createLabel(placement.id);
      }
      if (view.textureKey !== textureKey) {
        view.textureKey = textureKey;
        view.sprite.texture = this.unitTextures.get(textureColor, role);
      }
      view.role = role;
      view.sprite.alpha =
        (state.surrendered ? 0.65 : state.incapacitated ? 0.72 : 1) *
        (state.reported ? REPORTED_ALPHA : 1);
      const body = bodySpriteStyle(state);
      view.sprite.scale.set(body.scaleX, body.scaleY);
      view.sprite.tint = body.tint;
      if (!snapshot) {
        view.from.x = placement.position.x;
        view.from.y = placement.position.y;
        view.target.x = placement.position.x;
        view.target.y = placement.position.y;
        view.x = placement.position.x;
        view.y = placement.position.y;
      } else if (hasState && (wasHidden || !running)) {
        view.from.x = stateX;
        view.from.y = stateY;
        view.target.x = stateX;
        view.target.y = stateY;
        view.x = stateX;
        view.y = stateY;
        view.started = now;
      } else if (newTick && hasState) {
        view.from.x = view.x;
        view.from.y = view.y;
        view.target.x = stateX;
        view.target.y = stateY;
        view.started = now;
      }
      view.hp = state.hp;
      view.maxHp = unitMaxHp;
      view.hasState = hasState;
      view.dead = state.dead;
      view.incapacitated = state.incapacitated;
      view.lightlyWounded = state.lightlyWounded;
      view.bleeding = state.bleeding;
      view.surrendered = state.surrendered;
      view.prone = state.prone;
      view.kneeling = state.kneeling;
      view.crouched = state.crouched;
      view.ducked = state.ducked;
      view.moraleState = state.moraleState;
      view.behavior = state.behavior;
      view.reported = state.reported;
      view.hiddenByFog = hiddenByFog;
      syncUnitVisibility(view, this.mapView, showLabels, this.selectedIds);
    }

    this.drawUnitOverlays();
    this.snapshotTick = snapshot?.tick ?? null;
    this.range.clear();
    // A lone selected soldier shows his engagement range before the battle.
    const only = selected.size === 1 ? selected.values().next().value : undefined;
    const selection = !snapshot ? scenario.units.find((unit) => unit.id === only) : undefined;
    if (selection) {
      const effectiveEngagement = resolveUnitDoctrineLocal(
        scenario,
        selection,
        catalog.defaultDoctrine,
      ).effective.engagementDistance;
      const weaponRange = resolvedHeldWeaponRange(analysis, selection.id);
      const displayRange =
        weaponRange !== null ? Math.min(effectiveEngagement, weaponRange) : effectiveEngagement;
      this.range.circle(selection.position.x, selection.position.y, displayRange).stroke({
        color: factionColor(scenario.factions, selection.faction),
        alpha: 0.45,
        width: 0.06,
      });
    }
    this.tacticalLayer.update(
      scenario,
      snapshot?.objectives ?? [],
      snapshotGroups,
      this.lookupUnitPos,
      snapshot ? snapshot.emplacedWeapons : null,
    );
    this.squadMarkers.update(scenario, snapshot, selected);
    if (!snapshot) {
      this.contactsLayer.clear();
      this.officerLayer.clear();
      this.impactEffects.reset();
      return;
    }
    this.officerLayer.update(officer, snapshot.tick, this.activeCommanderPos());
    this.contactsLayer.update(scenario, snapshot.viewerContacts, snapshot.officer !== null);
    this.impactEffects.ingest(snapshot.impacts, snapshot.tick, now, running);
  }

  animate = () => {
    if (!this.running) return;
    const now = performance.now();
    const showLabels = this.showUnitLabels();
    for (const view of this.units.values()) {
      const t = Math.min(1, (now - view.started) / 100);
      view.x = view.from.x + (view.target.x - view.from.x) * t;
      view.y = view.from.y + (view.target.y - view.from.y) * t;
      syncUnitVisibility(view, this.mapView, showLabels, this.selectedIds);
    }
    this.drawUnitOverlays();
    this.tacticalLayer.redraw();
    this.squadMarkers.redraw();
    this.officerLayer.redraw(this.activeCommanderPos());
    this.impactEffects.draw(now);
  };

  destroyTextures() {
    this.unitTextures.destroy();
  }
}
