<script lang="ts">
  /**
   * Selected-entity property controls (soldier, group, faction, obstacle, patrol, objective,
   * heavy MG) and the live validation panel for MapMaker. Doctrine, group links and the schema v7
   * editors (`MakerGroupPanel`, `MakerEmplacedPanel`, `MakerSoldierCondition`) edit the draft
   * through `onEdit` with the pure `lib/editor-*.ts` helpers; Rust validates the result.
   */
  import {
    orderedGroupsForFaction,
    resolveFactionDoctrineLocal,
    unitEffectiveDoctrine,
  } from '../../lib/doctrine';
  import {
    applyDoctrinePreset,
    resetDoctrineFields,
    setDoctrineField,
    type DoctrineLevel,
  } from '../../lib/editor-doctrine';
  import { assignUnitGroup } from '../../lib/editor-entities';
  import { engagementMax, resolvedUnitInventory, unitDefinition } from '../../lib/factions';
  import type {
    Catalog,
    Doctrine,
    DoctrineOverrides,
    EmplacedWeaponPlacement,
    FactionDefinition,
    GroupDefinition,
    ObjectiveZoneDefinition,
    Obstacle,
    Point,
    Scenario,
    ScenarioAnalysis,
    UnitPlacement,
  } from '../../lib/types';
  import DoctrineEditor from '../DoctrineEditor.svelte';
  import InventoryDisplay from '../InventoryDisplay.svelte';
  import type { ArmedOrderTool, PlanSlot } from '../../lib/order-plan';
  import MakerEmplacedPanel from './MakerEmplacedPanel.svelte';
  import MakerGroupPanel from './MakerGroupPanel.svelte';
  import MakerObjectivePanel from './MakerObjectivePanel.svelte';
  import MakerSoldierCondition from './MakerSoldierCondition.svelte';

  interface Props {
    catalog: Catalog;
    scenario: Scenario;
    selectedUnit: UnitPlacement | null;
    selectedGroup: GroupDefinition | null;
    selectedFaction: FactionDefinition | null;
    selectedObstacle: Obstacle | null;
    selectedPatrol: Point | null;
    selectedPatrolIndex: number | null;
    selectedObjective: ObjectiveZoneDefinition | null;
    selectedEmplaced: EmplacedWeaponPlacement | null;
    planRecording: PlanSlot | null;
    planTool: ArmedOrderTool;
    analysis: ScenarioAnalysis | null;
    checking: boolean;
    onMoveSelected: (axis: 'x' | 'y', value: number) => void;
    onChangeFaction: (faction: number) => void;
    onRenameGroup: (groupId: number, input: HTMLInputElement) => void;
    onDeleteGroup: (groupId: number) => void;
    onUpdateObjective: (id: number, patch: Partial<ObjectiveZoneDefinition>) => void;
    onClearSelection: () => void;
    onRemoveSelected: () => void;
    onSizeObstacle: (axis: 'width' | 'height', value: number) => void;
    onObstacleHeight: (heightMetres: number) => void;
    onReorderPatrol: (direction: number) => void;
    onPlanRecording: (slot: PlanSlot | null) => void;
    onPlanTool: (tool: ArmedOrderTool) => void;
    onEdit: (change: (scenario: Scenario) => void) => void;
  }

  let {
    catalog,
    scenario,
    selectedUnit,
    selectedGroup,
    selectedFaction,
    selectedObstacle,
    selectedPatrol,
    selectedPatrolIndex,
    selectedObjective,
    selectedEmplaced,
    planRecording,
    planTool,
    analysis,
    checking,
    onMoveSelected,
    onChangeFaction,
    onRenameGroup,
    onDeleteGroup,
    onUpdateObjective,
    onClearSelection,
    onRemoveSelected,
    onSizeObstacle,
    onObstacleHeight,
    onReorderPatrol,
    onPlanRecording,
    onPlanTool,
    onEdit,
  }: Props = $props();

  const resolvedUnit = $derived(
    selectedUnit
      ? unitEffectiveDoctrine(analysis, scenario, selectedUnit, catalog.defaultDoctrine)
      : null,
  );
  const resolvedFaction = $derived(
    selectedFaction ? resolveFactionDoctrineLocal(selectedFaction, catalog.defaultDoctrine) : null,
  );
  const unitGroupOptions = $derived(
    selectedUnit ? orderedGroupsForFaction(scenario.groups, selectedUnit.faction) : [],
  );
  const factionUnits = $derived(
    selectedFaction ? scenario.units.filter((u) => u.faction === selectedFaction.id) : [],
  );

  /** `DoctrineEditor` callbacks editing the overrides of `level` entity `id`. */
  function doctrineEdits(level: DoctrineLevel, id: number) {
    return {
      onChange: <K extends keyof Doctrine>(field: K, value: Doctrine[K]) =>
        onEdit((s) => setDoctrineField(s, level, id, field, value)),
      onReset: (fields: (keyof Doctrine)[]) =>
        onEdit((s) => resetDoctrineFields(s, level, id, fields)),
      onApplyPreset: (overrides: DoctrineOverrides) =>
        onEdit((s) => applyDoctrinePreset(s, level, id, overrides)),
    };
  }
</script>

{#if selectedUnit || selectedPatrol || selectedObstacle}
  <div class="controls">
    <strong>Selected position</strong><label>
      X <input
        aria-label="Selected X"
        type="number"
        step="0.5"
        value={selectedUnit?.position.x ?? selectedPatrol?.x ?? selectedObstacle?.x}
        onchange={(e) => onMoveSelected('x', Number(e.currentTarget.value))}
      />
    </label><label>
      Y <input
        aria-label="Selected Y"
        type="number"
        step="0.5"
        value={selectedUnit?.position.y ?? selectedPatrol?.y ?? selectedObstacle?.y}
        onchange={(e) => onMoveSelected('y', Number(e.currentTarget.value))}
      />
    </label>
  </div>
{/if}
{#if selectedUnit && resolvedUnit}
  <div class="controls">
    <label>
      Selected faction <select
        aria-label="Selected faction"
        value={selectedUnit.faction}
        onchange={(e) => onChangeFaction(Number(e.currentTarget.value))}
      >
        {#each scenario.factions as side (side.id)}<option value={side.id}>
            {side.name}
          </option>{/each}
      </select>
    </label>
    <label>
      Assigned group <select
        aria-label="Assigned group"
        data-testid="unit-group"
        value={selectedUnit.group === undefined ? '' : String(selectedUnit.group)}
        onchange={(e) => {
          const id = selectedUnit.id;
          const value = e.currentTarget.value;
          const groupId = value === '' ? undefined : Number(value);
          onEdit((s) => assignUnitGroup(s, id, groupId));
        }}
      >
        <option value="">Ungrouped</option>
        {#each unitGroupOptions as { group, depth } (group.id)}
          <option value={String(group.id)}>
            {'— '.repeat(depth)}{group.name}
          </option>
        {/each}
      </select>
    </label>
  </div>
  {@const unitInventory = resolvedUnitInventory(analysis, selectedUnit.id)}
  <DoctrineEditor
    title={`${unitDefinition(catalog, selectedUnit.definitionId).name} #${selectedUnit.id}`}
    effective={resolvedUnit.effective}
    overrides={selectedUnit.doctrine}
    provenance={resolvedUnit.provenance}
    {catalog}
    engagementMax={engagementMax(catalog, analysis, [selectedUnit])}
    busy={false}
    onClose={onClearSelection}
    {...doctrineEdits('unit', selectedUnit.id)}
    onRemove={onRemoveSelected}
  />{#if unitInventory.inventory}<InventoryDisplay
      {catalog}
      inventory={unitInventory.inventory}
    />{:else if unitInventory.ready}<section class="editor inventory" data-testid="inventory">
      <h3>Starting inventory</h3>
      <p data-testid="inventory-unresolved">
        Inventory unresolved — fix unknown unit or loadout errors.
      </p>
    </section>{:else}<section class="editor inventory" data-testid="inventory">
      <h3>Starting inventory</h3>
      <p data-testid="inventory-pending">Loading inventory…</p>
    </section>{/if}
{/if}
{#if selectedUnit}
  <MakerSoldierCondition {catalog} unit={selectedUnit} {onEdit} />
{/if}
{#if selectedGroup}
  <MakerGroupPanel
    {catalog}
    {scenario}
    {analysis}
    group={selectedGroup}
    {planRecording}
    {planTool}
    {onPlanRecording}
    {onPlanTool}
    {onEdit}
    onRename={onRenameGroup}
    onDelete={onDeleteGroup}
    onClose={onClearSelection}
  />
{/if}
{#if selectedFaction && resolvedFaction}
  <DoctrineEditor
    eyebrow="FACTION DOCTRINE"
    title={selectedFaction.name}
    testId="faction-doctrine-editor"
    idPrefix="faction-"
    effective={resolvedFaction.effective}
    overrides={selectedFaction.doctrine}
    provenance={resolvedFaction.provenance}
    {catalog}
    engagementMax={engagementMax(catalog, analysis, factionUnits)}
    busy={false}
    onClose={onClearSelection}
    {...doctrineEdits('faction', selectedFaction.id)}
  />
{/if}
{#if selectedObstacle}
  <div class="controls">
    <strong>Obstacle</strong><label>
      Width <input
        aria-label="Obstacle width"
        type="number"
        min="1"
        max={scenario.map.width - selectedObstacle.x}
        value={selectedObstacle.width}
        onchange={(e) => onSizeObstacle('width', Number(e.currentTarget.value))}
      />
    </label><label>
      Depth <input
        aria-label="Obstacle depth"
        type="number"
        min="1"
        max={scenario.map.height - selectedObstacle.y}
        value={selectedObstacle.height}
        onchange={(e) => onSizeObstacle('height', Number(e.currentTarget.value))}
      />
    </label><label>
      Height (m) <input
        type="number"
        min="0.1"
        max={catalog.editorRules.maxObstacleHeight}
        step="0.1"
        value={selectedObstacle.heightMetres}
        onchange={(e) => onObstacleHeight(Number(e.currentTarget.value))}
      />
    </label><button onclick={onRemoveSelected}>Delete obstacle</button>
  </div>
{/if}
{#if selectedPatrol && selectedPatrolIndex !== null}
  <div class="controls">
    <strong>Patrol point {selectedPatrolIndex + 1}</strong><button
      onclick={() => onReorderPatrol(-1)}
    >
      Move earlier
    </button><button onclick={() => onReorderPatrol(1)}>Move later</button><button
      onclick={onRemoveSelected}
    >
      Delete patrol point
    </button>
  </div>
{/if}
{#if selectedEmplaced}
  <MakerEmplacedPanel
    {catalog}
    {scenario}
    mount={selectedEmplaced}
    {onEdit}
    onMove={onMoveSelected}
    onRemove={onRemoveSelected}
  />
{/if}
{#if selectedObjective}
  <MakerObjectivePanel
    {scenario}
    objective={selectedObjective}
    onUpdate={(patch) => onUpdateObjective(selectedObjective.id, patch)}
    onRemove={onRemoveSelected}
  />
{/if}
<section aria-label="Validation">
  <h2>Validation</h2>
  {#if checking}<p>Checking scenario…</p>{:else if analysis}<p>
      {analysis.canStart
        ? 'Ready to test'
        : analysis.structuralValid
          ? 'Draft can be saved; resolve issues to test.'
          : 'Fix structural issues before saving.'}
    </p>
    {#each analysis.issues as issue, index (index)}<p class:error={issue.severity === 'error'}>
        {issue.severity}: {issue.message}
      </p>{/each}{/if}
</section>
