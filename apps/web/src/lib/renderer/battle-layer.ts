/**
 * Battle presentation layer: texture-batched unit sprites, batched HP/selection overlay,
 * engagement range indicator, firing tracers, interpolation, and camera viewport culling.
 *
 * Invariant: consumes snapshots (`Snapshot` or `CompactSnapshotView`) read-only; never changes state.
 */

import { Container, Graphics, Sprite, Text } from 'pixi.js';
import { isCompactFrame, type LiveFrame } from '../compact-snapshot';
import { resolveUnitDoctrineLocal } from '../doctrine';
import { factionColor, resolvedHeldWeaponRange, unitDefinition } from '../factions';
import type {
  Behavior,
  Catalog,
  ImpactKind,
  ImpactSource,
  MoraleStateKind,
  Point,
  Scenario,
  ScenarioAnalysis,
} from '../types';
import { ContactsLayer } from './contacts-layer';
import type { MapView } from './map-view';
import { OfficerLayer } from './officer-layer';
import { TacticalLayer } from './tactical-layer';
import { UnitTextureCache, type UnitRole } from './unit-textures';

const DEAD_COLOR = 0x777368;
const WIA_COLOR = 0x9b5d47;
const MAX_ALL_UNIT_LABELS = 64;
const MAX_ACTIVE_EFFECTS = 256;
const SHOT_EFFECT_MS = 250;
const BLAST_EFFECT_MS = 400;

interface UnitView {
  id: number;
  sprite: Sprite;
  label: Text | null;
  from: { x: number; y: number };
  target: { x: number; y: number };
  x: number;
  y: number;
  started: number;
  textureKey: string;
  role: UnitRole;
  hp: number;
  maxHp: number;
  hasState: boolean;
  dead: boolean;
  incapacitated: boolean;
  lightlyWounded: boolean;
  bleeding: boolean;
  surrendered: boolean;
  prone: boolean;
  moraleState: MoraleStateKind | null;
  behavior: Behavior | null;
  hiddenByFog: boolean;
  visible: boolean;
}

interface ActiveImpact {
  origin: Point | null;
  impact: Point;
  source: ImpactSource;
  kind: ImpactKind;
  friendlyFire: boolean;
  startedAt: number;
  expiresAt: number;
}

export class BattleLayer {
  readonly range = new Graphics();
  readonly tacticalLayer: TacticalLayer;
  readonly contactsLayer: ContactsLayer;
  readonly officerLayer: OfficerLayer;
  readonly unitsLayer = new Container();
  readonly hpLayer = new Graphics();
  readonly labelsLayer = new Container();
  readonly effects = new Graphics();

  private readonly unitTextures: UnitTextureCache;
  private units = new Map<number, UnitView>();
  private selectedId: number | null = null;
  private activeCommanderId: number | null = null;
  private showHp = true;
  private snapshotTick: number | null = null;
  private lastImpactTick = 0;
  private renderedImpactCount = 0;
  private running = false;
  private activeEffects: ActiveImpact[] = [];

  constructor(private readonly mapView: MapView) {
    this.unitTextures = new UnitTextureCache(mapView);
    this.tacticalLayer = new TacticalLayer(mapView);
    this.contactsLayer = new ContactsLayer(mapView);
    this.officerLayer = new OfficerLayer(mapView);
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
      this.effects,
    ];
  }

  private lookupUnitPos = (id: number) => this.units.get(id);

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

  private syncUnitVisibility(view: UnitView, showLabels: boolean) {
    const visible = !view.hiddenByFog && this.mapView.inView(view.x, view.y);
    view.visible = visible;
    view.sprite.visible = visible;
    if (visible) {
      view.sprite.position.set(view.x, view.y);
    }
    if (view.label) {
      const labelVisible = visible && (showLabels || view.id === this.selectedId);
      view.label.visible = labelVisible;
      if (labelVisible) view.label.position.set(view.x, view.y + 0.4);
    }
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
      if (view.id === this.selectedId) {
        this.hpLayer.circle(view.x, view.y, 0.48).stroke({ color: 0xf6e3ad, width: 0.07 });
      }
      if (view.hasState && !view.dead) {
        if (view.incapacitated) {
          this.hpLayer
            .circle(view.x, view.y, 0.37)
            .stroke({ color: view.bleeding ? 0xc93b34 : 0xcfa05a, width: 0.06, alpha: 0.9 });
        } else if (view.surrendered) {
          this.hpLayer
            .circle(view.x, view.y, 0.38)
            .stroke({ color: 0xf4f0e4, width: 0.06, alpha: 0.9 });
        } else if (view.moraleState === 'broken' || view.behavior === 'routing') {
          this.hpLayer
            .circle(view.x, view.y, 0.4)
            .stroke({ color: 0xd94b3d, width: 0.06, alpha: 0.9 });
        } else if (view.moraleState === 'pinned' || view.behavior === 'pinned') {
          this.hpLayer
            .circle(view.x, view.y, 0.39)
            .stroke({ color: 0xe08b36, width: 0.06, alpha: 0.9 });
        } else if (view.behavior === 'charging' || view.behavior === 'melee') {
          this.hpLayer
            .circle(view.x, view.y, 0.41)
            .stroke({ color: 0xeef4fa, width: 0.06, alpha: 0.9 });
        } else if (view.moraleState === 'shaken') {
          this.hpLayer
            .circle(view.x, view.y, 0.37)
            .stroke({ color: 0xd9a74a, width: 0.05, alpha: 0.75 });
        } else if (view.lightlyWounded) {
          this.hpLayer
            .circle(view.x, view.y, 0.36)
            .stroke({ color: view.bleeding ? 0xd9534f : 0xcf8b42, width: 0.05, alpha: 0.75 });
        }
      }
      if (this.showHp && view.hasState && !view.surrendered) {
        const ratio = Math.max(0, Math.min(1, view.hp / view.maxHp));
        const fill = view.incapacitated ? 0xc94a3c : view.lightlyWounded ? 0xd99b52 : 0xe4c77e;
        this.hpLayer.rect(view.x - 0.4, view.y - 0.65, 0.8, 0.09).fill(0x302f25);
        this.hpLayer.rect(view.x - 0.4, view.y - 0.65, 0.8 * ratio, 0.09).fill(fill);
      }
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
      this.syncUnitVisibility(view, showLabels);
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
      view.moraleState = stateMorale;
      view.behavior = stateBehavior;
      view.hiddenByFog = hiddenByFog;
      this.syncUnitVisibility(view, showLabels);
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
      this.lastImpactTick = 0;
      this.renderedImpactCount = 0;
      this.activeEffects = [];
      this.effects.clear();
      this.mapView.host.dataset.renderedImpacts = '0';
      this.mapView.host.dataset.activeTracers = '0';
      return;
    }
    this.officerLayer.update(officer, snapshot.tick, this.activeCommanderPos());
    this.contactsLayer.update(scenario, snapshot.viewerContacts);
    if (snapshot.tick < this.lastImpactTick) {
      this.lastImpactTick = 0;
      this.renderedImpactCount = 0;
      this.activeEffects = [];
    }
    let maxTick = this.lastImpactTick;
    for (const ev of snapshot.impacts) {
      if (ev.tick <= this.lastImpactTick) continue;
      const ttl = ev.source === 'blast' ? BLAST_EFFECT_MS : SHOT_EFFECT_MS;
      this.activeEffects.push({
        origin: ev.origin,
        impact: ev.impact,
        source: ev.source,
        kind: ev.kind,
        friendlyFire: ev.friendlyFire,
        startedAt: now,
        expiresAt: now + ttl,
      });
      this.renderedImpactCount++;
      if (ev.tick > maxTick) maxTick = ev.tick;
    }
    if (this.activeEffects.length > MAX_ACTIVE_EFFECTS) {
      this.activeEffects.splice(0, this.activeEffects.length - MAX_ACTIVE_EFFECTS);
    }
    this.lastImpactTick = Math.max(maxTick, snapshot.tick);
    if (!running) {
      this.activeEffects = [];
      this.effects.clear();
      this.mapView.host.dataset.renderedImpacts = String(this.renderedImpactCount);
      this.mapView.host.dataset.activeTracers = '0';
    } else {
      this.drawEffects(now);
    }
  }

  private drawEffects(now: number) {
    this.effects.clear();
    let write = 0;
    for (let i = 0; i < this.activeEffects.length; i++) {
      const e = this.activeEffects[i];
      if (e.expiresAt <= now) continue;
      this.activeEffects[write++] = e;
      if (
        !(e.origin !== null && this.mapView.inView(e.origin.x, e.origin.y)) &&
        !this.mapView.inView(e.impact.x, e.impact.y)
      ) {
        continue;
      }
      const alpha = Math.max(0, Math.min(1, (e.expiresAt - now) / (e.expiresAt - e.startedAt)));
      if (e.source === 'blast') {
        const radius = 0.35 + 1.15 * (1 - alpha);
        const color = e.friendlyFire ? 0xff4f3d : 0xff9b42;
        this.effects
          .circle(e.impact.x, e.impact.y, radius)
          .fill({ color, alpha: 0.22 * alpha })
          .stroke({ color, width: 0.1, alpha: 0.9 * alpha });
        continue;
      }
      if (e.source === 'melee') {
        const color = e.kind === 'parried' ? 0xdbe7f2 : e.friendlyFire ? 0xff4f3d : 0xd94b3d;
        if (e.origin !== null) {
          this.effects
            .moveTo(e.origin.x, e.origin.y)
            .lineTo(e.impact.x, e.impact.y)
            .stroke({ color: 0xe6edf2, width: 0.09, alpha: 0.85 * alpha });
        }
        this.effects
          .circle(e.impact.x, e.impact.y, e.kind === 'parried' ? 0.2 : 0.28)
          .stroke({ color, width: 0.08, alpha: 0.95 * alpha });
        continue;
      }
      const tracerColor = e.friendlyFire ? 0xff6b57 : e.kind === 'soldier' ? 0xffe08a : 0xf4e3b2;
      if (e.origin !== null) {
        this.effects
          .moveTo(e.origin.x, e.origin.y)
          .lineTo(e.impact.x, e.impact.y)
          .stroke({ color: tracerColor, width: 0.08, alpha: 0.85 * alpha });
      }
      if (e.kind === 'soldier') {
        this.effects
          .circle(e.impact.x, e.impact.y, 0.22)
          .stroke({ color: e.friendlyFire ? 0xff3b30 : 0xff7a5c, width: 0.07, alpha: 0.9 * alpha });
      } else if (e.kind === 'obstacle') {
        this.effects
          .circle(e.impact.x, e.impact.y, 0.14)
          .fill({ color: 0xfff3c4, alpha: 0.9 * alpha });
      } else if (e.kind === 'ground') {
        this.effects
          .circle(e.impact.x, e.impact.y, 0.12)
          .fill({ color: 0xc8b58a, alpha: 0.8 * alpha });
      } else if (e.kind === 'vegetation') {
        this.effects
          .circle(e.impact.x, e.impact.y, 0.13)
          .fill({ color: 0x9ad47d, alpha: 0.85 * alpha });
      }
    }
    this.activeEffects.length = write;
    this.mapView.host.dataset.renderedImpacts = String(this.renderedImpactCount);
    this.mapView.host.dataset.activeTracers = String(write);
  }

  animate = () => {
    if (!this.running) return;
    const now = performance.now();
    const showLabels = this.showUnitLabels();
    for (const view of this.units.values()) {
      const t = Math.min(1, (now - view.started) / 100);
      view.x = view.from.x + (view.target.x - view.from.x) * t;
      view.y = view.from.y + (view.target.y - view.from.y) * t;
      this.syncUnitVisibility(view, showLabels);
    }
    this.drawUnitOverlays();
    this.tacticalLayer.redraw();
    this.officerLayer.redraw(this.activeCommanderPos());
    this.drawEffects(now);
  };

  destroyTextures() {
    this.unitTextures.destroy();
  }
}
