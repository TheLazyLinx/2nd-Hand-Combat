/**
 * The hover card of the Skirmish map: who or what is under the pointer (a soldier or a heavy MG),
 * with its side, squad and role, and during a battle its live state from the current frame.
 * Before a battle it reads the setup scenario; during one, only what the frame shows the viewer,
 * so fog of war hides the same soldiers it hides on the map.
 *
 * Invariant: pure presentation; it reads placements and frames and decides nothing.
 */
import type { CompactSnapshotView } from './compact-snapshot';
import { behaviorLabel, factionName, unitDefinition } from './factions';
import { formatWhole, formatHp } from './format';
import { gunAt, gunsOf } from './guns';
import { livePick } from './live-frame';
import { reportAgeSeconds, reportAgeText } from './report-age';
import { compassBearing, MORALE_LABELS, MOUNT_STATE_LABELS } from './live-status';
import type { Catalog, EmplacedWeaponSnapshot, Point, Scenario } from './types';
import { PICK_RADIUS_M, unitAt } from './unit-selection';

export interface HoverCard {
  kind: 'soldier' | 'gun';
  title: string;
  lines: string[];
}

const degrees = (rad: number) => `${compassBearing(rad)}°`;

/**
 * The card for whatever is under `point`, or `null`. `frame` is the live battle frame (`null`
 * before the battle starts).
 */
export function hoverCard(
  scenario: Scenario,
  catalog: Catalog,
  frame: CompactSnapshotView | null,
  point: Point,
): HoverCard | null {
  if (frame) {
    const pick = livePick(frame, point.x, point.y, PICK_RADIUS_M);
    if (pick?.kind === 'soldier') return soldierCard(scenario, catalog, frame, pick.id);
    const gun = pick && frame.emplacedWeapons.find((m) => m.id === pick.id);
    return gun ? liveGunCard(scenario, catalog, gun, frame.tick) : null;
  }
  const id = unitAt(scenario.units, point);
  if (id !== null) return soldierCard(scenario, catalog, null, id);
  const gunId = gunAt(scenario, point);
  return gunId === null ? null : setupGunCard(scenario, catalog, gunId);
}

function squadName(scenario: Scenario, groupId: number | null | undefined): string {
  if (groupId === null || groupId === undefined) return 'No squad';
  return scenario.groups.find((g) => g.id === groupId)?.name ?? 'No squad';
}

function soldierCard(
  scenario: Scenario,
  catalog: Catalog,
  frame: CompactSnapshotView | null,
  id: number,
): HoverCard | null {
  const unit = scenario.units.find((u) => u.id === id);
  if (!unit) return null;
  const definition = unitDefinition(catalog, unit.definitionId);
  const group = scenario.groups.find((g) => g.id === unit.group);
  const leader = group?.leader === id ? ' · squad leader' : '';
  const lines = [
    `${factionName(scenario.factions, unit.faction)} · ${squadName(scenario, unit.group)}${leader}`,
  ];
  const live = frame?.unitSummary(id);
  if (live) {
    const state = [behaviorLabel(live.behavior)];
    if (live.hp !== null) state.push(`${formatHp(live.hp)}/${formatWhole(definition.maxHp)} HP`);
    if (live.morale && live.behavior !== 'dead') state.push(MORALE_LABELS[live.morale]);
    lines.push(state.join(' · '));
    if (live.reportAge !== null) lines.push(`Last known ${reportAgeText(live.reportAge)}`);
  } else {
    lines.push(`${formatWhole(definition.maxHp)} HP`);
  }
  return { kind: 'soldier', title: definition.name, lines };
}

function gunName(catalog: Catalog, definitionId: string): string {
  return catalog.emplacedWeapons.find((d) => d.id === definitionId)?.name ?? definitionId;
}

function setupGunCard(scenario: Scenario, catalog: Catalog, id: number): HoverCard | null {
  const gun = gunsOf(scenario).find((m) => m.id === id);
  if (!gun) return null;
  const side =
    gun.initialFaction === undefined
      ? 'Unclaimed'
      : factionName(scenario.factions, gun.initialFaction);
  const crew =
    gun.assignedGroup === undefined
      ? 'Crew: any soldier who reaches it'
      : `Crew: ${squadName(scenario, gun.assignedGroup)}`;
  return {
    kind: 'gun',
    title: gunName(catalog, gun.definitionId),
    lines: [`${side} · facing ${degrees(gun.facingRad)}`, crew],
  };
}

function liveGunCard(
  scenario: Scenario,
  catalog: Catalog,
  gun: EmplacedWeaponSnapshot,
  tick: number,
): HoverCard {
  const age = reportAgeSeconds(gun.knownTick, tick);
  const lastKnown = age === null ? [] : [`Last known ${reportAgeText(age)}`];
  const side = gun.faction === null ? 'Unclaimed' : factionName(scenario.factions, gun.faction);
  const title = gunName(catalog, gun.definitionId);
  const holder = `${side} · ${squadName(scenario, gun.assignedGroup)}`;
  // A wreck has no state, crew or rounds worth naming.
  if (gun.destroyed) return { kind: 'gun', title, lines: [holder, 'Destroyed', ...lastKnown] };
  const state: string[] = [MOUNT_STATE_LABELS[gun.state]];
  if (gun.jammed) state.push(gun.clearingJam ? 'Clearing a jam' : 'Jammed');
  else if (gun.overheated) state.push('Overheated');
  else if (gun.reloading) state.push('Reloading');
  const rounds =
    gun.loadedRounds === null && gun.reserveRounds === null
      ? ''
      : ` · ${(gun.loadedRounds ?? 0) + (gun.reserveRounds ?? 0)} rounds`;
  return {
    kind: 'gun',
    title,
    lines: [holder, `${state.join(' · ')} · crew ${gun.crewIds.length}${rounds}`, ...lastKnown],
  };
}
