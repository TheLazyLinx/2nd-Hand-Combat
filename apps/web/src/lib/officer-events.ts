/**
 * Readable Officer Mode event-log lines (ADR 0024 §3–§4). Turns the `OfficerSnapshot`'s
 * compliance, contingency, undelivered-order and squad nerve events (already delayed and
 * fog-filtered to Commander POV by Rust) into newest-first text rows, with every change of
 * commander (#318). The newest change is also a passing notice over the map.
 * Presentation only: it never decides or re-derives disobedience or a squad's nerve.
 */
import { unitDefinition } from './factions';
import { formatDuration, formatFixed } from './format';
import { STEP_SECONDS } from './report-age';
import type {
  Catalog,
  ComplianceEvent,
  ComplianceEventKind,
  ContingencyEvent,
  HandoverEvent,
  OfficerSnapshot,
  Scenario,
  SquadNerveEvent,
  SquadNerveKind,
  UndeliveredOrder,
} from './types';

export interface OfficerLogLine {
  key: string;
  tick: number;
  time: string;
  tone: 'disobey' | 'plan' | 'undelivered' | 'nerve';
  text: string;
}

/** Battle time a change of commander stays announced over the map. */
const HANDOVER_NOTICE_SECONDS = 15;

/** What each disobedience kind means, phrased for the player (ADR 0024 §4 table). */
const COMPLIANCE_TEXT: Record<ComplianceEventKind, string> = {
  refusedDangerCloseFire: 'refused to fire: friendlies in the beaten zone',
  firedDespiteFriendlies: 'fired on the beaten zone despite friendlies',
  balkedCharge: 'balked at the charge',
  refusedAdvance: 'refused to advance: pinned in cover',
  unauthorizedFallback: 'fell back to cover without orders',
  brokeFireDiscipline: 'fired early, breaking volley discipline',
};

/** What a squad's nerve came to, phrased for the player. */
const NERVE_TEXT: Record<SquadNerveKind, string> = {
  broke: 'broke',
  rallied: 'rallied',
  surrendered: 'surrendered',
};

/** `mm:ss` battle clock for a simulation tick. */
function battleClock(tick: number): string {
  return formatDuration(tick * STEP_SECONDS);
}

/** Seconds (one decimal) from `now` until `tick`, never negative. */
export function secondsUntil(tick: number, now: number): string {
  return formatFixed(Math.max(0, (tick - now) * STEP_SECONDS), 1);
}

function groupName(scenario: Scenario, groupId: number): string {
  return scenario.groups.find((g) => g.id === groupId)?.name ?? `Group #${groupId}`;
}

function soldierName(catalog: Catalog, scenario: Scenario, unitId: number): string {
  const unit = scenario.units.find((u) => u.id === unitId);
  return unit
    ? `${unitDefinition(catalog, unit.definitionId).name} #${unitId}`
    : `Soldier #${unitId}`;
}

function complianceLine(catalog: Catalog, scenario: Scenario, e: ComplianceEvent): OfficerLogLine {
  const who = soldierName(catalog, scenario, e.unitId);
  const squad = e.groupId === null ? '' : ` (${groupName(scenario, e.groupId)})`;
  return {
    key: `c:${e.tick}:${e.unitId}:${e.kind}`,
    tick: e.tick,
    time: battleClock(e.tick),
    tone: 'disobey',
    text: `${who}${squad} ${COMPLIANCE_TEXT[e.kind]}`,
  };
}

function contingencyLine(scenario: Scenario, e: ContingencyEvent): OfficerLogLine {
  return {
    key: `p:${e.tick}:${e.groupId}:${e.label}`,
    tick: e.tick,
    time: battleClock(e.tick),
    tone: 'plan',
    text: `${groupName(scenario, e.groupId)} switched to ${e.label}`,
  };
}

function undeliveredLine(scenario: Scenario, e: UndeliveredOrder): OfficerLogLine {
  return {
    key: `u:${e.seq}`,
    tick: e.tick,
    time: battleClock(e.tick),
    tone: 'undelivered',
    text:
      e.groupId === null
        ? `Nobody answered order #${e.seq}`
        : `Order #${e.seq} not delivered: nobody fit to take it in ${groupName(scenario, e.groupId)}`,
  };
}

function handoverText(catalog: Catalog, scenario: Scenario, e: HandoverEvent): string {
  const from = soldierName(catalog, scenario, e.previousCommanderId);
  return `Command passed from ${from} to ${soldierName(catalog, scenario, e.newCommanderId)}`;
}

function handoverLine(catalog: Catalog, scenario: Scenario, e: HandoverEvent): OfficerLogLine {
  return {
    key: `h:${e.tick}:${e.newCommanderId}`,
    tick: e.tick,
    time: battleClock(e.tick),
    tone: 'plan',
    text: handoverText(catalog, scenario, e),
  };
}

function nerveLine(scenario: Scenario, e: SquadNerveEvent): OfficerLogLine {
  return {
    key: `n:${e.tick}:${e.groupId}:${e.kind}`,
    tick: e.tick,
    time: battleClock(e.tick),
    tone: e.kind === 'rallied' ? 'plan' : 'nerve',
    text: `${groupName(scenario, e.groupId)} ${NERVE_TEXT[e.kind]}`,
  };
}

/** Every change of commander, the newest included even if the list does not hold it. */
function handovers(officer: OfficerSnapshot): HandoverEvent[] {
  const all = officer.recentHandovers ?? [];
  const last = officer.lastHandover;
  const listed = (e: HandoverEvent) =>
    e.tick === last?.tick && e.newCommanderId === last.newCommanderId;
  return last && !all.some(listed) ? [...all, last] : all;
}

/** The announcement of a change of commander that has just happened, else `null`. */
export function handoverNotice(
  officer: OfficerSnapshot | null,
  catalog: Catalog,
  scenario: Scenario,
  tick: number,
): string | null {
  const e = officer?.lastHandover;
  if (!e || (tick - e.tick) * STEP_SECONDS >= HANDOVER_NOTICE_SECONDS) return null;
  return handoverText(catalog, scenario, e);
}

/** Newest-first log lines from every event stream, at most `limit` of them. */
export function officerLogLines(
  officer: OfficerSnapshot | null,
  catalog: Catalog,
  scenario: Scenario,
  limit = 12,
): OfficerLogLine[] {
  if (!officer) return [];
  const lines = [
    ...officer.recentCompliance.map((e) => complianceLine(catalog, scenario, e)),
    ...officer.recentContingencies.map((e) => contingencyLine(scenario, e)),
    ...officer.recentUndelivered.map((e) => undeliveredLine(scenario, e)),
    ...(officer.recentSquadNerve ?? []).map((e) => nerveLine(scenario, e)),
    ...handovers(officer).map((e) => handoverLine(catalog, scenario, e)),
  ];
  lines.sort((a, b) => b.tick - a.tick || a.key.localeCompare(b.key));
  return lines.slice(0, limit);
}
