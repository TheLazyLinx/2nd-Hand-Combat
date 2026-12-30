<script lang="ts">
  /**
   * Officer Mode squad strip, above the order buttons: one row per squad of
   * the commander's in command order, with fit/total soldiers, a state pill whose colour always
   * comes with its word (Steady, Wary, Shaken, Pinned, Broken), how old that word is when the officer
   * does not see the squad himself, and its order line, then a pill for the
   * soldiers within voice. A click makes a squad (or the voice) the order recipient, keeping the
   * Recipient select in step; Shift-click adds or removes a further squad; a double-click centres
   * the map on the squad. Presentation only; `OfficerOrders` holds the choice.
   */
  import type { StripRow } from '../../lib/officer-strip';
  import { reportAgeText } from '../../lib/report-age';

  interface Props {
    rows: StripRow[];
    /** `nearby` or `group:<id>`, as `OfficerOrders.selectedTarget`. */
    selectedTarget: string;
    extraGroups: readonly number[];
    affected: ReadonlySet<number>;
    disabled: boolean;
    onSelect: (target: string) => void;
    onToggle: (groupId: number) => void;
    onCenter: (groupId: number) => void;
  }

  let {
    rows,
    selectedTarget,
    extraGroups,
    affected,
    disabled,
    onSelect,
    onToggle,
    onCenter,
  }: Props = $props();
</script>

<section class="editor officer-card squad-strip" data-testid="officer-squad-strip">
  <p class="eyebrow">YOUR SQUADS</p>
  <ul aria-label="Order recipients">
    {#each rows as row (row.groupId)}
      {@const chosen = selectedTarget === `group:${row.groupId}`}
      {@const extra = extraGroups.includes(row.groupId)}
      <li>
        <button
          class="strip-row"
          class:chosen
          class:extra
          class:included={!chosen && !extra && affected.has(row.groupId)}
          style={`padding-left:${8 + row.depth * 10}px`}
          aria-pressed={chosen || extra}
          title="Click: order this squad · Shift-click: add or remove it · Double-click: centre the map"
          data-testid={`squad-strip-${row.groupId}`}
          {disabled}
          onclick={(e) => (e.shiftKey ? onToggle(row.groupId) : onSelect(`group:${row.groupId}`))}
          ondblclick={() => onCenter(row.groupId)}
        >
          <span class="strip-head">
            <strong>{row.name}</strong>
            {#if row.status}<small
                class={`squad-status ${row.status.tone}`}
                data-testid={`squad-strip-state-${row.groupId}`}
              >
                {row.status.tone === 'unknown'
                  ? ''
                  : `${row.status.fit}/${row.status.total} · `}{row.status.label}
              </small>{/if}
          </span>
          {#if row.subordinates}<small class="strip-scope">
              HQ + {row.subordinates} subordinate {row.subordinates === 1 ? 'group' : 'groups'}
            </small>{/if}
          <span class="strip-head">
            <small class="strip-order" data-testid={`squad-strip-order-${row.groupId}`}>
              {row.order}
            </small>
            {#if row.status && row.status.reportAge !== null}<small
                class="strip-age"
                title="Out of your sight: as last seen or reported"
                data-testid={`squad-strip-age-${row.groupId}`}
              >
                {reportAgeText(row.status.reportAge)}
              </small>{/if}
          </span>
        </button>
      </li>
    {/each}
    <li>
      <button
        class="strip-row nearby"
        class:chosen={selectedTarget === 'nearby'}
        aria-pressed={selectedTarget === 'nearby'}
        data-testid="squad-strip-nearby"
        {disabled}
        onclick={() => onSelect('nearby')}
      >
        <strong>Nearby (voice)</strong>
        <small class="strip-order">Soldiers within the officer's voice</small>
      </button>
    </li>
  </ul>
</section>
