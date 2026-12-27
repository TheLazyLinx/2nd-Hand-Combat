<script lang="ts">
  /**
   * Strip above the map of two linked battles: camera, seed (before the first battle), who watches,
   * and the map Layers popover. Only the player's own squads are offered to watch, so the list gives
   * away nobody of the enemy. Presentation only.
   */
  import { orderedGroupsForFaction } from '../../lib/doctrine';
  import type { FactionDefinition, GroupDefinition, Viewer } from '../../lib/types';
  import Icon from '../Icon.svelte';
  import LayersPopover from '../LayersPopover.svelte';
  import SeedField from '../SeedField.svelte';

  interface Props {
    factions: FactionDefinition[];
    /** The player's side, and its squads that can be watched. */
    faction: number;
    squads: readonly GroupDefinition[];
    viewer: Viewer;
    seed: number;
    /** The first battle has not started, so its seed may change. */
    briefing: boolean;
    busy: boolean;
    onFit: () => void;
    onZoom: (factor: number) => void;
    onViewer: (viewer: Viewer) => void;
    onSeed: (seed: number | null) => void;
  }

  let {
    factions,
    faction,
    squads,
    viewer,
    seed,
    briefing,
    busy,
    onFit,
    onZoom,
    onViewer,
    onSeed,
  }: Props = $props();

  const watching = $derived(
    viewer.kind === 'faction'
      ? String(viewer.factionId)
      : viewer.kind === 'group'
        ? `squad:${viewer.groupId}`
        : 'all',
  );

  function chosen(value: string): Viewer {
    if (value === 'all') return { kind: 'allSeeing' };
    if (value.startsWith('squad:'))
      return { kind: 'group', groupId: Number(value.slice('squad:'.length)) };
    return { kind: 'faction', factionId: Number(value) };
  }
</script>

<div class="terrain-controls mission-strip">
  <span class="camera-buttons">
    <button aria-label="Fit map" title="Fit map" onclick={onFit}><Icon name="fit" /></button><button
      aria-label="Zoom in"
      title="Zoom in"
      onclick={() => onZoom(1.25)}
    >
      <Icon name="zoom-in" />
    </button><button aria-label="Zoom out" title="Zoom out" onclick={() => onZoom(0.8)}>
      <Icon name="zoom-out" />
    </button>
  </span>
  <SeedField {seed} disabled={!briefing} {onSeed} />
  <label>
    Viewer <select
      aria-label="Viewer"
      data-testid="viewer-select"
      value={watching}
      disabled={busy}
      onchange={({ currentTarget: { value } }) => onViewer(chosen(value))}
    >
      <option value="all">All-seeing</option>
      {#each factions as f (f.id)}<option value={String(f.id)}>{f.name}</option>{/each}
      {#if squads.length > 0}<optgroup label="Your squads">
          {#each orderedGroupsForFaction(squads, faction) as { group, depth } (group.id)}
            <option value={`squad:${group.id}`}>{'— '.repeat(depth)}{group.name}</option>
          {/each}
        </optgroup>{/if}
    </select>
  </label>
  <LayersPopover />
</div>
