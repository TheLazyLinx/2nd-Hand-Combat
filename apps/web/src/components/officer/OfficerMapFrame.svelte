<script lang="ts">
  /**
   * Officer Mode battlefield frame: the control strip (camera buttons, viewer, map Layers
   * popover), then the map frame with POV label, behind-real-time badge, the terrain under the
   * cursor, battle clock, the Symbol Key and "?" shortcut-sheet buttons, the PixiJS host element
   * filling the stage (bound out to `OfficerMode`, which owns the `Battlefield`), the hover card
   * beside the pointer (U5), faction legend and map hint. Presentation only.
   */
  import { factionColorHex } from '../../lib/factions';
  import type { HoverCard } from '../../lib/hover-card';
  import Icon from '../Icon.svelte';
  import LayersPopover from '../LayersPopover.svelte';
  import SymbolKey from '../SymbolKey.svelte';
  import { formatDuration } from '../../lib/format';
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
    /** Short readout of the terrain under the cursor. */
    terrainReadout?: string;
    /** What is under the pointer, shown beside it. */
    hoverCard?: HoverCard | null;
    onShortcuts?: () => void;
    host?: HTMLElement;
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
    terrainReadout = '',
    hoverCard = null,
    onShortcuts,
    host = $bindable(),
    onFit,
    onZoom,
    onSwitchViewer,
  }: Props = $props();

  /** `mm:ss` elapsed against the time limit (`/ NO LIMIT` when the battle has none). */
  const clock = $derived(
    scenario
      ? `${formatDuration(elapsed ?? 0)} / ${scenario.timeLimit === null ? 'NO LIMIT' : formatDuration(scenario.timeLimit)}`
      : formatDuration(elapsed ?? 0),
  );

  /** The pointer over the map, in client coordinates (`null` once it leaves). */
  let pointer = $state.raw<{ x: number; y: number } | null>(null);
  /** The card sits below-right of the pointer, flipped left near the window's right edge. */
  const cardStyle = $derived.by(() => {
    if (!pointer) return '';
    const left = pointer.x > window.innerWidth - 280 ? pointer.x - 256 : pointer.x + 16;
    return `left:${left}px;top:${pointer.y + 16}px`;
  });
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
  <LayersPopover />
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
    <span class="map-readout" data-testid="officer-terrain-readout">{terrainReadout}</span>
    <span data-testid="officer-clock">{clock}</span>
    <SymbolKey />
    {#if onShortcuts}<button
        class="shortcut-button"
        aria-label="Shortcuts"
        title="Shortcuts (?)"
        data-testid="open-shortcuts"
        onclick={onShortcuts}
      >
        ?
      </button>{/if}
  </div>
  <div
    class="battlefield"
    role="application"
    aria-label="Tactical map"
    data-testid="battlefield"
    data-map-width={scenario?.map.width ?? 128}
    data-map-height={scenario?.map.height ?? 80}
    bind:this={host}
    onpointermove={(e) => (pointer = { x: e.clientX, y: e.clientY })}
    onpointerleave={() => (pointer = null)}
  ></div>
  {#if hoverCard && pointer}<div
      class={`hover-card ${hoverCard.kind}`}
      style={cardStyle}
      role="tooltip"
      data-testid="hover-card"
    >
      <strong>{hoverCard.title}</strong>{#each hoverCard.lines as line, i (i)}<span>
          {line}
        </span>{/each}
    </div>{/if}
  <div class="map-bottom">
    {#each scenario?.factions ?? [] as f (f.id)}
      <span>
        <i class="dot" style={`background:${factionColorHex(f.color)}`}></i>{f.name.toUpperCase()}
      </span>
    {/each}
    <span class="map-hint">{hint}</span>
  </div>
</div>
