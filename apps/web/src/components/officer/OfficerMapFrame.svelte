<script lang="ts">
  /**
   * Officer Mode battlefield frame: POV label, behind-real-time badge, battle clock, the PixiJS
   * host element (bound out to `OfficerMode`, which owns the `Battlefield`), faction legend, map
   * hint, camera buttons, and the viewer / terrain-overlay controls. Presentation only.
   */
  import { factionColorHex } from '../../lib/factions';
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
    <span data-testid="officer-clock">{elapsed !== null ? `${elapsed.toFixed(1)}s` : '0.0s'}</span>
  </div>
  <div
    class="battlefield"
    style={`aspect-ratio: ${scenario?.map.width ?? 128} / ${scenario?.map.height ?? 80}; max-height: 70vh`}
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

<div class="terrain-controls">
  <button onclick={onFit}>Fit map</button>
  <button onclick={() => onZoom(1.25)}>Zoom in</button>
  <button onclick={() => onZoom(0.8)}>Zoom out</button>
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
