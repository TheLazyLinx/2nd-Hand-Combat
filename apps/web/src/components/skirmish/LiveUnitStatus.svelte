<script lang="ts">
  /**
   * Live soldier inspector: a header strip (name, id, squad, behaviour and
   * injury badges with bleeding and wound tags), meters for condition, morale, suppression and
   * exertion, chips for posture, the ready weapon, field dressing or rifle-pit work and the
   * ground he stands on, then his known contacts and inventory. What fog of war withholds
   * (morale, weapon, posture, work, kit) is left out, never shown as zero, and withheld contacts
   * are said to be unknown.
   */
  import { behaviorLabel, unitDefinition } from '../../lib/factions';
  import { formatFixed, formatHp, formatWhole } from '../../lib/format';
  import type { Posture } from '../../lib/live-frame';
  import {
    fieldworkReadout,
    HIT_ZONE_LABELS,
    INJURY_LABELS,
    INJURY_TONES,
    levelTone,
    MORALE_LABELS,
    MORALE_TONES,
    NON_BATTLE_LABELS,
    POSTURE_LABELS,
    terrainReadout,
    weaponReadout,
  } from '../../lib/live-status';
  import { reportAgeText } from '../../lib/report-age';
  import type { Catalog, UnitPlacement, UnitSnapshot } from '../../lib/types';
  import InventoryDisplay from '../InventoryDisplay.svelte';
  import StatMeter from '../StatMeter.svelte';

  interface Props {
    catalog: Catalog;
    unit: UnitPlacement;
    state: UnitSnapshot;
    /** His squad's name, `null` when he has none. */
    squad?: string | null;
    /** His live posture, `null` when the frame keeps it private or he is down. */
    posture?: Posture | null;
    inventoryPending?: boolean;
    /** The viewer is not told whom he has seen or heard of. */
    contactsWithheld?: boolean;
    /** Seconds since he was last seen or reported; `null` when he is seen now. */
    reportAge?: number | null;
  }

  let {
    catalog,
    unit,
    state,
    squad = null,
    posture = null,
    inventoryPending = false,
    contactsWithheld = false,
    reportAge = null,
  }: Props = $props();

  const vitals = $derived(state.vitals);
  const morale = $derived(state.morale);
  const weapon = $derived(state.weapon ? weaponReadout(catalog, state.weapon) : null);
  const work = $derived(state.fieldwork ? fieldworkReadout(state.fieldwork) : null);
</script>

<section class="editor live-status" data-testid="unit-terrain-status">
  <header class="live-head">
    <h3>
      {unitDefinition(catalog, unit.definitionId).name} <small class="live-id">#{unit.id}</small>
    </h3>
    {#if squad}<p class="live-sub" data-testid="unit-squad">{squad}</p>{/if}
    {#if reportAge !== null}
      <p class="live-sub" data-testid="unit-report-age">
        Out of your sight. Last known {reportAgeText(reportAge)}.
      </p>
    {/if}
    <div class="badge-row">
      <span class="badge" data-testid="unit-behavior">
        <span class="sr-only">Status:</span>
        {behaviorLabel(state.behavior)}
      </span>
      {#if vitals}
        <span class={`badge tone-${INJURY_TONES[vitals.injury]}`} data-testid="unit-injury">
          {INJURY_LABELS[vitals.injury]}
        </span>
        {#if vitals.bleeding}
          <span class="pill tone-broken" data-testid="unit-bleeding">Bleeding</span>
        {:else if vitals.stabilized}
          <span class="pill" data-testid="unit-stabilized">Stabilized</span>
        {/if}
        {#if vitals.lastHitZone}<span class="tag">{HIT_ZONE_LABELS[vitals.lastHitZone]}</span>{/if}
        {#if vitals.nonBattleCondition}
          <span class="tag">{NON_BATTLE_LABELS[vitals.nonBattleCondition]}</span>
        {/if}
      {/if}
    </div>
  </header>

  {#if vitals || morale}
    <div class="meter-grid">
      {#if vitals}
        <StatMeter
          testid="unit-vitals"
          label="Condition"
          value={vitals.condition}
          display={`${formatHp(vitals.condition)}%`}
          tone={levelTone(vitals.condition, false)}
        />
      {/if}
      {#if morale}
        <StatMeter
          testid="unit-morale"
          label="Morale"
          value={morale.morale}
          display={`${MORALE_LABELS[morale.state]} · ${formatWhole(morale.morale)}`}
          tone={MORALE_TONES[morale.state]}
        />
        <StatMeter
          testid="unit-suppression"
          label="Suppression"
          value={morale.suppression}
          display={formatWhole(morale.suppression)}
          tone={levelTone(morale.suppression, true)}
        />
        <StatMeter
          testid="unit-exertion"
          label="Exertion"
          value={morale.exertion}
          display={formatWhole(morale.exertion)}
          tone={levelTone(morale.exertion, true)}
        />
      {/if}
    </div>
  {/if}

  <ul class="chip-list">
    {#if posture}
      <li class="chip" data-testid="unit-posture">
        <span class="chip-label">Posture</span>{POSTURE_LABELS[posture]}
      </li>
    {/if}
    {#if weapon}
      <li class="chip" data-testid="unit-weapon-status">
        <span class="chip-label">Weapon</span>{weapon.text}
        {#if weapon.tag}<span class="tag">{weapon.tag}</span>{/if}
      </li>
    {/if}
    {#if work}
      <li class="chip" data-testid="unit-fieldwork">
        <span class="chip-label">Work</span>{work.text}
        {#if work.tag}<span class="tag">{work.tag}</span>{/if}
      </li>
    {/if}
    <li class="chip" data-testid="unit-terrain">
      <span class="chip-label">Ground</span>{terrainReadout(catalog, state.terrain)}
      <span class={`tag ${state.terrain.revealed ? 'tone-pinned' : ''}`}>
        {state.terrain.revealed ? 'Revealed' : 'Not revealed'}
      </span>
    </li>
  </ul>

  <div class="contacts-panel" data-testid="unit-contacts">
    <strong>Known contacts{contactsWithheld ? '' : ` (${state.contacts.length})`}</strong>
    {#if contactsWithheld}
      <p class="contacts-empty">Not known to you</p>
    {:else if state.contacts.length === 0}
      <p class="contacts-empty">No known contacts</p>
    {:else}
      <ul class="contacts-list">
        {#each state.contacts as contact (contact.enemyId)}
          <li data-testid={`contact-${contact.enemyId}`}>
            <span class="contact-id">Enemy #{contact.enemyId}</span>
            <span class="source-tag" data-testid={`contact-source-${contact.enemyId}`}>
              {contact.source === 'seen'
                ? 'Seen'
                : `Reported (${contact.hops} ${contact.hops === 1 ? 'hop' : 'hops'}, ±${formatFixed(contact.errorRadius, 1)} m)`}
            </span>
            <small>
              {formatFixed(contact.ageSeconds, 1)}s ago · ({formatFixed(contact.position.x, 1)}, {formatFixed(
                contact.position.y,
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
