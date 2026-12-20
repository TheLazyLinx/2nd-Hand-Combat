<script lang="ts">
  /**
   * Map Maker's map stage: the stage bar (dock toggles, camera buttons, map size, the terrain
   * readout of the cell under the pointer, the "?" shortcut button), then the map itself. Beside
   * the pointer it shows the hover card of the soldier or gun under it (Select tool) or what a
   * placing tool would put down ("Click to place · …"). Presentation only; `MapMaker` owns the
   * Battlefield mounted in `host`.
   */
  import type { HoverCard } from '../../lib/hover-card';
  import Icon from '../Icon.svelte';
  import StageHead from '../StageHead.svelte';

  interface Props {
    leftOpen: boolean;
    rightOpen: boolean;
    width: number;
    height: number;
    /** The cell under the pointer (or typed into the inspector), described. */
    readout: string;
    hoverCard: HoverCard | null;
    /** What the armed placing tool would do on a click, or `null`. */
    placementHint: string | null;
    host?: HTMLElement;
    onFit: () => void;
    onZoom: (factor: number) => void;
    onShortcuts: () => void;
  }

  let {
    leftOpen = $bindable(),
    rightOpen = $bindable(),
    width,
    height,
    readout,
    hoverCard,
    placementHint,
    host = $bindable(),
    onFit,
    onZoom,
    onShortcuts,
  }: Props = $props();

  /** The pointer over the map, in client coordinates (`null` once it leaves). */
  let pointer = $state.raw<{ x: number; y: number } | null>(null);
  /** Below-right of the pointer, flipped left near the window's right edge. */
  const tipStyle = $derived.by(() => {
    if (!pointer) return '';
    const left = pointer.x > window.innerWidth - 280 ? pointer.x - 256 : pointer.x + 16;
    return `left:${left}px;top:${pointer.y + 16}px`;
  });
</script>

<StageHead bind:leftOpen bind:rightOpen>
  <div class="mission-strip maker-strip">
    <span class="camera-buttons">
      <button aria-label="Fit map" title="Fit map (0)" onclick={onFit}>
        <Icon name="fit" />
      </button><button aria-label="Zoom in" title="Zoom in" onclick={() => onZoom(1.25)}>
        <Icon name="zoom-in" />
      </button><button aria-label="Zoom out" title="Zoom out" onclick={() => onZoom(0.8)}>
        <Icon name="zoom-out" />
      </button>
    </span>
    <span class="maker-map-size">{width} × {height}</span>
    <span class="maker-readout" data-testid="editor-terrain-readout">{readout}</span>
    <button
      class="maker-shortcut-button"
      aria-label="Shortcuts"
      title="Shortcuts (?)"
      data-testid="open-shortcuts"
      onclick={onShortcuts}
    >
      ?
    </button>
  </div>
</StageHead>
<div class="stage-map">
  <div
    class="map"
    bind:this={host}
    aria-label="Map editor"
    role="application"
    onpointermove={(e) => (pointer = { x: e.clientX, y: e.clientY })}
    onpointerleave={() => (pointer = null)}
  ></div>
  {#if pointer && hoverCard}<div
      class={`hover-card ${hoverCard.kind}`}
      style={tipStyle}
      role="tooltip"
      data-testid="hover-card"
    >
      <strong>{hoverCard.title}</strong>{#each hoverCard.lines as line, i (i)}<span>
          {line}
        </span>{/each}
    </div>{:else if pointer && placementHint}<div
      class="placement-hint"
      style={tipStyle}
      data-testid="placement-hint"
    >
      {placementHint}
    </div>{/if}
</div>
