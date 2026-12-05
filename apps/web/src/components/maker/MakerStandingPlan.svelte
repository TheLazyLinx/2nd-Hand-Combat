<script lang="ts">
  /**
   * Map Maker group standing plan (schema v7, ADR 0024 §3): the stacked steps and Plan B/C
   * branches a squad starts executing at tick 0 in Vanilla Doctrine and Officer Mode. Reuses the
   * Officer Mode plan builder at engine capacity; map clicks while recording add a step of the
   * chosen kind (wired by `MapMaker`). An empty plan removes the field. Rust validates it.
   */
  import {
    EMPTY_PLAN,
    ENGINE_MAX_BRANCHES,
    ENGINE_MAX_STEPS,
    type ArmedOrderTool,
    type PlanDraft,
    type PlanSlot,
  } from '../../lib/order-plan';
  import type { GroupDefinition, Scenario } from '../../lib/types';
  import OfficerPlanBuilder from '../officer/OfficerPlanBuilder.svelte';

  /** Map-click step kinds offered while recording a standing plan. */
  const STANDING_PLAN_TOOLS: readonly { tool: ArmedOrderTool; label: string }[] = [
    { tool: 'moveAdvance', label: 'Move / Advance' },
    { tool: 'holdAtPoint', label: 'Hold at point' },
    { tool: 'assaultCharge', label: 'Assault / Charge' },
    { tool: 'fallBackRally', label: 'Fall back / Rally' },
    { tool: 'beatenZone', label: 'Beaten zone (8 m)' },
  ];

  interface Props {
    scenario: Scenario;
    group: GroupDefinition;
    recording: PlanSlot | null;
    recordTool: ArmedOrderTool;
    onRecording: (slot: PlanSlot | null) => void;
    onRecordTool: (tool: ArmedOrderTool) => void;
    onEdit: (change: (scenario: Scenario) => void) => void;
  }

  let { scenario, group, recording, recordTool, onRecording, onRecordTool, onEdit }: Props =
    $props();

  const draft = $derived<PlanDraft>(group.standingPlan ?? EMPTY_PLAN);
  const toolLabel = $derived(
    STANDING_PLAN_TOOLS.find((t) => t.tool === recordTool)?.label ?? 'Move / Advance',
  );

  function store(next: PlanDraft) {
    const id = group.id;
    onEdit((s) => {
      const target = s.groups.find((g) => g.id === id);
      if (!target) return;
      if (next.steps.length === 0 && next.contingencies.length === 0) delete target.standingPlan;
      else target.standingPlan = { steps: next.steps, contingencies: next.contingencies };
    });
  }
</script>

<div class="controls" data-testid="group-standing-plan">
  <strong>Standing plan</strong>
  <label>
    Map click adds <select
      aria-label="Standing plan step kind"
      data-testid="standing-plan-tool"
      value={recordTool}
      onchange={(e) => onRecordTool(e.currentTarget.value as ArmedOrderTool)}
    >
      {#each STANDING_PLAN_TOOLS as t (t.tool)}
        <option value={t.tool}>{t.label}</option>
      {/each}
    </select>
  </label>
</div>
<OfficerPlanBuilder
  {scenario}
  caps={{ steps: ENGINE_MAX_STEPS, branches: ENGINE_MAX_BRANCHES }}
  capsNote="Starts at the first tick in Skirmish and Officer Mode: up to 4 steps and 2 contingency plans."
  recordHint={`click the map to add a ${toolLabel} step.`}
  groupId={group.id}
  disabled={false}
  {draft}
  {recording}
  onDraftChange={store}
  onRecordingChange={onRecording}
/>
