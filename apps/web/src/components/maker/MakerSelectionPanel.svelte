<script lang="ts">
  /**
   * Selected-entity property controls (soldier, group, faction, obstacle, patrol)
   * and live validation panel for MapMaker.
   */
  import {
    groupEffectiveDoctrine,
    groupSubtreeIds,
    orderedGroupsForFaction,
    resolveFactionDoctrineLocal,
    unitEffectiveDoctrine,
    validParentOptions,
  } from '../../lib/doctrine';
  import { engagementMax, resolvedUnitInventory, unitDefinition } from '../../lib/factions';
  import type {
    Catalog,
    Doctrine,
    DoctrineOverrides,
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
    analysis: ScenarioAnalysis | null;
    checking: boolean;
    onMoveSelected: (axis: 'x' | 'y', value: number) => void;
    onChangeFaction: (faction: number) => void;
    onAssignUnitGroup: (groupId: number | undefined) => void;
    onChangeDoctrine: (field: keyof Doctrine, value: Doctrine[keyof Doctrine]) => void;
    onResetUnitDoctrine: (field: keyof Doctrine) => void;
    onApplyUnitPreset: (overrides: DoctrineOverrides) => void;
    onRenameGroup: (groupId: number, input: HTMLInputElement) => void;
    onSetGroupParent: (groupId: number, parentId: number | undefined) => void;
    onSetGroupLeader: (groupId: number, leaderId: number | undefined) => void;
    onChangeGroupDoctrine: (
      groupId: number,
      field: keyof Doctrine,
      value: Doctrine[keyof Doctrine],
    ) => void;
    onResetGroupDoctrine: (groupId: number, field: keyof Doctrine) => void;
    onApplyGroupPreset: (groupId: number, overrides: DoctrineOverrides) => void;
    onDeleteGroup: (groupId: number) => void;
    onChangeFactionDoctrine: (
      factionId: number,
      field: keyof Doctrine,
      value: Doctrine[keyof Doctrine],
    ) => void;
    onResetFactionDoctrine: (factionId: number, field: keyof Doctrine) => void;
    onApplyFactionPreset: (factionId: number, overrides: DoctrineOverrides) => void;
    onUpdateObjective: (id: number, patch: Partial<ObjectiveZoneDefinition>) => void;
    onClearSelection: () => void;
    onRemoveSelected: () => void;
    onSizeObstacle: (axis: 'width' | 'height', value: number) => void;
    onObstacleHeight: (heightMetres: number) => void;
    onReorderPatrol: (direction: number) => void;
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
    analysis,
    checking,
    onMoveSelected,
    onChangeFaction,
    onAssignUnitGroup,
    onChangeDoctrine,
    onResetUnitDoctrine,
    onApplyUnitPreset,
    onRenameGroup,
    onSetGroupParent,
    onSetGroupLeader,
    onChangeGroupDoctrine,
    onResetGroupDoctrine,
    onApplyGroupPreset,
    onDeleteGroup,
    onChangeFactionDoctrine,
    onResetFactionDoctrine,
    onApplyFactionPreset,
    onUpdateObjective,
    onClearSelection,
    onRemoveSelected,
    onSizeObstacle,
    onObstacleHeight,
    onReorderPatrol,
  }: Props = $props();

  const resolvedUnit = $derived(
    selectedUnit
      ? unitEffectiveDoctrine(analysis, scenario, selectedUnit, catalog.defaultDoctrine)
      : null,
  );
  const resolvedGroup = $derived(
    selectedGroup
      ? groupEffectiveDoctrine(analysis, scenario, selectedGroup.id, catalog.defaultDoctrine)
      : null,
  );
  const resolvedFaction = $derived(
    selectedFaction ? resolveFactionDoctrineLocal(selectedFaction, catalog.defaultDoctrine) : null,
  );
  const unitGroupOptions = $derived(
    selectedUnit ? orderedGroupsForFaction(scenario.groups, selectedUnit.faction) : [],
  );
  const groupParentOptions = $derived(
    selectedGroup
      ? validParentOptions(scenario.groups, selectedGroup.id, selectedGroup.faction)
      : [],
  );
  const groupDirectMembers = $derived(
    selectedGroup ? scenario.units.filter((u) => u.group === selectedGroup.id) : [],
  );
  const groupSubtreeUnits = $derived.by(() => {
    if (!selectedGroup) return [];
    const ids = groupSubtreeIds(scenario.groups, selectedGroup.id);
    return scenario.units.filter((u) => u.group !== undefined && ids.has(u.group));
  });
  const factionUnits = $derived(
    selectedFaction ? scenario.units.filter((u) => u.faction === selectedFaction.id) : [],
  );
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
        onchange={(e) =>
          onAssignUnitGroup(
            e.currentTarget.value === '' ? undefined : Number(e.currentTarget.value),
          )}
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
    onChange={onChangeDoctrine}
    onReset={onResetUnitDoctrine}
    onApplyPreset={onApplyUnitPreset}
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
{#if selectedGroup && resolvedGroup}
  <div class="controls" data-testid="selected-group-controls">
    <strong>Group #{selectedGroup.id}</strong>
    <label>
      Name <input
        aria-label="Group name"
        data-testid="group-name"
        maxlength="64"
        value={selectedGroup.name}
        onchange={(e) => onRenameGroup(selectedGroup.id, e.currentTarget)}
      />
    </label>
    <label>
      Parent group <select
        aria-label="Parent group"
        data-testid="group-parent"
        value={selectedGroup.parent === undefined ? '' : String(selectedGroup.parent)}
        onchange={(e) =>
          onSetGroupParent(
            selectedGroup.id,
            e.currentTarget.value === '' ? undefined : Number(e.currentTarget.value),
          )}
      >
        <option value="">None (top-level)</option>
        {#each groupParentOptions as candidate (candidate.id)}
          <option value={String(candidate.id)}>{candidate.name}</option>
        {/each}
      </select>
    </label>
    <label>
      Designated leader <select
        aria-label="Group leader"
        data-testid="group-leader"
        value={selectedGroup.leader === undefined ? '' : String(selectedGroup.leader)}
        onchange={(e) =>
          onSetGroupLeader(
            selectedGroup.id,
            e.currentTarget.value === '' ? undefined : Number(e.currentTarget.value),
          )}
      >
        <option value="">None (lowest living ID)</option>
        {#each groupDirectMembers as member (member.id)}
          <option value={String(member.id)}>
            #{member.id}
            {unitDefinition(catalog, member.definitionId).name}
          </option>
        {/each}
      </select>
    </label>
  </div>
  <DoctrineEditor
    eyebrow="GROUP DOCTRINE"
    title={selectedGroup.name}
    testId="group-doctrine-editor"
    idPrefix="group-"
    effective={resolvedGroup.effective}
    overrides={selectedGroup.doctrine}
    provenance={resolvedGroup.provenance}
    {catalog}
    engagementMax={engagementMax(catalog, analysis, groupSubtreeUnits)}
    busy={false}
    onClose={onClearSelection}
    onChange={(field, value) => onChangeGroupDoctrine(selectedGroup.id, field, value)}
    onReset={(field) => onResetGroupDoctrine(selectedGroup.id, field)}
    onApplyPreset={(overrides) => onApplyGroupPreset(selectedGroup.id, overrides)}
    onRemove={() => onDeleteGroup(selectedGroup.id)}
    removeLabel="Delete group"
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
    onChange={(field, value) => onChangeFactionDoctrine(selectedFaction.id, field, value)}
    onReset={(field) => onResetFactionDoctrine(selectedFaction.id, field)}
    onApplyPreset={(overrides) => onApplyFactionPreset(selectedFaction.id, overrides)}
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
{#if selectedObjective}
  <div class="controls" data-testid="selected-objective-controls">
    <strong>Objective #{selectedObjective.id}</strong>
    <label>
      Name <input
        aria-label="Objective name"
        data-testid="objective-name"
        maxlength="64"
        value={selectedObjective.name}
        onchange={(e) => onUpdateObjective(selectedObjective.id, { name: e.currentTarget.value })}
      />
    </label>
    <label>
      Hold (s) <input
        aria-label="Objective hold seconds"
        data-testid="objective-hold-seconds"
        type="number"
        min="1"
        max="600"
        step="1"
        value={selectedObjective.holdSeconds}
        onchange={(e) =>
          onUpdateObjective(selectedObjective.id, { holdSeconds: Number(e.currentTarget.value) })}
      />
    </label>
    <label>
      Initial owner <select
        aria-label="Objective initial owner"
        data-testid="objective-owner"
        value={selectedObjective.initialOwner === undefined
          ? ''
          : String(selectedObjective.initialOwner)}
        onchange={(e) => {
          const val = e.currentTarget.value;
          onUpdateObjective(selectedObjective.id, {
            initialOwner: val === '' ? undefined : Number(val),
          });
        }}
      >
        <option value="">Neutral</option>
        {#each scenario.factions as side (side.id)}
          <option value={String(side.id)}>{side.name}</option>
        {/each}
      </select>
    </label>
    {#if selectedObjective.shape.kind === 'circle'}
      <label>
        Radius (m) <input
          aria-label="Objective radius"
          data-testid="objective-radius"
          type="number"
          min="1"
          max="128"
          step="0.5"
          value={selectedObjective.shape.radius}
          onchange={(e) => {
            if (selectedObjective.shape.kind === 'circle') {
              onUpdateObjective(selectedObjective.id, {
                shape: {
                  ...selectedObjective.shape,
                  radius: Number(e.currentTarget.value),
                },
              });
            }
          }}
        />
      </label>
    {:else}
      <label>
        Width (m) <input
          aria-label="Objective width"
          type="number"
          min="1"
          max={scenario.map.width}
          step="1"
          value={selectedObjective.shape.width}
          onchange={(e) => {
            if (selectedObjective.shape.kind === 'rect') {
              onUpdateObjective(selectedObjective.id, {
                shape: { ...selectedObjective.shape, width: Number(e.currentTarget.value) },
              });
            }
          }}
        />
      </label>
      <label>
        Height (m) <input
          aria-label="Objective height"
          type="number"
          min="1"
          max={scenario.map.height}
          step="1"
          value={selectedObjective.shape.height}
          onchange={(e) => {
            if (selectedObjective.shape.kind === 'rect') {
              onUpdateObjective(selectedObjective.id, {
                shape: { ...selectedObjective.shape, height: Number(e.currentTarget.value) },
              });
            }
          }}
        />
      </label>
    {/if}
    <button data-testid="delete-objective" onclick={onRemoveSelected}>Delete objective</button>
  </div>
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
