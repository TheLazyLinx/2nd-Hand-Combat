/**
 * One order sent to several squads (ADR 0024): the per-squad entries and the wording of any
 * refusals. Pure functions; Rust decides whether each order is accepted.
 */
import type { OrderInput } from './types';

/** An order, with its squad's name when it is one of several. */
export interface SquadOrder {
  order: OrderInput;
  squad?: string;
}

export interface SquadRefusal {
  squad?: string;
  reason: string;
}

/**
 * One line per refusal, naming the squad. A reason all `sent` orders share is given once, without
 * names: it is about the order itself. Lines are unique, even for squads with the same name.
 */
export function describeRefusals(refusals: readonly SquadRefusal[], sent: number): string[] {
  const reasons = new Set(refusals.map((r) => r.reason));
  if (refusals.length === sent && reasons.size === 1) return [...reasons];
  return [
    ...new Set(refusals.map(({ squad, reason }) => (squad ? `${squad}: ${reason}` : reason))),
  ];
}
