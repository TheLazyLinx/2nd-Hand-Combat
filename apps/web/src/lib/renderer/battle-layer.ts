/**
 * Battle presentation layer: texture-batched unit sprites, batched HP/selection overlay,
 * engagement range indicator, interpolation, and camera viewport culling; composes the tactical,
 * officer, contacts and impact-effects (`effects-layer.ts`) layers.
 *
 * Invariant: consumes snapshots (`Snapshot` or `CompactSnapshotView`) read-only; never changes state.
 */

import { Container, Graphics, Sprite, Text } from 'pixi.js';
import { isCompactFrame, type LiveFrame } from '../compact-snapshot';
import { resolveUnitDoctrineLocal } from '../doctrine';
import type { RouteStop } from '../order-plan';
import { factionColor, resolvedHeldWeaponRange, unitDefinition } from '../factions';
import type {
  Behavior,
  Catalog,
  MoraleStateKind,
  Point,
  Scenario,
  ScenarioAnalysis,
} from '../types';
import { ContactsLayer } from './contacts-layer';
import { ImpactEffectsLayer } from './effects-layer';
import type { MapView } from './map-view';
import { OfficerLayer } from './officer-layer';
import { TacticalLayer } from './tactical-layer';
import { UnitTextureCache, type UnitRole } from './unit-textures';
import { drawUnitStatus, syncUnitVisibility, type UnitView } from './unit-view';

const DEAD_COLOR = 0x777368;
const WIA_COLOR = 0x9b5d47;
const MAX_ALL_UNIT_LABELS = 64;

export class BattleLayer {
  readonly range = new Graphics();
  readonly tacticalLayer: TacticalLayer;
  readonly contactsLayer: ContactsLayer;
  readonly officerLayer: OfficerLayer;
  readonly unitsLayer = new Container();
  readonly hpLayer = new Graphics();
  readonly labelsLayer = new Container();
  readonly impactEffects: ImpactEffectsLayer;

  private readonly unitTextures: UnitTextureCache;
  private units = new Map<number, UnitView>();
  private selectedId: number | null = null;
  private activeCommanderId: number | null = null;
  private showHp = true;
  private snapshotTick: number | null = null;
  private running = false;

  constructor(private readonly mapView: MapView) {
    this.unitTextures = new UnitTextureCache(mapView);
    this.tacticalLayer = new TacticalLayer(mapView);
    this.contactsLayer = new ContactsLayer(mapView);
    this.officerLayer = new OfficerLayer(mapView);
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
      this.impactEffects.graphics,
    ];
  }

  private lookupUnitPos = (id: number) => this.units.get(id);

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
    const renderedIds: number[] = [];
    for (const view of this.units.values()) {
      if (view.hiddenByFog) continue;
      if (!view.visible) {
        culledUnits++;
        continue;
      }
      visibleUnits++;
      renderedIds.push(view.id);
      drawUnitStatus(this.hpLayer, view, view.id === this.selectedId, this.showHp);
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
  }

  applyCulling() {
    const showLabels = this.showUnitLabels();
    for (const view of this.units.values()) {
      syncUnitVisibility(view, this.mapView, showLabels, this.selectedId);
    }
    this.drawUnitOverlays();
    this.tacticalLayer.redraw();
    this.officerLayer.redraw(this.activeCommanderPos());
    this.contactsLayer.redraw();
  }

  update(
    scenario: Scenario,
    snapshot: LiveFrame | null,
    selected: number | null,
    showHp: boolean,
    running: boolean,
    catalog: Catalog,
    analysis: ScenarioAnalysis | null = null,
  ) {
    this.running = running;
    this.selectedId = selected;
    this.showHp = showHp;
    if (!this.mapView.ready) return;

    const live = new Set(scenario.units.map((unit) => unit.id));
    for (const [id, view] of this.units) {
      if (!live.has(id)) {
        view.sprite.destroy();
        view.label?.destroy();
        this.units.delete(id);
      }
    }
    const compact = isCompactFrame(snapshot) ? snapshot : null;
    const snapshots =
      snapshot && !isCompactFrame(snapshot)
        ? new Map(snapshot.units.map((unit) => [unit.id, unit]))
        : null;
    const officer = snapshot?.officer ?? null;
    this.activeCommanderId = officer?.activeCommanderId ?? null;
    const snapshotGroups = snapshot?.groups ?? [];
    const parentGroupIds = new Set<number>();
    for (const g of scenario.groups) {
      if (g.parent !== undefined) parentGroupIds.add(g.parent);
    }
    const commanderIds = new Set<number>();
    const leaderIds = new Set<number>();
    if (this.activeCommanderId !== null) commanderIds.add(this.activeCommanderId);
    if (snapshotGroups.length > 0) {
      for (const g of snapshotGroups) {
        if (g.leaderId === null) continue;
        if (parentGroupIds.has(g.groupId)) commanderIds.add(g.leaderId);
        else leaderIds.add(g.leaderId);
      }
    } else {
      for (const g of scenario.groups) {
        if (g.leader === undefined) continue;
        if (parentGroupIds.has(g.id)) commanderIds.add(g.leader);
        else leaderIds.add(g.leader);
      }
    }
    const newTick = snapshot !== null && snapshot.tick !== this.snapshotTick;
    const now = performance.now();
    const allocateLabels = scenario.units.length <= MAX_ALL_UNIT_LABELS;
    const showLabels = allocateLabels && this.mapView.scene.scale.x >= 8;

    for (const placement of scenario.units) {
      let hasState = false;
      let stateX = placement.position.x;
      let stateY = placement.position.y;
      let stateHp = 0;
      let stateDead = false;
      let stateIncapacitated = false;
      let stateLightlyWounded = false;
      let stateBleeding = false;
      let stateSurrendered = false;
      let stateProne = false;
      let stateKneeling = false;
      let stateMorale: MoraleStateKind | null = null;
      let stateBehavior: Behavior | null = null;

      if (compact) {
        const idx = compact.indexOf(placement.id);
        if (idx !== undefined) {
          const behavior = compact.behavior(idx);
          const injury = compact.injuryState(idx);
          // Fled soldiers have left the battlefield and are no longer drawn.
          hasState = behavior !== 'fled';
          stateX = compact.x(idx);
          stateY = compact.y(idx);
          stateHp = compact.hp(idx);
          stateDead = behavior === 'dead';
          stateIncapacitated = behavior === 'incapacitated';
          stateLightlyWounded = !stateDead && !stateIncapacitated && injury === 'lightlyWounded';
          stateBleeding = !stateDead && compact.bleeding(idx);
          stateSurrendered = behavior === 'surrendered';
          stateProne = !stateDead && !stateIncapacitated && compact.prone(idx);
          stateKneeling = !stateDead && !stateIncapacitated && compact.kneeling(idx);
          stateMorale = compact.moraleState(idx);
          stateBehavior = behavior;
        }
      } else if (snapshots) {
        const st = snapshots.get(placement.id);
        if (st) {
          hasState = st.behavior !== 'fled';
          stateX = st.position.x;
          stateY = st.position.y;
          stateHp = st.hp;
          stateDead = st.behavior === 'dead';
          stateIncapacitated = st.behavior === 'incapacitated';
          stateLightlyWounded =
            !stateDead && !stateIncapacitated && st.vitals?.injury === 'lightlyWounded';
          stateBleeding = !stateDead && (st.vitals?.bleeding ?? false);
          stateSurrendered = st.behavior === 'surrendered';
          stateProne = !stateDead && !stateIncapacitated && st.morale?.stance === 'prone';
          stateKneeling = !stateDead && !stateIncapacitated && st.morale?.stance === 'kneeling';
          stateMorale = st.morale?.state ?? null;
          stateBehavior = st.behavior;
        }
      }

      const hiddenByFog = snapshot !== null && !hasState;
      const baseColor = factionColor(scenario.factions, placement.faction);
      const textureColor = stateDead ? DEAD_COLOR : stateIncapacitated ? WIA_COLOR : baseColor;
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
          allocateLabels || selected === placement.id ? this.createLabel(placement.id) : null;
        view = {
          id: placement.id,
          sprite,
          label,
          from: { x: stateX, y: stateY },
          target: { x: stateX, y: stateY },
          x: stateX,
          y: stateY,
          started: now,
          textureKey,
          role,
          hp: stateHp,
          maxHp: unitMaxHp,
          hasState,
          dead: stateDead,
          incapacitated: stateIncapacitated,
          lightlyWounded: stateLightlyWounded,
          bleeding: stateBleeding,
          surrendered: stateSurrendered,
          prone: stateProne,
          kneeling: stateKneeling,
          moraleState: stateMorale,
          behavior: stateBehavior,
          hiddenByFog,
          visible: !hiddenByFog,
        };
        this.units.set(placement.id, view);
      }
      if (!view.label && (allocateLabels || selected === placement.id)) {
        view.label = this.createLabel(placement.id);
      }
      if (view.textureKey !== textureKey) {
        view.textureKey = textureKey;
        view.sprite.texture = this.unitTextures.get(textureColor, role);
      }
      view.role = role;
      view.sprite.alpha = stateSurrendered ? 0.65 : stateIncapacitated ? 0.72 : 1;
      if (stateIncapacitated) {
        view.sprite.scale.set(0.011, 0.0065);
      } else if (stateProne) {
        view.sprite.scale.set(0.011, 0.007);
      } else {
        view.sprite.scale.set(0.01, 0.01);
      }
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
      view.hp = stateHp;
      view.maxHp = unitMaxHp;
      view.hasState = hasState;
      view.dead = stateDead;
      view.incapacitated = stateIncapacitated;
      view.lightlyWounded = stateLightlyWounded;
      view.bleeding = stateBleeding;
      view.surrendered = stateSurrendered;
      view.prone = stateProne;
      view.kneeling = stateKneeling;
      view.moraleState = stateMorale;
      view.behavior = stateBehavior;
      view.hiddenByFog = hiddenByFog;
      syncUnitVisibility(view, this.mapView, showLabels, this.selectedId);
    }

    this.drawUnitOverlays();
    this.snapshotTick = snapshot?.tick ?? null;
    this.range.clear();
    const selection = !snapshot ? scenario.units.find((unit) => unit.id === selected) : undefined;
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
    if (!snapshot) {
      this.contactsLayer.clear();
      this.officerLayer.clear();
      this.impactEffects.reset();
      return;
    }
    this.officerLayer.update(officer, snapshot.tick, this.activeCommanderPos());
    this.contactsLayer.update(scenario, snapshot.viewerContacts);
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
      syncUnitVisibility(view, this.mapView, showLabels, this.selectedId);
    }
    this.drawUnitOverlays();
    this.tacticalLayer.redraw();
    this.officerLayer.redraw(this.activeCommanderPos());
    this.impactEffects.draw(now);
  };

  destroyTextures() {
    this.unitTextures.destroy();
  }
}
