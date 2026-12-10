<script lang="ts">
  /** Live soldier behavior, weapon/magazine, morale, terrain, contact, and inventory readout. */
  import { behaviorLabel, unitDefinition } from '../../lib/factions';
  import type {
    Catalog,
    InjuryState,
    NonBattleCondition,
    UnitPlacement,
    UnitSnapshot,
  } from '../../lib/types';
  import InventoryDisplay from '../InventoryDisplay.svelte';

  interface Props {
    catalog: Catalog;
    unit: UnitPlacement;
    state: UnitSnapshot;
    inventoryPending?: boolean;
  }

  let { catalog, unit, state, inventoryPending = false }: Props = $props();

  const INJURY_LABELS: Record<InjuryState, string> = {
    healthy: 'Healthy',
    lightlyWounded: 'Walking wounded',
    incapacitated: 'Incapacitated (WIA)',
    killed: 'Killed (KIA)',
  };

  const NON_BATTLE_LABELS: Record<NonBattleCondition, string> = {
    dysentery: 'Dysentery',
    exhausted: 'Exhausted',
    chronicStress: 'Chronic stress',
  };

  function itemName(itemId: string | null): string {
    if (!itemId) return 'Unarmed';
    return catalog.items.find((item) => item.id === itemId)?.name ?? itemId;
  }
</script>

<section class="editor" data-testid="unit-terrain-status">
  <h3>{unitDefinition(catalog, unit.definitionId).name} #{unit.id}</h3>
  <p data-testid="unit-behavior">
    Status: {behaviorLabel(state.behavior)}
  </p>
  {#if state.vitals}
    <p data-testid="unit-vitals">
      Condition: {Math.round(state.vitals.condition)}% | {INJURY_LABELS[
        state.vitals.injury
      ]}{#if state.vitals.bleeding}
        &nbsp;(bleeding){:else if state.vitals.stabilized}
        &nbsp;(stabilized){/if}{#if state.vitals.lastHitZone}
        &nbsp;| Hit: {state.vitals.lastHitZone}{/if}{#if state.vitals.nonBattleCondition}
        &nbsp;| {NON_BATTLE_LABELS[state.vitals.nonBattleCondition]}{/if}
    </p>
  {/if}
  {#if state.weapon}
    <p data-testid="unit-weapon-status">
      {#if state.weapon.sheathing}Sheathing: {itemName(state.weapon.readyItemId)}…{:else}Ready: {itemName(
          state.weapon.readyItemId,
        )}{#if state.weapon.bladeDrawn}
          {state.weapon.switching
            ? ' (drawing…)'
            : ' (drawn)'}{/if}{/if}{#if state.weapon.magazineCapacity !== null}
        &nbsp;| Magazine: {state.weapon.magazineLoaded ?? 0} / {state.weapon
          .magazineCapacity}{#if state.weapon.reloading}
          (reloading…){/if}{/if}{#if state.weapon.fixedBayonet}
        &nbsp;| {state.weapon.switching && !state.weapon.bladeDrawn && !state.weapon.sheathing
          ? 'Fixing bayonet…'
          : `${itemName(state.weapon.fixedBayonet)} fixed`}{/if}
    </p>
  {/if}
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
{#if inventoryPending}
  <section class="editor inventory" data-testid="inventory">
    <h3>Inventory</h3>
    <p data-testid="inventory-pending">Loading live inventory…</p>
  </section>
{:else if state.inventory}
  <InventoryDisplay {catalog} inventory={state.inventory} live={state} />
{:else}
  <section class="editor inventory" data-testid="inventory">
    <h3>Inventory</h3>
    <p data-testid="inventory-withheld">Enemy kit and supplies are hidden by fog of war.</p>
  </section>
{/if}
