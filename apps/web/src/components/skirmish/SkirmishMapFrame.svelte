<script lang="ts">
  /**
   * Skirmish tactical map frame: header (behind-real-time badge, terrain under the cursor, battle
   * clock against the time limit, the Symbol Key and "?" shortcut-sheet buttons), the
   * Battlefield host element filling the stage (exposing the map size for tests and accepting
   * deploy-palette drops), the hover card beside the pointer, and the faction legend with the
   * current map hint. Presentation only; `Skirmish` owns the Battlefield created in `host`.
   */
  import type { HoverCard } from '../../lib/hover-card';
  import { factionColorHex } from '../../lib/factions';
  import { formatDuration } from '../../lib/format';
  import type { PlaybackSpeed, Scenario } from '../../lib/types';
  import SymbolKey from '../SymbolKey.svelte';

  interface Props {
    scenario: Scenario | null;
    /** Seconds elapsed in the live battle, or `null` before the first frame. */
    elapsed: number | null;
    setup: boolean;
    running: boolean;
    behindRealTime: boolean;
    playbackSpeed: PlaybackSpeed;
    defaultTimeLimit: number;
    hint: string;
    /** Short readout of the terrain under the cursor. */
    terrainReadout?: string;
    /** A deploy-palette entry is dragged over the map (client coordinates). */
    onDragOver?: (clientX: number, clientY: number) => void;
    onDrop?: (clientX: number, clientY: number) => void;
    /** What is under the pointer, shown beside it. */
    hoverCard?: HoverCard | null;
    onShortcuts?: () => void;
    host?: HTMLElement;
  }

  let {
    scenario,
    elapsed,
    setup,
    running,
    behindRealTime,
    playbackSpeed,
    defaultTimeLimit,
    hint,
    terrainReadout = '',
    onDragOver,
    onDrop,
    hoverCard = null,
    onShortcuts,
    host = $bindable(),
  }: Props = $props();

  /** The pointer over the map, in client coordinates (`null` once it leaves). */
  let pointer = $state.raw<{ x: number; y: number } | null>(null);
  /** The card sits below-right of the pointer, flipped left near the window's right edge. */
  const cardStyle = $derived.by(() => {
    if (!pointer) return '';
    const left = pointer.x > window.innerWidth - 280 ? pointer.x - 256 : pointer.x + 16;
    return `left:${left}px;top:${pointer.y + 16}px`;
  });

  const width = $derived(scenario?.map.width ?? 128);
  const height = $derived(scenario?.map.height ?? 80);
</script>

<div class="map-frame">
  <div class="map-top">
    <span>TACTICAL MAP</span>{#if behindRealTime && running}<span
        class="lag-badge"
        role="status"
        data-testid="behind-realtime"
      >
        {playbackSpeed > 1 ? `Behind ${playbackSpeed}× target` : 'Simulation behind real time'}
      </span>{/if}<span class="map-readout">{terrainReadout}</span><span data-testid="battle-clock">
      {setup ? 'DEPLOYMENT' : 'LIVE VIEW'} / {elapsed !== null
        ? formatDuration(elapsed)
        : setup
          ? '00:00'
          : '--:--'} /
      {scenario?.timeLimit === null
        ? 'NO LIMIT'
        : formatDuration(scenario?.timeLimit ?? defaultTimeLimit)}
    </span><SymbolKey />{#if onShortcuts}<button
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
    data-map-width={width}
    data-map-height={height}
    bind:this={host}
    onpointermove={(e) => (pointer = { x: e.clientX, y: e.clientY })}
    onpointerleave={() => (pointer = null)}
    ondragover={(e) => {
      if (!onDragOver) return;
      e.preventDefault();
      if (e.dataTransfer) e.dataTransfer.dropEffect = 'copy';
      onDragOver(e.clientX, e.clientY);
    }}
    ondrop={(e) => {
      if (!onDrop) return;
      e.preventDefault();
      onDrop(e.clientX, e.clientY);
    }}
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
    {#each scenario?.factions ?? [] as f (f.id)}<span>
        <i class="dot" style={`background:${factionColorHex(f.color)}`}></i>{f.name.toUpperCase()}
      </span>{/each}<span class="map-hint">{hint}</span>
  </div>
</div>
