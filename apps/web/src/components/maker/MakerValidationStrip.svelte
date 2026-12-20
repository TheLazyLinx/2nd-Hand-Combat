<script lang="ts">
  /**
   * The validation strip pinned to the foot of Map Maker's right dock: whether the scenario is
   * ready to test, with its error and warning counts; it expands to the issue list, where an issue
   * that names a place or a soldier has a Locate button that centres the map on it.
   */
  import type { AnalysisIssue, Point, Scenario, ScenarioAnalysis } from '../../lib/types';

  interface Props {
    scenario: Scenario;
    analysis: ScenarioAnalysis | null;
    checking: boolean;
    onLocate: (point: Point) => void;
  }

  let { scenario, analysis, checking, onLocate }: Props = $props();

  let open = $state(false);

  const issues = $derived(analysis?.issues ?? []);
  const errors = $derived(issues.filter((i) => i.severity === 'error').length);
  const warnings = $derived(issues.length - errors);
  const summary = $derived(
    checking
      ? 'Checking scenario…'
      : !analysis
        ? ''
        : analysis.canStart
          ? 'Ready to test'
          : analysis.structuralValid
            ? 'Draft can be saved; resolve issues to test.'
            : 'Fix structural issues before saving.',
  );
  const tone = $derived(
    checking || !analysis ? 'pending' : errors > 0 ? 'error' : warnings > 0 ? 'warning' : 'ready',
  );

  /** Where `issue` is on the map: its own position, else its soldier's. */
  function placeOf(issue: AnalysisIssue): Point | null {
    if (issue.position) return issue.position;
    if (issue.unitId === null) return null;
    return scenario.units.find((u) => u.id === issue.unitId)?.position ?? null;
  }

  const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? '' : 's'}`;
</script>

<section class="validation-strip" aria-label="Validation" data-testid="maker-validation">
  <button
    class="validation-summary"
    aria-expanded={open}
    aria-controls="maker-validation-issues"
    data-testid="validation-toggle"
    onclick={() => (open = !open)}
  >
    <i class={`validation-mark tone-${tone}`} aria-hidden="true"></i>
    <span class="validation-text">{summary}</span>
    {#if !checking && issues.length > 0}<span class="validation-counts">
        {#if errors > 0}<span class="count count-error">{plural(errors, 'error')}</span>{/if}
        {#if warnings > 0}<span class="count count-warning">
            {plural(warnings, 'warning')}
          </span>{/if}
      </span>{/if}
    <span class="validation-chevron" class:open aria-hidden="true">▴</span>
  </button>
  {#if open}
    <ul class="validation-issues" id="maker-validation-issues">
      {#each issues as issue, index (index)}
        {@const place = placeOf(issue)}
        <li class:issue-error={issue.severity === 'error'} data-testid="validation-issue">
          <span>{issue.severity}: {issue.message}</span>{#if place}<button
              data-testid="validation-locate"
              aria-label={`Locate: ${issue.message}`}
              onclick={() => onLocate(place)}
            >
              Locate
            </button>{/if}
        </li>
      {:else}
        <li class="validation-none">No issues.</li>
      {/each}
    </ul>
  {/if}
</section>
