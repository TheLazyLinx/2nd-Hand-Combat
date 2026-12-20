<script lang="ts">
  /**
   * The active Map Maker tool's settings, beneath the palette in the left dock: brush, surface,
   * height, faction and what the placing tools put down. Then the compact coordinate entry (place
   * or paint at a typed cell), the layers (elevation overlay, terrain legend) and the typed-cell
   * terrain inspector, whose readout sits in the map's top bar.
   */
  import { isBrushTool, type EditorTool } from '../../lib/editor';
  import { factionColorHex } from '../../lib/factions';
  import { formationLabel } from '../../lib/squads';
  import type { Catalog, Formation, Scenario } from '../../lib/types';
  import type { MakerTools } from './maker-tools.svelte';
  import { toolLabel } from './MakerToolbar.svelte';

  interface Props {
    catalog: Catalog;
    scenario: Scenario;
    tool: EditorTool;
    tools: MakerTools;
    onCoordinateAction: () => void;
  }

  let { catalog, scenario, tool, tools, onCoordinateAction }: Props = $props();

  const squadFormations = $derived(
    catalog.squadTemplates
      .find((t) => t.id === tools.squadTemplateId)
      ?.formations.map((l) => l.formation) ?? [],
  );
  const placing = $derived(tool === 'soldier' || tool === 'squad' || tool === 'emplaced');
</script>

<section class="tool-settings" aria-label="Tool settings">
  <h3 class="dock-eyebrow accent">{toolLabel(tool)} tool</h3>
  <div class="controls">
    {#if isBrushTool(tool)}<label>
        Brush radius <input type="number" min="0" max="5" step="1" bind:value={tools.brushRadius} />
      </label>{/if}
    {#if tool === 'surface'}<label>
        Surface <select bind:value={tools.surface}>
          {#each catalog.surfaces as item (item.id)}<option value={item.id}>
              {item.name}
            </option>{/each}
        </select>
      </label>{/if}
    {#if tool === 'raise' || tool === 'lower'}<label>
        Elevation amount <input
          type="number"
          min="0.1"
          max="100"
          step="0.1"
          bind:value={tools.amount}
        />
      </label>{/if}
    {#if tool === 'set'}<label>
        Set elevation <input
          type="number"
          min={catalog.editorRules.minElevation}
          max={catalog.editorRules.maxElevation}
          step="0.1"
          bind:value={tools.setValue}
        />
      </label>{/if}
    {#if tool === 'obstacle'}
      <label>
        Structure <select bind:value={tools.roomMaterial} data-testid="room-material">
          <option value="none">Solid obstacle</option>
          <option value="stone">Stone room</option><option value="brick">Brick room</option>
          <option value="timber">Timber room</option><option value="earth">Earth room</option>
          <option value="remove">Remove room</option>
        </select>
      </label>
      {#if tools.roomMaterial !== 'none'}
        <small>
          {tools.roomMaterial === 'remove'
            ? 'Click inside a room to remove it.'
            : 'Click the northwest corner of a clear 7 × 7 area. Doors face north and south.'}
        </small>
      {:else}<label>
          Obstacle height <select bind:value={tools.obstacleHeight}>
            <option value={catalog.lowObstacleHeight}>Low</option><option
              value={catalog.fullObstacleHeight}
            >
              Full
            </option>
          </select>
        </label>{/if}
    {/if}
    {#if placing}<label>
        Faction <select aria-label="Faction" bind:value={tools.faction}>
          {#each scenario.factions as side (side.id)}<option value={side.id}>
              {side.name}
            </option>{/each}
        </select>
      </label>{/if}
    {#if tool === 'soldier'}<label>
        Soldier type <select aria-label="Soldier type" bind:value={tools.unitDefinitionId}>
          {#each catalog.units as def (def.id)}<option value={def.id}>
              {def.name}
            </option>{/each}
        </select>
      </label>{/if}
    {#if tool === 'squad'}<label>
        Squad <select
          aria-label="Squad template"
          data-testid="squad-tool-template"
          bind:value={tools.squadTemplateId}
        >
          {#each catalog.squadTemplates as def (def.id)}<option value={def.id}>
              {def.name}
            </option>{/each}
        </select>
      </label>{#if squadFormations.length > 0}<label>
          Formation <select
            aria-label="Squad formation"
            data-testid="squad-tool-formation"
            value={tools.squadFormation ?? ''}
            onchange={(e) =>
              (tools.squadFormation = (e.currentTarget.value || null) as Formation | null)}
          >
            {#each [null, ...squadFormations] as f (f ?? 'open')}<option value={f ?? ''}>
                {formationLabel(f)}
              </option>{/each}
          </select>
        </label>{/if}{/if}
    {#if tool === 'emplaced'}<label>
        Crewed gun <select
          aria-label="Crewed gun type"
          data-testid="emplaced-tool-definition"
          bind:value={tools.emplacedDefinitionId}
        >
          {#each catalog.emplacedWeapons as def (def.id)}<option value={def.id}>
              {def.name}
            </option>{/each}
        </select>
      </label>{/if}
    {#if tool === 'objective'}<label>
        Zone shape <select aria-label="Objective zone shape" bind:value={tools.objectiveShape}>
          <option value="circle">Circle</option><option value="rect">Rectangle</option>
        </select>
      </label><label>
        Radius (m) <input
          aria-label="Objective radius"
          type="number"
          min="1"
          max="128"
          step="1"
          bind:value={tools.objectiveRadius}
        />
      </label>{/if}
    {#if tool === 'select'}<p class="tool-help">
        Shift/Ctrl-click soldiers or drag a box to select several; drag them to move together. Hover
        a soldier or gun for its card.
      </p>{:else if tool === 'patrol'}<p class="tool-help">
        Click the map to add a patrol point; select one to move or reorder it.
      </p>{/if}
  </div>
</section>
<section class="coordinate-entry" aria-label="Place by coordinates">
  <h3 class="dock-eyebrow">Place by coordinates</h3>
  <div class="coordinate-row">
    <label>
      Column <input
        aria-label="Edit column"
        type="number"
        min="0"
        max={scenario.map.width - 1}
        bind:value={tools.x}
      />
    </label><label>
      Row <input
        aria-label="Edit row"
        type="number"
        min="0"
        max={scenario.map.height - 1}
        bind:value={tools.y}
      />
    </label><button onclick={onCoordinateAction}>Apply at coordinates</button>
  </div>
</section>
<section class="layers" aria-label="Layers">
  <h3 class="dock-eyebrow">Layers</h3>
  <label class="checkbox-row">
    <input type="checkbox" bind:checked={tools.terrainOverlay} /> Elevation overlay
  </label>
  <div class="legend" aria-label="Terrain legend">
    {#each catalog.surfaces as item (item.id)}<span>
        <i class="swatch" style={`background:${factionColorHex(item.color)}`}></i>{item.name}
      </span>{/each}<span class="tool-help">Amber: steep slope · Red: invalid placement</span>
  </div>
  <p class="tool-help">Wheel to zoom; middle or right drag to pan.</p>
</section>
<section class="coordinate-entry" aria-label="Terrain inspector">
  <h3 class="dock-eyebrow">Inspect a cell</h3>
  <div class="coordinate-row">
    <label>
      Column <input
        aria-label="Inspect column"
        type="number"
        min="0"
        max={scenario.map.width - 1}
        bind:value={tools.inspectX}
      />
    </label><label>
      Row <input
        aria-label="Inspect row"
        type="number"
        min="0"
        max={scenario.map.height - 1}
        bind:value={tools.inspectY}
      />
    </label>
  </div>
</section>
