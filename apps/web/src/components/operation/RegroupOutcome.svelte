<script lang="ts">
  /**
   * Left dock in the break: how the first battle ended, whether there is a second and why, how many
   * men can fight it, what the break does and does not do for them, and how the map moved. Takes
   * focus when the break opens. It shows no table of both sides' losses, whoever watches.
   */
  import { onMount } from 'svelte';
  import { reasonLabel } from '../../lib/after-action';
  import { factionName } from '../../lib/factions';
  import { formatDuration } from '../../lib/format';
  import { fitMen } from '../../lib/regroup';
  import { commandWords, counted, shiftWords, verdictWords } from '../../lib/regroup-words';
  import type { OperationSetup, RegroupReport } from '../../lib/types';

  interface Props {
    setup: OperationSetup;
    report: RegroupReport;
    /** The squad the player watched, when it has nobody left and his side is shown instead. */
    lostSquad: string | null;
  }

  let { setup, report, lostSquad }: Props = $props();

  const words = $derived(verdictWords(report.verdict));
  const fit = $derived(fitMen(report).length);
  const fresh = $derived(
    report.deployment?.units.filter(
      (u) => u.group !== undefined && report.reinforcements.includes(u.group),
    ).length ?? 0,
  );
  const winner = $derived(report.result.winner);
  const command = $derived(commandWords(setup, report));
  const shift = $derived(shiftWords(report.mapShift));

  let heading = $state<HTMLHeadingElement>();
  onMount(() => heading?.focus());
</script>

<section class="regroup" data-testid="regroup-outcome">
  <p class="eyebrow">BETWEEN THE BATTLES</p>
  <h2 bind:this={heading} tabindex="-1">{words.title}</h2>
  {#if report.men.length > 0}<p class="fit" data-testid="men-fit">
      <b>{fit}</b> of {report.men.length} men fit to fight{#if fresh > 0}<span>
          , and {counted(fresh, 'fresh man', 'fresh men')} joining them
        </span>{/if}
    </p>{/if}
  <p data-testid="regroup-reason">{words.reason}</p>
  <p data-testid="first-result">
    First battle: {winner === null
      ? 'nobody won'
      : `${factionName(setup.first.factions, winner)} won`}. {reasonLabel(report.result)} after {formatDuration(
      report.result.elapsed,
    )}.
  </p>
  {#if command}<p data-testid="regroup-commander">{command}</p>{/if}
  {#if lostSquad}<p role="status" data-testid="lost-view">
      {lostSquad} has nobody left to watch. You now see what your whole side sees.
    </p>{/if}
  {#if report.deployment}
    {#if setup.lateGroups.length > 0}<p data-testid="time-warning">
        The longer the first battle takes, the more men the enemy brings to the second.
      </p>{/if}
    {#if shift}<p data-testid="map-shift">{shift}</p>{/if}
    <h3>What the break does</h3>
    <ul>
      <li>The men calm down, and their squad's losses weigh less on them.</li>
      <li>They finish reloading and dressing wounds, but nobody heals.</li>
      <li>No ammunition comes up. Each man has the rounds he has left.</li>
    </ul>
  {/if}
</section>

<style>
  .regroup {
    padding: 16px;
    font-size: 12px;
    line-height: 1.5;
  }
  h2 {
    margin: 4px 0 8px;
    font-size: 22px;
  }
  h2:focus {
    outline: none;
  }
  h3 {
    margin: 16px 0 4px;
    font-size: 11px;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--ink-muted);
  }
  p {
    margin: 0 0 8px;
  }
  .fit {
    font-size: 14px;
  }
  .fit b {
    font-size: 26px;
  }
  ul {
    margin: 0;
    padding-left: 16px;
  }
</style>
