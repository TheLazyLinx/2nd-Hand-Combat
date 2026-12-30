<script lang="ts">
  /**
   * The groups of squads the player made (#278): a button for each selects it again, and one makes a
   * group of the squads selected now. In the briefing and during a battle. Presentation only;
   * `OrderRecipients` holds the groups.
   */
  import { preferences } from '../preferences.svelte';
  import type { SquadChoice } from '../../lib/squad-selection';
  import { sameChoice } from '../../lib/squad-selection';
  import type { Scenario } from '../../lib/types';
  import type { OfficerOrders } from './officer-orders.svelte';

  interface Props {
    orders: OfficerOrders;
    scenario: Scenario;
    disabled?: boolean;
  }

  let { orders, scenario, disabled = false }: Props = $props();

  const prefix = $derived(preferences.value.digitsRecallGroups ? '' : 'Alt+');
  const names = ({ squads, officer }: SquadChoice) =>
    [
      ...squads.map((id) => scenario.groups.find((g) => g.id === id)?.name ?? `#${id}`),
      ...(officer ? ['your officer'] : []),
    ].join(', ');
</script>

<section class="editor officer-card" data-testid="squad-groups">
  <p class="eyebrow">GROUPS</p>
  {#each orders.squadGroups as group, i (i)}
    {#if group}
      <div class="group officer-row">
        <button
          class="pick"
          class:chosen={sameChoice(group, orders.choice)}
          aria-pressed={sameChoice(group, orders.choice)}
          title={`Select this group (${prefix}${i + 1})`}
          data-testid={`squad-group-${i + 1}`}
          {disabled}
          onclick={() => orders.recallGroup(i + 1)}
        >
          <strong>{prefix}{i + 1}</strong>
          {names(group)}
        </button>
        <button
          class="text-button"
          aria-label={`Break up group ${i + 1}`}
          data-testid={`squad-ungroup-${i + 1}`}
          onclick={() => orders.ungroup(i + 1)}
        >
          ×
        </button>
      </div>
    {/if}
  {/each}
  {#if !orders.squadGroups.some(Boolean)}
    <p class="muted">Select two or more squads, then group them to call them up together.</p>
  {/if}
  <div class="officer-row">
    <button
      data-testid="squad-group-make"
      disabled={disabled || !orders.canGroup}
      title="Make a group of the selected squads (G)"
      onclick={() => orders.groupSelected()}
    >
      Group selected squads
    </button>
  </div>
</section>

<style>
  .group {
    grid-template-columns: minmax(0, 1fr) auto;
    margin-bottom: 4px;
  }
  .pick {
    flex: 1;
    min-width: 0;
    text-align: left;
  }
  .chosen {
    outline: 1px solid currentColor;
  }
  .muted {
    margin: 0 0 6px;
    font-size: 11px;
  }
</style>
