<script lang="ts">
  /**
   * Officer Mode battlefield frame: the control strip (camera buttons, viewer, terrain overlay),
   * then the map frame with POV label, behind-real-time badge, battle clock, the PixiJS host
   * element filling the stage (bound out to `OfficerMode`, which owns the `Battlefield`), faction
   * legend and map hint. Presentation only.
   */
  import { factionColorHex } from '../../lib/factions';
  import Icon from '../Icon.svelte';
  import { formatFixed } from '../../lib/format';
  import type { PlaybackSpeed, Scenario } from '../../lib/types';

  type ViewerMode = 'commander' | 'allSeeing';

  interface Props {
    scenario: Scenario | null;
    elapsed: number | null;
    briefing: boolean;
    running: boolean;
    behindRealTime: boolean;
    playbackSpeed: PlaybackSpeed;
    viewerMode: ViewerMode;
    allowAllSeeing: boolean;
    hint: string;
    host?: HTMLElement;
    terrainOverlay: boolean;
    onFit: () => void;
    onZoom: (factor: number) => void;
    onSwitchViewer: (mode: ViewerMode) => void;
  }

  let {
    scenario,
    elapsed,
    briefing,
    running,
    behindRealTime,
    playbackSpeed,
    viewerMode,
    allowAllSeeing,
    hint,
    host = $bindable(),
    terrainOverlay = $bindable(),
    onFit,
    onZoom,
    onSwitchViewer,
  }: Props = $props();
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
  {#if !briefing && allowAllSeeing}
    <label>
      Viewer
      <select
        data-testid="officer-viewer-select"
        value={viewerMode}
        onchange={(e) => onSwitchViewer(e.currentTarget.value as ViewerMode)}
      >
        <option value="commander">Commander POV</option>
        <option value="allSeeing">All-seeing</option>
      </select>
    </label>
  {:else if !briefing}
    <span data-testid="officer-viewer-locked">Viewer locked to Commander POV</span>
  {/if}
  <label>
    <input type="checkbox" bind:checked={terrainOverlay} /> Terrain overlay
  </label>
</div>

<div class="map-frame">
  <div class="map-top">
    <span data-testid="officer-pov-label">
      {viewerMode === 'allSeeing' ? 'ALL-SEEING VIEWER' : 'COMMANDER POV (FOG OF WAR)'}
    </span>
    {#if behindRealTime && running}
      <span class="lag-badge" role="status" data-testid="behind-realtime">
        {playbackSpeed > 1 ? `Behind ${playbackSpeed}× target` : 'Simulation behind real time'}
      </span>
    {/if}
    <span data-testid="officer-clock">
      {elapsed !== null ? `${formatFixed(elapsed, 1)}s` : '0.0s'}
    </span>
  </div>
  <div
    class="battlefield"
    data-testid="battlefield"
    data-map-width={scenario?.map.width ?? 128}
    data-map-height={scenario?.map.height ?? 80}
    bind:this={host}
  ></div>
  <div class="map-bottom">
    {#each scenario?.factions ?? [] as f (f.id)}
      <span>
        <i class="dot" style={`background:${factionColorHex(f.color)}`}></i>{f.name.toUpperCase()}
      </span>
    {/each}
    <span class="map-hint">{hint}</span>
  </div>
</div>
