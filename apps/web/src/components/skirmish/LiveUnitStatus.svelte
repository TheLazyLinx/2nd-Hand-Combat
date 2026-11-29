<script lang="ts">
  /** Live soldier terrain status and inventory/sustainment readout during an active battle. */
  import { unitDefinition } from '../../lib/factions';
  import type { Catalog, UnitPlacement, UnitSnapshot } from '../../lib/types';
  import InventoryDisplay from '../InventoryDisplay.svelte';

  interface Props {
    catalog: Catalog;
    unit: UnitPlacement;
    state: UnitSnapshot;
  }

  let { catalog, unit, state }: Props = $props();
</script>

<section class="editor" data-testid="unit-terrain-status">
  <h3>{unitDefinition(catalog, unit.definitionId).name} #{unit.id}</h3>
  <p>
    {state.terrain.surface} | elevation {state.terrain.elevation.toFixed(1)} m | Actual movement x{state.terrain.movementMultiplier.toFixed(
      2,
    )}
  </p>
  <p>
    {state.terrain.revealed ? 'Revealed' : 'Not revealed'} | {state.terrain.protection === null
      ? 'No current target'
      : `${Math.round(state.terrain.protection * 100)}% directional protection against target #${state.targetId}`}
  </p>
  {#if state.morale}
    <p data-testid="unit-morale">
      Morale: {state.morale.state} ({Math.round(state.morale.morale)}) | Suppression {Math.round(
        state.morale.suppression,
      )} | Exertion {Math.round(state.morale.exertion)} | {state.morale.stance}
    </p>
  {/if}
  <div class="contacts-panel" data-testid="unit-contacts">
    <strong>Known contacts ({state.contacts.length})</strong>
    {#if state.contacts.length === 0}
      <p class="contacts-empty">No known contacts</p>
    {:else}
      <ul class="contacts-list">
        {#each state.contacts as contact (contact.enemyId)}
          <li data-testid={`contact-${contact.enemyId}`}>
            <span class="contact-id">Enemy #{contact.enemyId}</span>
            <span class="source-tag" data-testid={`contact-source-${contact.enemyId}`}>
              {contact.source === 'seen'
                ? 'Seen'
                : `Reported (${contact.hops} ${contact.hops === 1 ? 'hop' : 'hops'}, ±${contact.errorRadius.toFixed(1)} m)`}
            </span>
            <small>
              {contact.ageSeconds.toFixed(1)}s ago · ({contact.position.x.toFixed(1)}, {contact.position.y.toFixed(
                1,
              )})
            </small>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
</section>
<InventoryDisplay {catalog} inventory={state.inventory} live={state} />
