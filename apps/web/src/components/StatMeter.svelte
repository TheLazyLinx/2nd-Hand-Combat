<script lang="ts">
  /**
   * One labelled horizontal meter of a live inspector (condition, morale, suppression, exertion,
   * heat): the label and its value in words or whole numbers, over a bar filled to `value / max`
   * in the reading's tone. The text carries the meaning; the tone only repeats it.
   */
  import type { Tone } from '../lib/live-status';

  interface Props {
    label: string;
    value: number;
    max?: number;
    /** The value as shown beside the label. */
    display: string;
    tone: Tone;
    testid?: string;
  }

  let { label, value, max = 100, display, tone, testid }: Props = $props();

  const fill = $derived(Math.max(0, Math.min(1, value / max)) * 100);
</script>

<div class="meter" data-testid={testid}>
  <span class="meter-label">{label}:</span>
  <span class="meter-value">{display}</span>
  <span
    class="meter-bar"
    role="meter"
    aria-label={label}
    aria-valuemin={0}
    aria-valuemax={max}
    aria-valuenow={Math.round(value)}
  >
    <span class={`meter-fill tone-${tone}`} style={`width:${fill}%`}></span>
  </span>
</div>

<style>
  .meter {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: baseline;
    gap: 2px var(--space-2);
    font-size: 11px;
  }
  .meter-label {
    color: var(--ink-muted);
    font-weight: 600;
  }
  .meter-value {
    color: var(--ink);
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  .meter-bar {
    grid-column: 1 / -1;
    height: 5px;
    background: var(--surface-sunken);
    border: 1px solid var(--line);
    border-radius: 2px;
    overflow: hidden;
  }
  .meter-fill {
    display: block;
    height: 100%;
    background: var(--ink-muted);
  }
  .tone-steady {
    background: var(--tone-steady);
  }
  .tone-wary {
    background: var(--tone-wary);
  }
  .tone-shaken {
    background: var(--tone-shaken);
  }
  .tone-pinned {
    background: var(--tone-pinned);
  }
  .tone-broken {
    background: var(--tone-broken);
  }
</style>
