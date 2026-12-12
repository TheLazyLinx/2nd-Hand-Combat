<script lang="ts">
  /**
   * Terrain inspector and legend for the battle screens' left dock: the cell under the cursor
   * (or typed in by column and row) with its surface, elevation, movement cost and passability
   * from Worker analysis, and the surface colour key. Presentation only.
   */
  import { formatFixed } from '../../lib/format';
  import type { Catalog, Scenario, TerrainCellInfo } from '../../lib/types';

  interface Props {
    catalog: Catalog;
    scenario: Scenario;
    inspectX: number;
    inspectY: number;
    inspected: TerrainCellInfo | null;
    onInspectChange: (x: number, y: number) => void;
  }

  let { catalog, scenario, inspectX, inspectY, inspected, onInspectChange }: Props = $props();
</script>

<section class="dock-section terrain-panel">
  <h3 class="palette-heading">Terrain</h3>
  <div class="terrain-inspector" aria-label="Terrain inspector">
    <label>
      Column <input
        aria-label="Inspect column"
        type="number"
        min="0"
        max={scenario.map.width - 1}
        value={inspectX}
        oninput={(e) => onInspectChange(Number(e.currentTarget.value), inspectY)}
      />
    </label><label>
      Row <input
        aria-label="Inspect row"
        type="number"
        min="0"
        max={scenario.map.height - 1}
        value={inspectY}
        oninput={(e) => onInspectChange(inspectX, Number(e.currentTarget.value))}
      />
    </label>
    {#if inspected}<span data-testid="terrain-readout">
        {catalog.surfaces.find((surface) => surface.id === inspected.surface)?.name}: elevation
        {formatFixed(inspected.elevation, 1)} m | movement x{formatFixed(
          inspected.movementMultiplier,
          2,
        )} |
        {inspected.traversable ? 'traversable' : 'blocked'}
      </span>{:else}<span>Hover the map or choose a cell.</span>{/if}
  </div>
  <div class="terrain-legend" aria-label="Terrain legend">
    {#each catalog.surfaces as surface (surface.id)}<span>
        <i style={`background:#${surface.color.toString(16).padStart(6, '0')}`}></i>{surface.name}
      </span>{/each}
    <span><i class="square cover"></i>Low obstacle</span>
    <span><i class="square wall"></i>Full obstacle</span>
  </div>
</section>
