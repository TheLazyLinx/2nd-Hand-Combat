<script lang="ts">
  /**
   * Map Layers popover for the Skirmish and Officer Mode map strips: a
   * `Layers` button opening a small panel of presentation toggles: terrain grid and contours,
   * squad cues, heavy MG arcs, fog contact markers and health bars. Each toggle saves at once in
   * the preference store (health bars are the Options screen's own `showHp`). Closes on Esc, a
   * click outside or the button, returning focus to the button after Esc. Presentation only.
   */
  import type { MapLayers } from '../lib/preferences';
  import Icon from './Icon.svelte';
  import { preferences } from './preferences.svelte';

  let open = $state(false);
  let root = $state<HTMLElement>();
  let button = $state<HTMLButtonElement>();

  const LAYERS: { key: keyof MapLayers; label: string; testId: string }[] = [
    { key: 'terrainOverlay', label: 'Terrain grid & contours', testId: 'layer-terrain' },
    {
      key: 'showSquadCues',
      label: 'Squad markers, links & formation cues',
      testId: 'layer-squad-cues',
    },
    { key: 'showMgArcs', label: 'Crewed gun traverse arcs', testId: 'layer-mg-arcs' },
    { key: 'showContacts', label: 'Contact & ghost markers', testId: 'layer-contacts' },
  ];

  function setLayer(key: keyof MapLayers, shown: boolean) {
    preferences.update({ layers: { ...preferences.value.layers, [key]: shown } });
  }

  function keydown(e: KeyboardEvent) {
    if (e.key !== 'Escape') return;
    // Esc closes the panel only, not the screen's selection or placement.
    e.stopPropagation();
    open = false;
    button?.focus();
  }

  $effect(() => {
    if (!open) return;
    const outside = (e: PointerEvent) => {
      if (root && !root.contains(e.target as Node)) open = false;
    };
    document.addEventListener('pointerdown', outside);
    return () => document.removeEventListener('pointerdown', outside);
  });
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<span class="layers" bind:this={root} onkeydown={keydown}>
  <button
    bind:this={button}
    class="layers-button"
    aria-expanded={open}
    aria-controls="map-layers-panel"
    data-testid="layers-button"
    title="Map layers"
    onclick={() => (open = !open)}
  >
    <Icon name="layers" size={14} /> Layers
  </button>
  {#if open}
    <div
      id="map-layers-panel"
      class="layers-panel"
      role="group"
      aria-label="Map layers"
      tabindex="-1"
    >
      {#each LAYERS as layer (layer.key)}
        <label>
          <input
            type="checkbox"
            data-testid={layer.testId}
            checked={preferences.value.layers[layer.key]}
            onchange={(e) => setLayer(layer.key, e.currentTarget.checked)}
          />
          {layer.label}
        </label>
      {/each}
      <label>
        <input
          type="checkbox"
          data-testid="layer-hp"
          checked={preferences.value.showHp}
          onchange={(e) => preferences.update({ showHp: e.currentTarget.checked })}
        />
        Health bars
      </label>
    </div>
  {/if}
</span>

<style>
  .layers {
    position: relative;
    display: inline-flex;
  }
  .layers-button {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
  }
  .layers-panel {
    position: absolute;
    top: calc(100% + 4px);
    right: 0;
    z-index: 4;
    display: grid;
    gap: var(--space-2);
    min-width: 230px;
    padding: var(--space-3);
    background: var(--surface-card);
    color: var(--ink);
    border: 1px solid var(--line-strong);
    box-shadow: 0 8px 24px #17211740;
  }
  .layers-panel label {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    font-size: 12px;
    white-space: nowrap;
  }
</style>
