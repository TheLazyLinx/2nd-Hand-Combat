<script lang="ts">
  /**
   * Live heavy-MG inspector, shared by Skirmish and Officer Mode: the gun and
   * its mount, who holds it and which squad crews it, its state and trouble (jammed, clearing,
   * overheated, reloading), bearing and traverse, rounds and heat, rounds fired, and its crew with
   * gunner and loader marked (a click inspects the crewman). Reads only the frame's
   * `EmplacedWeaponSnapshot`; when fog of war masks a hostile gun's internals it says so rather
   * than showing blanks or zeroes, and when the gun drops out of sight it says that too. One of
   * the officer's own guns out of his sight is shown as last reported, with the report's age.
   */
  import type { CompactSnapshotView } from '../lib/compact-snapshot';
  import { factionName, unitDefinition } from '../lib/factions';
  import { formatWhole } from '../lib/format';
  import {
    compassBearing,
    gunStatusPills,
    levelTone,
    MOUNT_STATE_LABELS,
  } from '../lib/live-status';
  import { reportAgeSeconds, reportAgeText } from '../lib/report-age';
  import type { Catalog, Scenario } from '../lib/types';
  import Icon from './Icon.svelte';
  import StatMeter from './StatMeter.svelte';

  interface Props {
    catalog: Catalog;
    scenario: Scenario;
    frame: CompactSnapshotView | null;
    gunId: number;
    /** Inspect a crewman in place of the gun. */
    onSelectUnit: (id: number) => void;
    onClose?: () => void;
  }

  let { catalog, scenario, frame, gunId, onSelectUnit, onClose }: Props = $props();

  const gun = $derived(frame?.emplacedWeapons.find((m) => m.id === gunId) ?? null);
  const reportAge = $derived(gun && frame ? reportAgeSeconds(gun.knownTick, frame.tick) : null);
  const definition = $derived(
    catalog.emplacedWeapons.find((d) => d.id === gun?.definitionId) ?? null,
  );
  const squad = $derived(
    gun?.assignedGroup === null || gun?.assignedGroup === undefined
      ? null
      : (scenario.groups.find((g) => g.id === gun.assignedGroup)?.name ?? null),
  );
  const fieldGun = $derived(gun?.definitionId === 'canon-75' || gun?.definitionId === 'fk-77');
  const hidden = $derived(
    !!gun && gun.loadedRounds === null && gun.reserveRounds === null && gun.heat === null,
  );

  function crewName(id: number): string {
    const unit = scenario.units.find((u) => u.id === id);
    return unit ? unitDefinition(catalog, unit.definitionId).name : `Soldier`;
  }

  function role(id: number): string | null {
    if (id === gun?.gunnerId) return 'Gunner';
    if (id === gun?.loaderId) return 'Loader';
    return null;
  }
</script>

<section class="selection-card live-status" data-testid="live-gun-status">
  <header class="editor-title live-head">
    <div>
      <p class="eyebrow">{fieldGun ? 'FIELD GUN' : 'HEAVY MG'}</p>
      <h3>{definition?.name ?? 'Heavy MG'} <small class="live-id">#{gunId}</small></h3>
      {#if gun}
        <p class="live-sub" data-testid="gun-holder">
          {gun.faction === null ? 'Unclaimed' : factionName(scenario.factions, gun.faction)}
          {definition ? ` · ${definition.mountName}` : ''}{squad ? ` · ${squad}` : ''}
        </p>
      {/if}
      {#if reportAge !== null}
        <p class="live-sub" data-testid="gun-report-age">
          Out of your sight. Last known {reportAgeText(reportAge)}.
        </p>
      {/if}
    </div>
    {#if onClose}
      <button class="text-button" onclick={onClose} aria-label="Clear selection">
        <Icon name="close" size={14} />
      </button>
    {/if}
  </header>

  {#if !gun}
    <p class="live-sub" data-testid="gun-unseen">This gun is not in sight.</p>
  {:else}
    <div class="badge-row">
      <span class="badge" data-testid="gun-state">
        {gun.destroyed ? 'Destroyed' : MOUNT_STATE_LABELS[gun.state]}
      </span>
      {#each gunStatusPills(gun) as pill (pill)}
        <span class="pill tone-pinned" data-testid="gun-pill">{pill}</span>
      {/each}
    </div>

    <ul class="chip-list">
      <li class="chip" data-testid="gun-bearing-live">
        <span class="chip-label">Facing</span>{compassBearing(gun.facingRad)}° · traverse ±{formatWhole(
          (gun.traverseHalfArcRad * 180) / Math.PI,
        )}°
      </li>
      {#if gun.loadedRounds !== null || gun.reserveRounds !== null}
        <li class="chip" data-testid="gun-ammo">
          <span class="chip-label">{fieldGun ? 'Shells' : 'Ammo'}</span>{gun.loadedRounds ?? 0} / {definition?.feedCapacity ??
            '?'} loaded · {gun.reserveRounds ?? 0} in reserve
        </li>
      {/if}
      <li class="chip" data-testid="gun-shots">
        <span class="chip-label">Fired</span>{gun.shotsFired} rounds
      </li>
    </ul>

    {#if !fieldGun && !gun.destroyed && gun.heat !== null}
      <div class="meter-grid">
        <StatMeter
          testid="gun-heat"
          label="Heat"
          value={gun.heat}
          display={formatWhole(gun.heat)}
          tone={gun.overheated ? 'broken' : levelTone(gun.heat, true)}
        />
      </div>
    {/if}
    {#if hidden}
      <p class="selection-hint" data-testid="gun-internals-hidden">
        Internal status hidden by fog of war.
      </p>
    {/if}

    <div class="contacts-panel" data-testid="gun-crew-list">
      <strong>Crew ({gun.crewIds.length})</strong>
      {#if gun.crewIds.length === 0}
        <p class="contacts-empty">Nobody is serving the gun.</p>
      {:else}
        <ul class="contacts-list">
          {#each gun.crewIds as id (id)}
            {@const r = role(id)}
            <li>
              <button
                class="text-button crew-button"
                class:key-role={r !== null}
                data-testid={`gun-crew-${id}`}
                disabled={frame?.indexOf(id) === undefined}
                onclick={() => onSelectUnit(id)}
              >
                {crewName(id)} #{id}
              </button>
              {#if r}<span class="badge tone-steady">{r}</span>{/if}
            </li>
          {/each}
        </ul>
      {/if}
    </div>
  {/if}
</section>

<style>
  .selection-hint {
    margin: var(--space-2) 0 0;
    font-size: 11px;
    color: var(--ink-muted);
  }
  .crew-button {
    padding: 0;
    font-size: 11px;
    text-align: left;
    color: var(--ink);
  }
  .crew-button.key-role {
    font-weight: 700;
  }
</style>
