/**
 * Tactical presentation layer (Sprint E Phase 25):
 * renders objective zone boundaries, ownership tints, contested rings, and live capture progress
 * rings/bars, plus subtle squad cohesion/leader links, formation facing chevrons, deployment
 * reorganization rings, and volley fire cues.
 *
 * Invariant: consumes `Scenario`, `ObjectiveZoneSnapshot`, `GroupSnapshot`, and rendered unit
 * positions read-only; never mutates simulation state.
 */

import { Container, Graphics, Text } from 'pixi.js';
import { factionColor } from '../factions';
import type {
  EmplacedWeaponSnapshot,
  GroupSnapshot,
  ObjectiveZoneDefinition,
  ObjectiveZoneSnapshot,
  Scenario,
} from '../types';
import type { MapView } from './map-view';

const NEUTRAL_OBJECTIVE_COLOR = 0xc8a44d;
const CONTESTED_COLOR = 0xe06d38;
const REORG_COLOR = 0xe0a243;
const VOLLEY_COLOR = 0xffe07a;
const JAMMED_COLOR = 0xd94436;
const OVERHEAT_COLOR = 0xe87b2e;
const RELOAD_COLOR = 0x6ba7d6;
const MG_ARC_RADIUS_M = 16;
const MAX_TETHER_METRES = 80;

export interface RenderedUnitPos {
  x: number;
  y: number;
  dead: boolean;
  hiddenByFog: boolean;
}

export class TacticalLayer {
  readonly graphics = new Graphics();
  readonly labels = new Container();

  private labelPool: Text[] = [];
  private lastScenario: Scenario | null = null;
  private lastObjectives: readonly ObjectiveZoneSnapshot[] = [];
  private lastGroups: readonly GroupSnapshot[] = [];
  private lastMounts: readonly EmplacedWeaponSnapshot[] | null = null;
  private membersByGroup = new Map<number, number[]>();
  private factionByGroup = new Map<number, number>();
  private lastUnitLookup: ((id: number) => RenderedUnitPos | undefined) | null = null;

  constructor(private readonly mapView: MapView) {}

  get layers(): Container[] {
    return [this.graphics, this.labels];
  }

  private borrowLabel(index: number): Text {
    let label = this.labelPool[index];
    if (!label) {
      label = new Text({
        text: '',
        resolution: 2,
        style: {
          fontFamily: 'sans-serif',
          fontSize: 14,
          fill: 0x262b20,
          fontWeight: '700',
        },
      });
      label.scale.set(0.032);
      label.anchor.set(0.5, 1);
      this.labels.addChild(label);
      this.labelPool[index] = label;
    }
    return label;
  }

  clear() {
    this.lastScenario = null;
    this.lastObjectives = [];
    this.lastGroups = [];
    this.lastMounts = null;
    this.membersByGroup.clear();
    this.factionByGroup.clear();
    this.lastUnitLookup = null;
    this.graphics.clear();
    for (const label of this.labelPool) label.visible = false;
    this.mapView.host.dataset.renderedObjectives = '0';
    this.mapView.host.dataset.renderedGroupLinks = '0';
    this.mapView.host.dataset.renderedFormationCues = '0';
    this.mapView.host.dataset.renderedMounts = '0';
  }

  update(
    scenario: Scenario,
    objectives: readonly ObjectiveZoneSnapshot[],
    groups: readonly GroupSnapshot[],
    unitLookup: (id: number) => RenderedUnitPos | undefined,
    mounts: readonly EmplacedWeaponSnapshot[] | null = null,
  ) {
    if (this.lastScenario !== scenario) {
      this.membersByGroup.clear();
      this.factionByGroup.clear();
      for (const g of scenario.groups) {
        this.factionByGroup.set(g.id, g.faction);
      }
      for (const u of scenario.units) {
        if (u.group === undefined) continue;
        let list = this.membersByGroup.get(u.group);
        if (!list) {
          list = [];
          this.membersByGroup.set(u.group, list);
        }
        list.push(u.id);
      }
    }
    this.lastScenario = scenario;
    this.lastObjectives = objectives;
    this.lastGroups = groups;
    this.lastMounts = mounts;
    this.lastUnitLookup = unitLookup;
    this.redraw();
  }

  redraw() {
    this.graphics.clear();
    for (const label of this.labelPool) label.visible = false;
    if (!this.mapView.ready || !this.lastScenario) {
      this.mapView.host.dataset.renderedObjectives = '0';
      this.mapView.host.dataset.renderedGroupLinks = '0';
      this.mapView.host.dataset.renderedFormationCues = '0';
      this.mapView.host.dataset.renderedMounts = '0';
      return;
    }

    const renderedObjectives = this.drawObjectives(this.lastScenario);
    const { links, cues } = this.drawGroupCues(this.lastScenario);
    const renderedMounts = this.drawEmplacedWeapons(this.lastScenario);

    this.mapView.host.dataset.renderedObjectives = String(renderedObjectives);
    this.mapView.host.dataset.renderedGroupLinks = String(links);
    this.mapView.host.dataset.renderedFormationCues = String(cues);
    this.mapView.host.dataset.renderedMounts = String(renderedMounts);
  }

  private zoneCenter(zone: ObjectiveZoneDefinition): { x: number; y: number; topY: number } {
    if (zone.shape.kind === 'circle') {
      return {
        x: zone.shape.center.x,
        y: zone.shape.center.y,
        topY: zone.shape.center.y - zone.shape.radius - 0.3,
      };
    }
    return {
      x: zone.shape.x + zone.shape.width / 2,
      y: zone.shape.y + zone.shape.height / 2,
      topY: zone.shape.y - 0.3,
    };
  }

  private drawObjectives(scenario: Scenario): number {
    const zones = scenario.objectiveZones ?? [];
    if (zones.length === 0) return 0;

    const byId = new Map<number, ObjectiveZoneSnapshot>();
    for (const st of this.lastObjectives) byId.set(st.id, st);

    let count = 0;
    let labelIndex = 0;
    const showLabels = this.mapView.scene.scale.x >= 2.2;

    for (const zone of zones) {
      const state = byId.get(zone.id);
      const owner = state ? state.owner : (zone.initialOwner ?? null);
      const capturing = state?.capturingFaction ?? null;
      const progress = state?.progress ?? 0;
      const contested = state?.contested ?? false;
      const color =
        owner !== null ? factionColor(scenario.factions, owner) : NEUTRAL_OBJECTIVE_COLOR;
      const capColor =
        capturing !== null ? factionColor(scenario.factions, capturing) : NEUTRAL_OBJECTIVE_COLOR;

      if (zone.shape.kind === 'circle') {
        const { center, radius } = zone.shape;
        this.graphics
          .circle(center.x, center.y, radius)
          .fill({ color, alpha: 0.13 })
          .stroke({ color, width: 0.22, alpha: 0.8 });

        if (contested) {
          this.graphics
            .circle(center.x, center.y, Math.max(0.5, radius - 0.35))
            .stroke({ color: CONTESTED_COLOR, width: 0.18, alpha: 0.85 });
        }

        if (progress > 0.005) {
          const start = -Math.PI / 2;
          const end = start + Math.PI * 2 * Math.min(1, progress);
          this.graphics
            .moveTo(
              center.x + Math.cos(start) * (radius + 0.35),
              center.y + Math.sin(start) * (radius + 0.35),
            )
            .arc(center.x, center.y, radius + 0.35, start, end)
            .stroke({ color: capColor, width: 0.26, alpha: 0.95 });
        }
      } else {
        const { x, y, width, height } = zone.shape;
        this.graphics
          .rect(x, y, width, height)
          .fill({ color, alpha: 0.13 })
          .stroke({ color, width: 0.22, alpha: 0.8 });

        if (contested && width > 1 && height > 1) {
          this.graphics
            .rect(x + 0.35, y + 0.35, width - 0.7, height - 0.7)
            .stroke({ color: CONTESTED_COLOR, width: 0.18, alpha: 0.85 });
        }

        if (progress > 0.005) {
          const barH = Math.min(0.75, Math.max(0.32, height * 0.08));
          this.graphics.rect(x, y - barH - 0.15, width, barH).fill({ color: 0x262b20, alpha: 0.5 });
          this.graphics
            .rect(x, y - barH - 0.15, width * Math.min(1, progress), barH)
            .fill({ color: capColor, alpha: 0.95 });
        }
      }

      if (showLabels) {
        const pos = this.zoneCenter(zone);
        const label = this.borrowLabel(labelIndex++);
        const suffix = contested
          ? ' · CONTESTED'
          : progress > 0.005
            ? ` · ${Math.round(progress * 100)}%`
            : '';
        label.text = `${zone.name}${suffix}`;
        label.position.set(pos.x, pos.topY - (progress > 0.005 ? 0.5 : 0));
        label.visible = true;
      }
      count++;
    }
    return count;
  }

  private drawGroupCues(scenario: Scenario): { links: number; cues: number } {
    if (!this.lastUnitLookup || this.lastGroups.length === 0) {
      return { links: 0, cues: 0 };
    }

    let links = 0;
    let cues = 0;

    for (const group of this.lastGroups) {
      if (group.leaderId === null) continue;
      const leader = this.lastUnitLookup(group.leaderId);
      if (!leader || leader.dead || leader.hiddenByFog) continue;

      const factionId = this.factionByGroup.get(group.groupId) ?? 0;
      const color = factionColor(scenario.factions, factionId);
      const members = this.membersByGroup.get(group.groupId) ?? [];
      const leaderInView = this.mapView.inView(leader.x, leader.y);

      // Subtle squad cohesion tethers from acting leader to living direct members.
      for (const uid of members) {
        if (uid === group.leaderId) continue;
        const member = this.lastUnitLookup(uid);
        if (!member || member.dead || member.hiddenByFog) continue;
        if (!leaderInView && !this.mapView.inView(member.x, member.y)) continue;
        if (Math.hypot(member.x - leader.x, member.y - leader.y) > MAX_TETHER_METRES) continue;
        this.graphics
          .moveTo(leader.x, leader.y)
          .lineTo(member.x, member.y)
          .stroke({ color, width: 0.06, alpha: 0.22 });
        links++;
      }

      if (!leaderInView) continue;

      // Formation facing chevron and posture bar for non-Loose squads.
      if (group.formation !== 'loose') {
        const fx = Math.cos(group.headingRad);
        const fy = Math.sin(group.headingRad);
        const lx = -fy;
        const ly = fx;
        const tipX = leader.x + fx * 2.1;
        const tipY = leader.y + fy * 2.1;
        const backX = leader.x + fx * 1.15;
        const backY = leader.y + fy * 1.15;
        const wing = 0.65;
        this.graphics
          .moveTo(backX + lx * wing, backY + ly * wing)
          .lineTo(tipX, tipY)
          .lineTo(backX - lx * wing, backY - ly * wing)
          .stroke({ color, width: 0.14, alpha: 0.85 });

        if (group.formation === 'line') {
          this.graphics
            .moveTo(leader.x + lx * 1.5, leader.y + ly * 1.5)
            .lineTo(leader.x - lx * 1.5, leader.y - ly * 1.5)
            .stroke({ color, width: 0.1, alpha: 0.65 });
        } else if (group.formation === 'skirmishLine') {
          this.graphics
            .moveTo(leader.x + lx * 2.1, leader.y + ly * 2.1)
            .lineTo(leader.x + lx * 0.9, leader.y + ly * 0.9)
            .moveTo(leader.x - lx * 0.9, leader.y - ly * 0.9)
            .lineTo(leader.x - lx * 2.1, leader.y - ly * 2.1)
            .stroke({ color, width: 0.1, alpha: 0.6 });
        } else if (group.formation === 'column') {
          this.graphics
            .moveTo(leader.x - fx * 0.7 + lx * 0.35, leader.y - fy * 0.7 + ly * 0.35)
            .lineTo(leader.x - fx * 2.1 + lx * 0.35, leader.y - fy * 2.1 + ly * 0.35)
            .moveTo(leader.x - fx * 0.7 - lx * 0.35, leader.y - fy * 0.7 - ly * 0.35)
            .lineTo(leader.x - fx * 2.1 - lx * 0.35, leader.y - fy * 2.1 - ly * 0.35)
            .stroke({ color, width: 0.1, alpha: 0.65 });
        }
        cues++;
      }

      // Reorganization inertia ring.
      if (group.reorganizing) {
        this.graphics
          .circle(leader.x, leader.y, 1.05)
          .stroke({ color: REORG_COLOR, width: 0.11, alpha: 0.85 });
        cues++;
      }

      // Synchronized volley flash cue.
      if (group.volleyActive) {
        const start = group.headingRad - 0.55;
        const end = group.headingRad + 0.55;
        this.graphics
          .circle(leader.x, leader.y, 1.3)
          .stroke({ color: VOLLEY_COLOR, width: 0.12, alpha: 0.85 })
          .moveTo(leader.x + Math.cos(start) * 1.9, leader.y + Math.sin(start) * 1.9)
          .arc(leader.x, leader.y, 1.9, start, end)
          .stroke({ color: VOLLEY_COLOR, width: 0.16, alpha: 0.95 });
        cues++;
      }
    }

    return { links, cues };
  }

  private drawEmplacedWeapons(scenario: Scenario): number {
    const liveMounts: readonly EmplacedWeaponSnapshot[] =
      this.lastMounts !== null
        ? this.lastMounts
        : (scenario.emplacedWeapons ?? []).map((p) => ({
            id: p.id,
            definitionId: p.definitionId,
            position: p.position,
            facingRad: p.facingRad,
            traverseHalfArcRad:
              p.definitionId === 'st-etienne-1907' ? (30 * Math.PI) / 180 : (25 * Math.PI) / 180,
            state: p.initialState,
            faction: p.initialFaction ?? null,
            assignedGroup: p.assignedGroup ?? null,
            gunnerId: null,
            loaderId: null,
            crewIds: [],
            loadedRounds: p.ammoRounds,
            reserveRounds: 0,
            heat: 0,
            jammed: false,
            overheated: false,
            clearingJam: false,
            reloading: false,
            shotsFired: 0,
          }));
    if (liveMounts.length === 0) return 0;

    let rendered = 0;
    for (const mount of liveMounts) {
      const { x, y } = mount.position;
      if (!this.mapView.inView(x, y)) continue;
      const color =
        mount.faction !== null ? factionColor(scenario.factions, mount.faction) : 0x777368;
      const fx = Math.cos(mount.facingRad);
      const fy = Math.sin(mount.facingRad);
      const lx = -fy;
      const ly = fx;

      // Subtle traverse fire-lane wedge while emplaced.
      if (mount.state === 'emplaced') {
        const a0 = mount.facingRad - mount.traverseHalfArcRad;
        const a1 = mount.facingRad + mount.traverseHalfArcRad;
        this.graphics
          .moveTo(x, y)
          .lineTo(x + Math.cos(a0) * MG_ARC_RADIUS_M, y + Math.sin(a0) * MG_ARC_RADIUS_M)
          .arc(x, y, MG_ARC_RADIUS_M, a0, a1)
          .lineTo(x, y)
          .fill({ color, alpha: 0.06 })
          .stroke({ color, width: 0.08, alpha: 0.35 });
      }

      // Crew-to-mount tether links.
      if (this.lastUnitLookup) {
        for (const uid of mount.crewIds) {
          const crew = this.lastUnitLookup(uid);
          if (!crew || crew.dead || crew.hiddenByFog) continue;
          this.graphics
            .moveTo(x, y)
            .lineTo(crew.x, crew.y)
            .stroke({ color, width: 0.08, alpha: 0.45 });
        }
      }

      // Procedural mount body: sled (MG 08) vs tripod (St-Etienne) vs packed bundle.
      if (mount.state === 'packed') {
        this.graphics
          .rect(x - 0.32, y - 0.22, 0.64, 0.44)
          .fill({ color: 0x3b3e34, alpha: 0.9 })
          .stroke({ color, width: 0.09, alpha: 0.95 });
      } else {
        if (mount.definitionId === 'st-etienne-1907') {
          for (const legAngle of [
            mount.facingRad + Math.PI,
            mount.facingRad + 2.2,
            mount.facingRad - 2.2,
          ]) {
            this.graphics
              .moveTo(x, y)
              .lineTo(x + Math.cos(legAngle) * 0.55, y + Math.sin(legAngle) * 0.55)
              .stroke({ color: 0x2d3128, width: 0.09, alpha: 0.9 });
          }
        } else {
          this.graphics
            .moveTo(x - fx * 0.45 + lx * 0.3, y - fy * 0.45 + ly * 0.3)
            .lineTo(x + fx * 0.35 + lx * 0.3, y + fy * 0.35 + ly * 0.3)
            .moveTo(x - fx * 0.45 - lx * 0.3, y - fy * 0.45 - ly * 0.3)
            .lineTo(x + fx * 0.35 - lx * 0.3, y + fy * 0.35 - ly * 0.3)
            .stroke({ color: 0x2d3128, width: 0.1, alpha: 0.95 });
        }
        // Receiver & barrel along facing vector.
        this.graphics
          .moveTo(x - fx * 0.3, y - fy * 0.3)
          .lineTo(x + fx * 0.95, y + fy * 0.95)
          .stroke({ color: 0x1e201b, width: 0.16, alpha: 0.95 })
          .circle(x, y, 0.24)
          .fill({ color, alpha: 0.95 });
      }

      // Live status ring: jammed > overheated > pivoting/packing/settingUp > reloading.
      if (mount.jammed) {
        this.graphics.circle(x, y, 0.72).stroke({ color: JAMMED_COLOR, width: 0.12, alpha: 0.95 });
      } else if (mount.overheated || (mount.heat !== null && mount.heat >= 70)) {
        this.graphics
          .circle(x, y, 0.7)
          .stroke({ color: OVERHEAT_COLOR, width: 0.1, alpha: mount.overheated ? 0.95 : 0.65 });
      } else if (
        mount.state === 'pivoting' ||
        mount.state === 'packing' ||
        mount.state === 'settingUp'
      ) {
        this.graphics.circle(x, y, 0.68).stroke({ color: REORG_COLOR, width: 0.1, alpha: 0.9 });
      } else if (mount.reloading) {
        this.graphics.circle(x, y, 0.65).stroke({ color: RELOAD_COLOR, width: 0.09, alpha: 0.85 });
      }
      rendered++;
    }
    return rendered;
  }
}
