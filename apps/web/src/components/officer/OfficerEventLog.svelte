<script lang="ts">
  /**
   * Officer Mode event log (ADR 0024 §3–§4): disobedience, contingencies, undelivered orders,
   * squads that broke, rallied or surrendered, and every change of commander (#318), newest first,
   * from the Commander-POV-delayed `OfficerSnapshot` events. Display only.
   */
  import { officerLogLines } from '../../lib/officer-events';
  import type { Catalog, OfficerSnapshot, Scenario } from '../../lib/types';

  interface Props {
    catalog: Catalog;
    scenario: Scenario;
    officer: OfficerSnapshot | null;
  }

  let { catalog, scenario, officer }: Props = $props();

  const lines = $derived(officerLogLines(officer, catalog, scenario));
</script>

<section class="editor officer-card" data-testid="officer-event-log">
  <p class="eyebrow">REPORTS FROM THE LINE ({lines.length})</p>
  {#if lines.length === 0}
    <p class="log-empty">
      Nothing reported yet: no disobedience, plan changes, undelivered orders, changes of command,
      or squads breaking, rallying or surrendering.
    </p>
  {:else}
    <ol class="log-list">
      {#each lines as line (line.key)}
        <li class={line.tone} data-testid="officer-event-line">
          <time>{line.time}</time>
          <span>{line.text}</span>
        </li>
      {/each}
    </ol>
  {/if}
</section>

<style>
  .log-empty {
    font-size: 11px;
    color: #7d8172;
    margin-top: 6px;
  }
  .log-list {
    list-style: none;
    padding: 0;
    margin: 6px 0 0;
    display: grid;
    gap: 4px;
  }
  .log-list li {
    display: grid;
    grid-template-columns: 34px 1fr;
    gap: 6px;
    font-size: 11px;
    padding: 4px 6px;
    border-left: 3px solid #a5aa98;
    background: #f5f2e8;
  }
  .log-list li.disobey {
    border-left-color: #9e3d28;
  }
  .log-list li.undelivered {
    border-left-color: #b07d2b;
  }
  .log-list li.nerve {
    border-left-color: #c0502f;
  }
  .log-list li.plan {
    border-left-color: #3f6b55;
  }
  .log-list time {
    color: #7d8172;
    font-variant-numeric: tabular-nums;
  }
</style>
