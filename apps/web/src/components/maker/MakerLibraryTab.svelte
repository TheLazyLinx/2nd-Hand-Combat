<script lang="ts">
  /**
   * Map Maker inspector, Library tab: a new blank map, a copy of a built-in map or scenario, an
   * imported file, and the saved scenarios (open, rename, duplicate, delete), with records that
   * cannot be opened (another version of the game, or damaged), which can only be deleted.
   */
  import type { SavedScenario, UnsupportedSavedScenario } from '../../lib/scenario-library';
  import type { Catalog } from '../../lib/types';

  interface Props {
    catalog: Catalog;
    saved: SavedScenario[];
    /** Stored records that cannot be opened: they can only be deleted. */
    unsupported: UnsupportedSavedScenario[];
    onNewBlank: (width: number, height: number) => void;
    onCopyBuiltIn: (mapId: string) => void;
    onImport: (event: Event) => void;
    onOpenSaved: (item: SavedScenario) => void;
    onRequestRename: (item: SavedScenario) => void;
    onDuplicate: (item: SavedScenario) => void;
    onRequestDelete: (id: string) => void;
  }

  let {
    catalog,
    saved,
    unsupported,
    onNewBlank,
    onCopyBuiltIn,
    onImport,
    onOpenSaved,
    onRequestRename,
    onDuplicate,
    onRequestDelete,
  }: Props = $props();

  let newWidth = $state(128);
  let newHeight = $state(80);
  let importInput: HTMLInputElement;
</script>

<section>
  <h3 class="dock-eyebrow">Library</h3>
  <label>
    New map width <input
      type="number"
      min={catalog.editorRules.minDimension}
      max={catalog.editorRules.maxWidth}
      bind:value={newWidth}
    />
  </label><label>
    New map height <input
      type="number"
      min={catalog.editorRules.minDimension}
      max={catalog.editorRules.maxHeight}
      bind:value={newHeight}
    />
  </label><button
    disabled={!Number.isInteger(newWidth) ||
      !Number.isInteger(newHeight) ||
      newWidth < catalog.editorRules.minDimension ||
      newHeight < catalog.editorRules.minDimension ||
      newWidth > catalog.editorRules.maxWidth ||
      newHeight > catalog.editorRules.maxHeight}
    onclick={() => onNewBlank(newWidth, newHeight)}
  >
    New blank
  </button><label>
    Copy built-in <select
      onchange={(e) => {
        onCopyBuiltIn(e.currentTarget.value);
        e.currentTarget.value = '';
      }}
    >
      <option value="">Choose map or scenario</option>
      <optgroup label="Maps">
        {#each catalog.maps as preset (preset.id)}<option value={preset.id}>
            {preset.name}
          </option>{/each}
      </optgroup>
      {#if catalog.scenarios.length}
        <optgroup label="Scenarios">
          {#each catalog.scenarios as preset (preset.id)}<option value={`scenario:${preset.id}`}>
              {preset.name}
            </option>{/each}
        </optgroup>
      {/if}
    </select>
  </label><button onclick={() => importInput.click()}>Import</button><input
    bind:this={importInput}
    type="file"
    accept=".json,application/json"
    hidden
    onchange={onImport}
  />{#each saved as item (item.id)}<div class="library-item">
      <strong>{item.document.name}</strong><button onclick={() => onOpenSaved(item)}>
        Open
      </button><button onclick={() => onRequestRename(item)}>Rename</button><button
        onclick={() => onDuplicate(item)}
      >
        Duplicate
      </button><button onclick={() => onRequestDelete(item.id)}>Delete</button>
    </div>{/each}{#each unsupported as item (item.id)}<div
      class="library-item unsupported"
      data-testid="unsupported-saved"
    >
      <strong>{item.name}</strong>
      <p class="note">{item.reason}</p>
      <button onclick={() => onRequestDelete(item.id)}>Delete</button>
    </div>{/each}
</section>
