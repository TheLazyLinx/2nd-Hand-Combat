<script lang="ts">
  /**
   * Skirmish setup card for the selected heavy MG: which squad crews it (squads of its faction,
   * nearest first, with distance), whether that squad can reach it under Rust's crew rules, its
   * facing (turned in steps), starting ammunition, and Remove. Reports edits through callbacks;
   * Rust validates every change.
   */
  import { factionName } from '../../lib/factions';
  import Icon from '../Icon.svelte';
  import { formatDecimal, formatWhole } from '../../lib/format';
  import { crewCandidates, gunsOf } from '../../lib/guns';
  import { compassBearing } from '../../lib/live-status';
  import type { Catalog, Scenario } from '../../lib/types';

  interface Props {
    catalog: Catalog;
    scenario: Scenario;
    gunId: number;
    busy: boolean;
    onCrew: (groupId: number | null) => void;
    onTurn: (deltaRad: number) => void;
    onRemove: () => void;
    onClose: () => void;
  }

  let { catalog, scenario, gunId, busy, onCrew, onTurn, onRemove, onClose }: Props = $props();

  const TURN_STEP_RAD = Math.PI / 12;

  const gun = $derived(gunsOf(scenario).find((m) => m.id === gunId) ?? null);
  const definition = $derived(
    catalog.emplacedWeapons.find((d) => d.id === gun?.definitionId) ?? null,
  );
  const faction = $derived(gun?.initialFaction ?? null);
  const candidates = $derived(
    gun && faction !== null ? crewCandidates(scenario, faction, gun.position) : [],
  );
  const crew = $derived(candidates.find((c) => c.groupId === gun?.assignedGroup) ?? null);
  const bearing = $derived(gun ? compassBearing(gun.facingRad) : 0);
  const radius = $derived(formatWhole(catalog.gunCrewRadius));
</script>

{#if gun}
  <section class="selection-card" data-testid="gun-card">
    <div class="editor-title">
      <div>
        <p class="eyebrow">
          {gun?.definitionId === 'canon-75' || gun?.definitionId === 'fk-77'
            ? 'FIELD GUN'
            : 'HEAVY MG'}
        </p>
        <h3>{definition?.name ?? gun.definitionId}</h3>
        <p class="editor-subtitle">
          {faction === null ? 'Unclaimed' : factionName(scenario.factions, faction)}
          {definition ? ` · ${definition.mountName}` : ''} · {gun.ammoRounds} rounds
        </p>
      </div>
      <button class="text-button" onclick={onClose} aria-label="Clear selection">
        <Icon name="close" size={14} />
      </button>
    </div>
    <label class="selection-field">
      Crewed by <select
        data-testid="gun-crew"
        disabled={busy || faction === null}
        value={gun.assignedGroup === undefined ? '' : String(gun.assignedGroup)}
        onchange={(e) => {
          const value = e.currentTarget.value;
          onCrew(value === '' ? null : Number(value));
        }}
      >
        <option value="">Any soldier who reaches it</option>
        {#each candidates as c (c.groupId)}<option value={String(c.groupId)}>
            {c.name} · {formatWhole(c.distance)} m{c.distance > catalog.gunCrewRadius
              ? ' (too far)'
              : ''}
          </option>{/each}
      </select>
    </label>
    <p class="selection-hint" data-testid="gun-crew-note">
      {#if gun.assignedGroup === undefined}
        No squad is assigned: the first friendly soldier within {formatDecimal(
          catalog.gunPickupRadius,
          1,
        )} m takes it up.
      {:else if !crew}
        Its squad has no soldiers left; reassign it.
      {:else if crew.distance > catalog.gunCrewRadius}
        No soldier of {crew.name} is within {radius} m, so none will go to it. Move the gun or the squad
        closer.
      {:else}
        Soldiers of {crew.name} within {radius} m walk to it and crew it.
      {/if}
    </p>
    <div class="selection-actions">
      <button
        disabled={busy}
        aria-label="Turn left"
        title="Turn left 15°"
        onclick={() => onTurn(-TURN_STEP_RAD)}
      >
        &#10226;
      </button>
      <span class="gun-bearing" data-testid="gun-bearing">Facing {bearing}°</span>
      <button
        disabled={busy}
        aria-label="Turn right"
        title="Turn right 15° (R turns 45°)"
        onclick={() => onTurn(TURN_STEP_RAD)}
      >
        &#10227;
      </button>
      <button class="danger" data-testid="remove-gun" disabled={busy} onclick={onRemove}>
        Remove <kbd>Del</kbd>
      </button>
    </div>
  </section>
{/if}

<style>
  .selection-hint {
    margin: 8px 0 0;
    font-size: 11px;
    line-height: 1.45;
    color: #5f6553;
  }
  .gun-bearing {
    align-self: center;
    font-size: 12px;
    font-weight: 700;
    color: #46503c;
  }
</style>
