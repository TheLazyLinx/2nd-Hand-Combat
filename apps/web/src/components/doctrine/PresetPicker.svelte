<script lang="ts">
  /**
   * The doctrine preset picker at the top of the Doctrine Editor: choosing a preset
   * shows its catalog description before the player applies it. Applying writes the preset's
   * `DoctrineOverrides` into the edited level, in place of what is left of the preset before it
   * (`lib/doctrine-presets.ts`), so portable scenarios stay self-contained.
   */
  import { withPreset } from '../../lib/doctrine-presets';
  import type { Catalog, DoctrineOverrides } from '../../lib/types';

  interface Props {
    catalog: Catalog;
    /** The edited level's own overrides. */
    overrides: DoctrineOverrides;
    busy: boolean;
    tid: (name: string) => string;
    onApply: (overrides: DoctrineOverrides) => void;
  }

  let { catalog, overrides, busy, tid, onApply }: Props = $props();

  let selectedPresetId = $state('');
  const selected = $derived(catalog.doctrinePresets.find((p) => p.id === selectedPresetId));

  function apply() {
    if (selected) onApply(withPreset(overrides, selected, catalog.doctrinePresets));
  }
</script>

<div class="preset-picker">
  <label for={tid('doctrine-preset')}>Doctrine preset</label>
  <div class="preset-row">
    <select
      id={tid('doctrine-preset')}
      data-testid={tid('doctrine-preset')}
      disabled={busy}
      bind:value={selectedPresetId}
    >
      <option value="">Choose a preset…</option>
      {#each catalog.doctrinePresets as preset (preset.id)}
        <option value={preset.id}>{preset.name}</option>
      {/each}
    </select>
    <button
      type="button"
      class="inherit-btn"
      data-testid={tid('apply-doctrine-preset')}
      disabled={busy || !selected}
      onclick={apply}
    >
      Apply
    </button>
  </div>
  {#if selected}
    <p class="preset-description" data-testid={tid('doctrine-preset-description')}>
      {selected.description}
    </p>
  {/if}
</div>

<style>
  .preset-picker {
    margin-top: 10px;
    padding-bottom: 10px;
    border-bottom: 1px solid #d7d8ca;
  }
  .preset-row {
    display: flex;
    gap: 0.45rem;
    align-items: center;
  }
  .preset-row select {
    flex: 1;
    margin: 0;
  }
  .preset-description {
    margin: 6px 0 0;
    font-size: 11px;
    line-height: 1.4;
    color: #5e6654;
  }
</style>
