/**
 * Readable Officer Mode event-log lines (ADR 0024 §3–§4). Turns the `OfficerSnapshot`'s
 * compliance, contingency and undelivered-order events (already delayed and fog-filtered to Commander POV by Rust)
 * into newest-first text rows. Presentation only: it never decides or re-derives disobedience.
 */
import { unitDefinition } from './factions';
import { formatDuration, formatFixed } from './format';
import { STEP_SECONDS } from './report-age';
import type {
  Catalog,
  ComplianceEvent,
  ComplianceEventKind,
  ContingencyEvent,
  OfficerSnapshot,
  Scenario,
  UndeliveredOrder,
} from './types';

export interface OfficerLogLine {
  key: string;
  tick: number;
  time: string;
  tone: 'disobey' | 'plan' | 'undelivered';
  text: string;
}

/** What each disobedience kind means, phrased for the player (ADR 0024 §4 table). */
const COMPLIANCE_TEXT: Record<ComplianceEventKind, string> = {
  refusedDangerCloseFire: 'refused to fire: friendlies in the beaten zone',
  firedDespiteFriendlies: 'fired on the beaten zone despite friendlies',
  balkedCharge: 'balked at the charge',
  refusedAdvance: 'refused to advance: pinned in cover',
  unauthorizedFallback: 'fell back to cover without orders',
  brokeFireDiscipline: 'fired early, breaking volley discipline',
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
  ];
  lines.sort((a, b) => b.tick - a.tick || a.key.localeCompare(b.key));
  return lines.slice(0, limit);
}
