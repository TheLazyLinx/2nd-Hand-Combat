/**
 * What every Doctrine Editor section and field reads: the edited level's effective doctrine, its
 * local overrides and their provenance, and the edit callbacks. `DoctrineEditor` builds one and
 * passes it down, so the sections share one source of truth.
 */
import { formatDoctrineSource } from '../../lib/doctrine';
import type { SquadRole } from '../../lib/squads';
import type { Catalog, Doctrine, DoctrineOverrides, DoctrineProvenance } from '../../lib/types';

export interface DoctrineFieldsCtx {
  effective: Doctrine;
  overrides: DoctrineOverrides;
  provenance?: DoctrineProvenance;
  busy: boolean;
  /** The edited soldier's place in his squad; absent for a lone soldier, a group or a faction. */
  squadRole?: SquadRole;
  catalog: Catalog;
  /** Test id for `name`, with the editor's prefix. */
  tid: (name: string) => string;
  onChange: (field: keyof Doctrine, value: Doctrine[keyof Doctrine]) => void;
  /** Clears these local overrides in one edit, so each field inherits again. */
  onReset?: (fields: (keyof Doctrine)[]) => void;
}

/** Whether `field` is overridden at the edited level. */
export function isOverridden(ctx: DoctrineFieldsCtx, field: keyof Doctrine): boolean {
  return ctx.overrides[field] !== undefined;
}

/** Where `field`'s effective value comes from, or `''` without provenance. */
export function sourceLabel(ctx: DoctrineFieldsCtx, field: keyof Doctrine): string {
  return ctx.provenance ? formatDoctrineSource(ctx.provenance[field]) : '';
}

/** A typed number, or `null` while the input is empty or not a number (the edit is ignored). */
export function finiteNumber(raw: string): number | null {
  if (raw.trim() === '') return null;
  const value = Number(raw);
  return Number.isFinite(value) ? value : null;
}

/** As `finiteNumber`, for whole counts (Rust stores them unsigned). */
export function nonNegativeInt(raw: string): number | null {
  if (raw.trim() === '') return null;
  const value = Number(raw);
  return Number.isInteger(value) && value >= 0 ? value : null;
}
