/**
 * Heavy machine-gun mounts for `TacticalLayer`: the traverse
 * fire-lane wedge while emplaced, crew tethers, the procedural sled, tripod or packed body, and
 * a live status ring (jammed, overheated, moving or setting up, reloading).
 *
 * Invariant: draws from snapshots (or, before a battle, the scenario's placements) read-only.
 */

import type { Graphics } from 'pixi.js';
import { factionColor } from '../factions';
import type { EmplacedWeaponSnapshot, Scenario } from '../types';
import type { MapView } from './map-view';
import type { RenderedUnitPos } from './tactical-layer';

const JAMMED_COLOR = 0xd94436;
const OVERHEAT_COLOR = 0xe87b2e;
const RELOAD_COLOR = 0x6ba7d6;
/** The same amber as the squad reorganization ring. */
const SETTING_UP_COLOR = 0xe0a243;
const MG_ARC_RADIUS_M = 16;

/**
 * Draws every mount in view, with emplaced guns' traverse arcs when `showArcs`; returns how many
 * mounts and arcs were drawn. With no `mounts` snapshot (Map Maker and setup), the scenario's
 * placements are drawn in their initial state.
 */
export function drawMounts(
  g: Graphics,
  mapView: MapView,
  scenario: Scenario,
  mounts: readonly EmplacedWeaponSnapshot[] | null,
  unitLookup: ((id: number) => RenderedUnitPos | undefined) | null,
  showArcs: boolean,
): { mounts: number; arcs: number } {
  const liveMounts: readonly EmplacedWeaponSnapshot[] =
    mounts !== null
      ? mounts
      : (scenario.emplacedWeapons ?? []).map((p) => ({
          destroyed: false,
          id: p.id,
          knownTick: 0,
          definitionId: p.definitionId,
          position: p.position,
          facingRad: p.facingRad,
          traverseHalfArcRad:
            ((p.definitionId === 'canon-75'
              ? 3
              : p.definitionId === 'fk-77'
                ? 4
                : p.definitionId === 'st-etienne-1907'
                  ? 30
                  : 25) *
              Math.PI) /
            180,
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
  if (liveMounts.length === 0) return { mounts: 0, arcs: 0 };

  let rendered = 0;
  let arcs = 0;
  for (const mount of liveMounts) {
    const { x, y } = mount.position;
    if (!mapView.inView(x, y)) continue;
    const color =
      mount.faction !== null ? factionColor(scenario.factions, mount.faction) : 0x777368;
    const fx = Math.cos(mount.facingRad);
    const fy = Math.sin(mount.facingRad);
    const lx = -fy;
    const ly = fx;

    if (mount.destroyed) {
      g.circle(x, y, 0.76)
        .fill(0x302b26)
        .moveTo(x - 0.4, y - 0.4)
        .lineTo(x + 0.4, y + 0.4)
        .moveTo(x - 0.4, y + 0.4)
        .lineTo(x + 0.4, y - 0.4)
        .stroke({ color: 0xe4b697, width: 0.15 });
      rendered++;
      continue;
    }
    // Subtle traverse fire-lane wedge while emplaced.
    if (showArcs && mount.state === 'emplaced') {
      arcs++;
      const a0 = mount.facingRad - mount.traverseHalfArcRad;
      const a1 = mount.facingRad + mount.traverseHalfArcRad;
      g.moveTo(x, y)
        .lineTo(x + Math.cos(a0) * MG_ARC_RADIUS_M, y + Math.sin(a0) * MG_ARC_RADIUS_M)
        .arc(x, y, MG_ARC_RADIUS_M, a0, a1)
        .lineTo(x, y)
        .fill({ color, alpha: 0.06 })
        .stroke({ color, width: 0.08, alpha: 0.35 });
    }

    // Crew-to-mount tether links.
    if (unitLookup) {
      for (const uid of mount.crewIds) {
        const crew = unitLookup(uid);
        if (!crew || crew.dead || crew.hiddenByFog) continue;
        g.moveTo(x, y).lineTo(crew.x, crew.y).stroke({ color, width: 0.08, alpha: 0.45 });
      }
    }

    // Procedural mount body: sled (MG 08) vs tripod (St-Etienne) vs packed bundle.
    if (mount.state === 'packed') {
      g.rect(x - 0.32, y - 0.22, 0.64, 0.44)
        .fill({ color: 0x3b3e34, alpha: 0.9 })
        .stroke({ color, width: 0.09, alpha: 0.95 });
    } else {
      if (mount.definitionId === 'canon-75' || mount.definitionId === 'fk-77') {
        for (const sign of [-1, 1])
          g.circle(x + lx * sign * 0.7, y + ly * sign * 0.7, 0.32).fill(0x2d3128);
        g.moveTo(x - fx, y - fy)
          .lineTo(x + fx * 2, y + fy * 2)
          .stroke({ color: 0x282924, width: 0.26 });
        g.moveTo(x + lx * 0.8, y + ly * 0.8)
          .lineTo(x - lx * 0.8, y - ly * 0.8)
          .stroke({ color, width: 0.38 });
      } else if (mount.definitionId === 'st-etienne-1907') {
        for (const legAngle of [
          mount.facingRad + Math.PI,
          mount.facingRad + 2.2,
          mount.facingRad - 2.2,
        ]) {
          g.moveTo(x, y)
            .lineTo(x + Math.cos(legAngle) * 0.55, y + Math.sin(legAngle) * 0.55)
            .stroke({ color: 0x2d3128, width: 0.09, alpha: 0.9 });
        }
      } else {
        g.moveTo(x - fx * 0.45 + lx * 0.3, y - fy * 0.45 + ly * 0.3)
          .lineTo(x + fx * 0.35 + lx * 0.3, y + fy * 0.35 + ly * 0.3)
          .moveTo(x - fx * 0.45 - lx * 0.3, y - fy * 0.45 - ly * 0.3)
          .lineTo(x + fx * 0.35 - lx * 0.3, y + fy * 0.35 - ly * 0.3)
          .stroke({ color: 0x2d3128, width: 0.1, alpha: 0.95 });
      }
      // Receiver & barrel along facing vector.
      g.moveTo(x - fx * 0.3, y - fy * 0.3)
        .lineTo(x + fx * 0.95, y + fy * 0.95)
        .stroke({ color: 0x1e201b, width: 0.16, alpha: 0.95 })
        .circle(x, y, 0.24)
        .fill({ color, alpha: 0.95 });
    }

    // Live status ring: jammed > overheated > pivoting/packing/settingUp > reloading.
    if (mount.jammed) {
      g.circle(x, y, 0.72).stroke({ color: JAMMED_COLOR, width: 0.12, alpha: 0.95 });
    } else if (mount.overheated || (mount.heat !== null && mount.heat >= 70)) {
      g.circle(x, y, 0.7).stroke({
        color: OVERHEAT_COLOR,
        width: 0.1,
        alpha: mount.overheated ? 0.95 : 0.65,
      });
    } else if (
      mount.state === 'pivoting' ||
      mount.state === 'packing' ||
      mount.state === 'settingUp'
    ) {
      g.circle(x, y, 0.68).stroke({ color: SETTING_UP_COLOR, width: 0.1, alpha: 0.9 });
    } else if (mount.reloading) {
      g.circle(x, y, 0.65).stroke({ color: RELOAD_COLOR, width: 0.09, alpha: 0.85 });
    }
    rendered++;
  }
  return { mounts: rendered, arcs };
}
