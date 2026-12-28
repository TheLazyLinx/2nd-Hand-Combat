<script lang="ts">
  /**
   * The briefing's choices about the player's officer (ADR 0021 Part B, ADR 0024 §1): who he is, his
   * experience, the All-seeing viewer opt-in and the seed. Edits the choices only.
   */
  import { unitDefinition } from '../../lib/factions';
  import { defaultCommanderForFaction } from '../../lib/officer-setup';
  import type { Catalog, OfficerExperience, Scenario } from '../../lib/types';
  import SeedField from '../SeedField.svelte';

  interface Props {
    catalog: Catalog;
    scenario: Scenario;
    playerFaction: number;
    commanderUnitId: number | null;
    allowAllSeeingViewer: boolean;
    commanderExperience: OfficerExperience | null;
    onSeed: (seed: number | null) => void;
    onCommander: (unitId: number | null) => void;
    onAllowAllSeeing: (allow: boolean) => void;
    onCommanderExperience: (experience: OfficerExperience | null) => void;
  }

  let {
    catalog,
    scenario,
    playerFaction,
    commanderUnitId,
    allowAllSeeingViewer,
    commanderExperience,
    onSeed,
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
