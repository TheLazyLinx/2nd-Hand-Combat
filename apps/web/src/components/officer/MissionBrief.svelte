<script lang="ts">
  /** Authored objectives and starting ownership only. Never read hidden enemy positions. */
  import { formatDuration } from '../../lib/format';
  import type { Scenario, Point } from '../../lib/types';

  let {
    scenario,
    faction,
    onLocate,
  }: { scenario: Scenario; faction: number; onLocate: (point: Point) => void } = $props();
</script>

<section class="sidebar-head" data-testid="mission-brief">
  <p class="eyebrow">
    MISSION · {scenario.timeLimit === null ? 'NO TIME LIMIT' : formatDuration(scenario.timeLimit)}
  </p>
  <h2>{scenario.factions.find((f) => f.id === faction)?.name}</h2>
  {#each scenario.objectiveZones as zone, i (zone.id)}
    {@const shape = zone.shape}
    <button
      onclick={() =>
        onLocate(
          shape.kind === 'circle'
            ? shape.center
            : { x: shape.x + shape.width / 2, y: shape.y + shape.height / 2 },
        )}
    >
      <strong>{i + 1} · {zone.initialOwner === faction ? 'Defend' : 'Take'} {zone.name}</strong>
      <small>Centre map</small>
    </button>
  {:else}
    <p>Break the opposing force while keeping your own men in the fight.</p>
  {/each}
</section>

<style>
  button {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    width: 100%;
    padding: 10px;
    text-align: left;
    background: var(--surface-card);
    color: var(--ink);
    border: 1px solid var(--line);
    margin-top: 8px;
  }
  small {
    flex: none;
    color: var(--accent-dark, #884024);
  }
</style>
