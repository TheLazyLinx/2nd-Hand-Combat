/** Why Start is disabled, for the action bar of Skirmish and Officer Mode. */
import type { ScenarioAnalysis } from './types';

/** The first setup error; empty when nothing blocks Start or a side still needs soldiers. */
export function startBlocker(analysis: ScenarioAnalysis | null): string {
  if (!analysis || analysis.canStart) return '';
  const errors = analysis.issues.filter((issue) => issue.severity === 'error');
  if (errors.some((i) => i.code === 'emptyFaction' || i.code === 'tooFewFactions')) return '';
  return errors[0]?.message ?? '';
}
