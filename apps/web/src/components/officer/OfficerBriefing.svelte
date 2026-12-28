<script lang="ts">
  /**
   * Officer Mode command briefing (ADR 0021 Part B, §12): the scenario or linked battles, the command
   * faction, and the choices about the officer (`OfficerCommander`), which start as the scenario sets
   * them. Edits briefing choices only; `OfficerMode` folds them into the scenario for Rust.
   */
  import type { SavedScenario } from '../../lib/scenario-library';
  import type { Catalog, OfficerExperience, Scenario } from '../../lib/types';
  import OfficerCommander from './OfficerCommander.svelte';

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
      {#if catalog.operations.length}
        <optgroup label="Linked battles">
          {#each catalog.operations as preset (preset.id)}
            <option value={`operation:${preset.id}`}>{preset.name}</option>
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

  <OfficerCommander
    {catalog}
    {scenario}
    {playerFaction}
    {commanderUnitId}
    {allowAllSeeingViewer}
    {commanderExperience}
    {onSeed}
    {onCommander}
    {onAllowAllSeeing}
    {onCommanderExperience}
  />
</section>
