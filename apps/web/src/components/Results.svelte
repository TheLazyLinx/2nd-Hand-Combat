<script lang="ts">
  /**
   * After-action report content: winner or draw, why the battle ended, its
   * mm:ss duration, each side's final composition as a stacked bar with a labelled count per part,
   * its survivors able to fight, unhurt and wounded, who broke and rallied, why a side with men left
   * lost a rout, its rounds fired and shot hit rate, and objective control visible to this viewer. Every figure is
   * Rust's (`BattleResult`, final frame); colour is never the only signal, since each bar segment
   * has a labelled count beside it. Rendered inside `ResultsModal`.
   */
  import {
    beatenNote,
    composition,
    headline,
    moraleHistory,
    objectiveHolders,
    reasonLabel,
    shotHitRate,
    survivorTotals,
  } from '../lib/after-action';
  import { factionColorHex, factionById, factionName } from '../lib/factions';
  import { formatDuration } from '../lib/format';
  import type {
    BattleResult,
    FactionDefinition,
    ObjectiveZoneDefinition,
    ObjectiveZoneSnapshot,
  } from '../lib/types';

  interface Props {
    result: BattleResult;
    /** The seed the battle ran on. */
    seed?: number;
    factions: FactionDefinition[];
    /** The scenario's objective zones and their final state; no section without zones. */
    zones?: readonly ObjectiveZoneDefinition[];
    lastKnown: boolean;
    zoneState?: readonly ObjectiveZoneSnapshot[];
    /** Id of the headline, for the dialog's `aria-labelledby`. */
    headingId?: string;
  }

  let {
    result,
    seed,
    factions,
    lastKnown,
    zones = [],
    zoneState = [],
    headingId,
  }: Props = $props();

  const holders = $derived(objectiveHolders(zones, zoneState));
</script>

<section class="result">
  <p class="eyebrow">AFTER ACTION REPORT</p>
  <h2 id={headingId}>
    {result.winner === null ? 'Draw' : `${factionName(factions, result.winner)} wins`}
  </h2>
  <p>
    {reasonLabel(result)} &middot;
    <span data-testid="result-duration">Duration {formatDuration(result.elapsed)}</span>
  </p>
  {#if seed !== undefined}<p data-testid="result-seed">
      Seed {seed}. The next battle keeps it unless you change it in the setup.
    </p>{/if}
  <div class="result-sides">
    {#each result.factions as entry (entry.faction)}
      {@const def = factionById(factions, entry.faction)}
      {@const name = factionName(factions, entry.faction)}
      {@const parts = composition(entry)}
      {@const rate = shotHitRate(entry)}
      {@const totals = survivorTotals(entry)}
      {@const history = moraleHistory(entry)}
      {@const beaten = beatenNote(result, entry)}
      <div class="result-side" data-testid={`aar-faction-${entry.faction}`}>
        <strong>
          {#if def}<i class="dot" style={`background:${factionColorHex(def.color)}`}></i>{/if}
          {name}
          <small data-testid={`aar-headline-${entry.faction}`}>{headline(entry)}</small>
        </strong>
        <div class="composition-bar" aria-hidden="true">
          {#each parts as part (part.key)}{#if part.count > 0}<span
                class={`segment ${part.key}`}
                style={`flex-grow:${part.count}`}
              ></span>{/if}{/each}
        </div>
        <ul class="composition" aria-label={`${name} at the end of the battle`}>
          {#each parts as part (part.key)}
            <li data-testid={`aar-${part.key}-${entry.faction}`}>
              <i class={`swatch ${part.key}`}></i>{part.label} <b>{part.count}</b>
            </li>
          {/each}
        </ul>
        <p class="totals" data-testid={`aar-totals-${entry.faction}`}>
          Able to fight {totals.effective} · Unhurt {totals.unhurt} · Walking wounded {totals.walkingWounded}
        </p>
        {#if beaten}<p class="beaten" data-testid={`aar-beaten-${entry.faction}`}>{beaten}</p>{/if}
        {#if history}<p class="history" data-testid={`aar-history-${entry.faction}`}>
            {history}
          </p>{/if}
        <p class="shots" data-testid={`aar-shots-${entry.faction}`}>
          {rate === null
            ? 'No shots fired'
            : `${entry.shotsFired} shots fired · Shot hit rate ${rate}% (${entry.hitsLanded} hits)`}{entry.friendlyFireHits >
          0
            ? ` · ${entry.friendlyFireHits} friendly-fire hits`
            : ''}
        </p>
      </div>
    {/each}
  </div>
  {#if holders.length > 0}
    <h3>{lastKnown ? 'Last known objective control' : 'Objectives held'}</h3>
    <ul class="objectives" data-testid="aar-objectives">
      {#each holders as zone (zone.id)}
        <li>
          {zone.name}:
          <b>
            {zone.owner === null
              ? lastKnown
                ? 'No confirmed holder'
                : 'Unheld'
              : factionName(factions, zone.owner)}
          </b>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .result-sides {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: 18px 28px;
    margin-top: 16px;
  }
  .result-side strong {
    display: block;
    font-size: 13px;
  }
  .result-side strong small {
    margin-left: 4px;
    font-weight: 400;
    color: var(--ink-muted);
  }
  .composition-bar {
    display: flex;
    height: 12px;
    margin: 8px 0 6px;
    border: 1px solid var(--line);
    background: var(--surface-sunken);
  }
  .composition {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 2px 12px;
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: 11px;
    color: var(--ink);
  }
  .composition b {
    margin-left: 4px;
  }
  .swatch {
    display: inline-block;
    width: 9px;
    height: 9px;
    margin-right: 5px;
    vertical-align: -1px;
  }
  .fit {
    background: var(--tone-steady);
  }
  .shaken {
    background: var(--tone-shaken);
  }
  .broken {
    background: repeating-linear-gradient(
      45deg,
      var(--tone-broken) 0 3px,
      var(--surface-card) 3px 6px
    );
  }
  .wia {
    background: var(--tone-pinned);
  }
  .kia {
    background: var(--tone-broken);
  }
  .surrendered {
    background: var(--ink-muted);
  }
  .fled {
    background: repeating-linear-gradient(
      45deg,
      var(--line-strong) 0 3px,
      var(--surface-card) 3px 6px
    );
  }
  .result .shots,
  .result .totals,
  .result .history,
  .result .beaten {
    margin: 8px 0 0;
    color: var(--ink);
  }
  .result .beaten {
    font-weight: 600;
  }
  .result h3 {
    margin: 18px 0 6px;
    font-size: 11px;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--ink-muted);
  }
  .objectives {
    margin: 0;
    padding-left: 16px;
    font-size: 12px;
  }
</style>
