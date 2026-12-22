<script lang="ts">
  /**
   * Officer Mode command briefing (ADR 0021 Part B, §12; ADR 0024 §1): scenario, command
   * faction, starting commander and their experience, and the All-seeing viewer opt-in (starts
   * as the scenario sets it, else off). Edits briefing choices only; `OfficerMode` folds them into the
   * scenario for Rust.
   */
  import { unitDefinition } from '../../lib/factions';
  import { defaultCommanderForFaction } from '../../lib/officer-setup';
  import SeedField from '../SeedField.svelte';
  import type { SavedScenario } from '../../lib/scenario-library';
  import type { Catalog, OfficerExperience, Scenario } from '../../lib/types';

  interface Props {
    catalog: Catalog;
    saved: SavedScenario[];
    scenario: Scenario;
    scenarioKey: string;
    playerFaction: number;
    commanderUnitId: number | null;
    allowAllSeeingViewer: boolean;
    commanderExperience: OfficerExperience | null;
    onScenarioKey: (key: string) => void;
    onSeed: (seed: number | null) => void;
    onFaction: (factionId: number) => void;
    onCommander: (unitId: number | null) => void;
    onAllowAllSeeing: (allow: boolean) => void;
    onCommanderExperience: (experience: OfficerExperience | null) => void;
  }

  let {
    catalog,
    saved,
    scenario,
    scenarioKey,
    playerFaction,
    commanderUnitId,
    allowAllSeeingViewer,
    commanderExperience,
    onScenarioKey,
    onSeed,
    onFaction,
    onCommander,
    onAllowAllSeeing,
    onCommanderExperience,
  }: Props = $props();

  const playerUnits = $derived(scenario.units.filter((u) => u.faction === playerFaction));
  const authoredExperience = $derived.by(() => {
    const id = commanderUnitId ?? defaultCommanderForFaction(scenario, playerFaction);
    return scenario.units.find((u) => u.id === id)?.officerExperience ?? 'regular';
  });
  const EXPERIENCE: readonly OfficerExperience[] = ['green', 'regular', 'veteran', 'master'];
  const title = (e: OfficerExperience) => e[0].toUpperCase() + e.slice(1);
</script>

<div class="sidebar-head">
  <p class="eyebrow">COMMAND BRIEFING</p>
  <h2>Officer Mode</h2>
  <p>Command from a single physical officer on the map with real voice and messenger delays.</p>
</div>
<section class="editor" data-testid="officer-setup">
  <label>
    Scenario
    <select
      data-testid="officer-scenario-select"
      value={scenarioKey}
      onchange={(e) => onScenarioKey(e.currentTarget.value)}
    >
      {#if catalog.scenarios.length}
        <optgroup label="Built-in scenarios">
          {#each catalog.scenarios as preset (preset.id)}
            <option value={`scenario:${preset.id}`}>{preset.name}</option>
          {/each}
        </optgroup>
      {/if}
      {#if saved.length}
        <optgroup label="My scenarios">
          {#each saved as entry (entry.id)}
            <option value={`saved:${entry.id}`}>{entry.document.name}</option>
          {/each}
        </optgroup>
      {/if}
    </select>
  </label>

  <label>
    Command faction
    <select
      data-testid="officer-faction-select"
      value={String(playerFaction)}
      onchange={(e) => onFaction(Number(e.currentTarget.value))}
    >
      {#each scenario.factions as f (f.id)}
        <option value={String(f.id)}>{f.name}</option>
      {/each}
    </select>
  </label>

  <label>
    Starting commander
    <select
      data-testid="officer-commander-select"
      value={commanderUnitId === null ? '' : String(commanderUnitId)}
      onchange={(e) => onCommander(e.currentTarget.value ? Number(e.currentTarget.value) : null)}
    >
      <option value="">Auto (root command)</option>
      {#each playerUnits as u (u.id)}
        <option value={String(u.id)}>
          #{u.id}
          {unitDefinition(catalog, u.definitionId).name}
        </option>
      {/each}
    </select>
  </label>

  <label>
    Commander experience
    <select
      data-testid="officer-experience-select"
      value={commanderExperience ?? ''}
      onchange={(e) =>
        onCommanderExperience((e.currentTarget.value as OfficerExperience | '') || null)}
    >
      <option value="">As authored ({title(authoredExperience)})</option>
      {#each EXPERIENCE as exp (exp)}
        <option value={exp}>{title(exp)}</option>
      {/each}
    </select>
  </label>

  <label class="opt-check">
    <input
      type="checkbox"
      data-testid="officer-allow-all-seeing"
      checked={allowAllSeeingViewer}
      onchange={(e) => onAllowAllSeeing(e.currentTarget.checked)}
    />
    Allow All-seeing viewer
  </label>
  <div class="seed">
    <SeedField seed={scenario.seed} {onSeed} />
    <small>
      The same seed, setup and orders give the same battle. It is kept until you change it.
    </small>
  </div>
</section>

<style>
  .seed {
    display: grid;
    gap: 6px;
    margin-top: 14px;
  }
  .seed small {
    font-size: 11px;
    color: var(--ink-muted);
  }
  .opt-check {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 14px;
    justify-content: flex-start;
  }
</style>
