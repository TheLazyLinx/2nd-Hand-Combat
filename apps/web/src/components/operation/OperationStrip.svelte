<script lang="ts">
  /**
   * Strip above the map of two linked battles: camera, seed (before the first battle), who watches,
   * and the map Layers popover. Presentation only.
   */
  import type { FactionDefinition, Viewer } from '../../lib/types';
  import Icon from '../Icon.svelte';
  import LayersPopover from '../LayersPopover.svelte';
  import SeedField from '../SeedField.svelte';

  interface Props {
    factions: FactionDefinition[];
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

  let { factions, viewer, seed, briefing, busy, onFit, onZoom, onViewer, onSeed }: Props = $props();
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
      value={viewer.kind === 'faction' ? String(viewer.factionId) : 'all'}
      disabled={busy}
      onchange={({ currentTarget: { value } }) =>
        onViewer(
          value === 'all' ? { kind: 'allSeeing' } : { kind: 'faction', factionId: Number(value) },
        )}
    >
      <option value="all">All-seeing</option>
      {#each factions as f (f.id)}<option value={String(f.id)}>{f.name}</option>{/each}
    </select>
  </label>
  <LayersPopover />
</div>
