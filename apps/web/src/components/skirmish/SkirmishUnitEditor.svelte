<script lang="ts">
  /**
   * Skirmish setup editor for the selected soldier: effective doctrine with provenance, soldier
   * overrides, presets and resets (`DoctrineEditor`), removal, and the starting inventory from
   * Worker analysis. Reports new override sets through `onDoctrine`; Rust resolves effective
   * doctrine and inventory.
   */
  import { unitEffectiveDoctrine } from '../../lib/doctrine';
  import { engagementMax, resolvedUnitInventory, unitDefinition } from '../../lib/factions';
  import { unitDoctrineAfter } from '../../lib/skirmish-setup';
  import { squadRole } from '../../lib/squads';
  import type {
    Catalog,
    DoctrineOverrides,
    Scenario,
    ScenarioAnalysis,
    UnitPlacement,
  } from '../../lib/types';
  import DoctrineEditor from '../DoctrineEditor.svelte';
  import InventoryDisplay from '../InventoryDisplay.svelte';

  interface Props {
    catalog: Catalog;
    scenario: Scenario;
    analysis: ScenarioAnalysis | null;
    unit: UnitPlacement;
    busy: boolean;
    onDoctrine: (doctrine: DoctrineOverrides) => void;
    onClose: () => void;
    onRemove: () => void;
  }

  let { catalog, scenario, analysis, unit, busy, onDoctrine, onClose, onRemove }: Props = $props();

  const resolved = $derived(
    unitEffectiveDoctrine(analysis, scenario, unit, catalog.defaultDoctrine),
  );
  const groupName = $derived(
    unit.group !== undefined ? (scenario.groups.find((g) => g.id === unit.group)?.name ?? '') : '',
  );
  const inventory = $derived(resolvedUnitInventory(analysis, unit.id));
</script>

<DoctrineEditor
  title={`${unitDefinition(catalog, unit.definitionId).name} #${unit.id}`}
  subtitle={groupName ? `Group: ${groupName}` : ''}
  effective={resolved.effective}
  overrides={unit.doctrine}
  provenance={resolved.provenance}
  {catalog}
  engagementMax={engagementMax(catalog, analysis, [unit])}
  squadRole={squadRole(scenario, unit)}
  {busy}
  {onClose}
  onChange={(field, value) => onDoctrine(unitDoctrineAfter(unit, { set: field, value }))}
  onReset={(fields) => onDoctrine(unitDoctrineAfter(unit, { reset: fields }))}
  onApplyPreset={onDoctrine}
  {onRemove}
/>
{#if inventory.inventory}
  <InventoryDisplay {catalog} inventory={inventory.inventory} />
{:else if inventory.ready}
  <section class="editor inventory" data-testid="inventory">
    <h3>Starting inventory</h3>
    <p data-testid="inventory-unresolved">
      Inventory unresolved — fix unknown unit or loadout errors.
    </p>
  </section>
{:else}
  <section class="editor inventory" data-testid="inventory">
    <h3>Starting inventory</h3>
    <p data-testid="inventory-pending">Loading inventory…</p>
  </section>
{/if}
