<script lang="ts">
  /**
   * Skirmish mission strip above the map: camera, map / scenario picker (with Open in Map Maker;
   * the description shows as its tooltip and in the left dock), time limit, seed, fog-of-war viewer
   * and the map Layers popover. Presentation only.
   */
  import { orderedGroupsForFaction } from '../../lib/doctrine';
  import Icon from '../Icon.svelte';
  import LayersPopover from '../LayersPopover.svelte';
  import SeedField from '../SeedField.svelte';
  import type { SavedScenario } from '../../lib/scenario-library';
  import type { Catalog, Scenario, Viewer } from '../../lib/types';

  interface Props {
    catalog: Catalog;
    scenario: Scenario;
    saved: SavedScenario[];
    /** Offers the built-in linked battles, chosen as `operation:<id>`. */
    offerOperations?: boolean;
    mapId: string;
    description: string;
    phase: 'loading' | 'setup' | 'running' | 'paused' | 'finished' | 'error';
    busy: boolean;
    viewer: Viewer;
    onFit: () => void;
    onZoom: (factor: number) => void;
    onChangeMap: (id: string) => void;
    onViewerChange: (viewer: Viewer) => void;
    onTimeLimitInput: (input: HTMLInputElement) => void;
    onToggleNoTimeLimit: (unlimited: boolean) => void;
    onSeed: (seed: number | null) => void;
    /** Opens an unsaved Map Maker copy of the selected built-in scenario (absent: hidden). */
    onOpenInMaker?: () => void;
  }

  let {
    catalog,
    scenario,
    saved,
    offerOperations = false,
    mapId,
    description,
    phase,
    busy,
    viewer,
    onFit,
    onZoom,
    onChangeMap,
    onViewerChange,
    onTimeLimitInput,
    onToggleNoTimeLimit,
    onSeed,
    onOpenInMaker,
  }: Props = $props();

  const viewerValue = $derived(
    viewer.kind === 'allSeeing'
      ? 'all'
      : viewer.kind === 'faction'
        ? `faction:${viewer.factionId}`
        : viewer.kind === 'group'
          ? `group:${viewer.groupId}`
          : 'all',
  );

  function parseViewer(raw: string): Viewer {
    if (raw.startsWith('faction:')) {
      return { kind: 'faction', factionId: Number(raw.slice('faction:'.length)) };
    }
    if (raw.startsWith('group:')) {
      return { kind: 'group', groupId: Number(raw.slice('group:'.length)) };
    }
    return { kind: 'allSeeing' };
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
  <label>
    Load map or scenario <select
      class="map-picker"
      data-testid="map-preset"
      title={description}
      value={mapId}
      disabled={phase !== 'setup' || busy}
      onchange={(e) => {
        const id = e.currentTarget.value;
        e.currentTarget.value = mapId;
        onChangeMap(id);
      }}
    >
      {#if mapId === 'editor'}<option value="editor">MapMaker test</option>{/if}<optgroup
        label="Built-in maps"
      >
        {#each catalog.maps as map (map.id)}<option value={map.id}>
            {map.name}
          </option>{/each}
      </optgroup>{#if catalog.scenarios.length}<optgroup label="Built-in scenarios">
          {#each catalog.scenarios as preset (preset.id)}<option value={`scenario:${preset.id}`}>
              {preset.name}
            </option>{/each}
        </optgroup>{/if}{#if offerOperations && catalog.operations.length}<optgroup
          label="Linked battles"
        >
          {#each catalog.operations as preset (preset.id)}<option value={`operation:${preset.id}`}>
              {preset.name}
            </option>{/each}
        </optgroup>{/if}<optgroup label="My scenarios">
        {#each saved as entry (entry.id)}<option value={`saved:${entry.id}`}>
            {entry.document.name}
          </option>{/each}
      </optgroup>
    </select>
  </label>
  {#if onOpenInMaker && mapId.startsWith('scenario:') && phase === 'setup'}<button
      data-testid="open-in-maker"
      disabled={busy}
      onclick={onOpenInMaker}
    >
      Open in Map Maker
    </button>{/if}
  <label>
    Time (min) <input
      data-testid="time-limit-minutes"
      type="number"
      min="0.05"
      max="60"
      step="any"
      disabled={phase !== 'setup' || busy || scenario.timeLimit === null}
      value={scenario.timeLimit === null ? '' : Number((scenario.timeLimit / 60).toFixed(2))}
      onchange={(e) => onTimeLimitInput(e.currentTarget)}
    />
  </label><label>
    <input
      data-testid="no-time-limit"
      type="checkbox"
      disabled={phase !== 'setup' || busy}
      checked={scenario.timeLimit === null}
      onchange={(e) => onToggleNoTimeLimit(e.currentTarget.checked)}
    /> No limit
  </label>
  <SeedField seed={scenario.seed} disabled={phase !== 'setup' || busy} {onSeed} />
  <label>
    Viewer <select
      aria-label="Viewer"
      data-testid="viewer-select"
      value={viewerValue}
      disabled={phase === 'loading' || phase === 'error'}
      onchange={(e) => onViewerChange(parseViewer(e.currentTarget.value))}
    >
      <option value="all">All-seeing</option>
      <optgroup label="Factions">
        {#each scenario.factions as f (f.id)}
          <option value={`faction:${f.id}`}>{f.name}</option>
        {/each}
      </optgroup>
      {#if scenario.groups.length > 0}
        <optgroup label="Groups">
          {#each scenario.factions as f (f.id)}
            {#each orderedGroupsForFaction(scenario.groups, f.id) as { group, depth } (group.id)}
              <option value={`group:${group.id}`}>
                {f.name}: {'— '.repeat(depth)}{group.name}
              </option>
            {/each}
          {/each}
        </optgroup>
      {/if}
    </select>
  </label>
  <LayersPopover />
</div>
