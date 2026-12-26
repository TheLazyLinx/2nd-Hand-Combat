<script lang="ts">
  /**
   * Map Maker selected-group controls: name, parent group, designated leader, group doctrine
   * overrides/presets with provenance, delete, and the standing plan (`MakerStandingPlan`).
   * Edits the draft through `onEdit` with the pure `lib/editor-doctrine.ts` helpers; names go
   * through `onRename` so invalid input can be reported. Rust validates the hierarchy.
   */
  import { groupEffectiveDoctrine, groupSubtreeIds, validParentOptions } from '../../lib/doctrine';
  import {
    NAME_MAX,
    resetDoctrineFields,
    setDoctrineField,
    setDoctrineOverrides,
    setGroupLink,
  } from '../../lib/editor-doctrine';
  import { engagementMax, unitDefinition } from '../../lib/factions';
  import type { ArmedOrderTool, PlanSlot } from '../../lib/order-plan';
  import type { Catalog, GroupDefinition, Scenario, ScenarioAnalysis } from '../../lib/types';
  import DoctrineEditor from '../DoctrineEditor.svelte';
  import MakerStandingPlan from './MakerStandingPlan.svelte';

  interface Props {
    catalog: Catalog;
    scenario: Scenario;
    analysis: ScenarioAnalysis | null;
    group: GroupDefinition;
    planRecording: PlanSlot | null;
    planTool: ArmedOrderTool;
    onPlanRecording: (slot: PlanSlot | null) => void;
    onPlanTool: (tool: ArmedOrderTool) => void;
    onEdit: (change: (scenario: Scenario) => void) => void;
    onRename: (groupId: number, input: HTMLInputElement) => void;
    onDelete: (groupId: number) => void;
    onClose: () => void;
  }

  let {
    catalog,
    scenario,
    analysis,
    group,
    planRecording,
    planTool,
    onPlanRecording,
    onPlanTool,
    onEdit,
    onRename,
    onDelete,
    onClose,
  }: Props = $props();

  const resolved = $derived(
    groupEffectiveDoctrine(analysis, scenario, group.id, catalog.defaultDoctrine),
  );
  const parentOptions = $derived(validParentOptions(scenario.groups, group.id, group.faction));
  const directMembers = $derived(scenario.units.filter((u) => u.group === group.id));
  const subtreeUnits = $derived.by(() => {
    const ids = groupSubtreeIds(scenario.groups, group.id);
    return scenario.units.filter((u) => u.group !== undefined && ids.has(u.group));
  });

  const optionalId = (value: string) => (value === '' ? undefined : Number(value));
</script>

{#if resolved}
  <div class="controls" data-testid="selected-group-controls">
    <strong>Group #{group.id}</strong>
    <label>
      Name <input
        aria-label="Group name"
        data-testid="group-name"
        maxlength={NAME_MAX}
        value={group.name}
        onchange={(e) => onRename(group.id, e.currentTarget)}
      />
    </label>
    <label>
      Parent group <select
        aria-label="Parent group"
        data-testid="group-parent"
        value={group.parent === undefined ? '' : String(group.parent)}
        onchange={(e) => {
          const parent = optionalId(e.currentTarget.value);
          onEdit((s) => setGroupLink(s, group.id, 'parent', parent));
        }}
      >
        <option value="">None (top-level)</option>
        {#each parentOptions as candidate (candidate.id)}
          <option value={String(candidate.id)}>{candidate.name}</option>
        {/each}
      </select>
    </label>
    <label>
      Designated leader <select
        aria-label="Group leader"
        data-testid="group-leader"
        value={group.leader === undefined ? '' : String(group.leader)}
        onchange={(e) => {
          const leader = optionalId(e.currentTarget.value);
          onEdit((s) => setGroupLink(s, group.id, 'leader', leader));
        }}
      >
        <option value="">None (lowest living ID)</option>
        {#each directMembers as member (member.id)}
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
    title={group.name}
    testId="group-doctrine-editor"
    idPrefix="group-"
    effective={resolved.effective}
    overrides={group.doctrine}
    provenance={resolved.provenance}
    {catalog}
    engagementMax={engagementMax(catalog, analysis, subtreeUnits)}
    busy={false}
    {onClose}
    onChange={(field, value) => onEdit((s) => setDoctrineField(s, 'group', group.id, field, value))}
    onReset={(fields) => onEdit((s) => resetDoctrineFields(s, 'group', group.id, fields))}
    onApplyPreset={(overrides) =>
      onEdit((s) => setDoctrineOverrides(s, 'group', group.id, overrides))}
    onRemove={() => onDelete(group.id)}
    removeLabel="Delete group"
  />
{/if}
<MakerStandingPlan
  {scenario}
  {group}
  recording={planRecording}
  recordTool={planTool}
  onRecording={onPlanRecording}
  onRecordTool={onPlanTool}
  {onEdit}
/>
