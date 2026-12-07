<script lang="ts">
  /**
   * Value editor for one plan condition (step completion or contingency trigger): an objective
   * picker, a squad picker with its step number (shown 1-based, stored 0-based; ADR 0024 §2a), a
   * number field, or an empty grid cell when the condition carries no value.
   */
  import { conditionValue, groupLabel, waitableGroups } from '../../lib/order-plan';
  import type { ContingencyTrigger, Scenario, StepCompletion } from '../../lib/types';

  interface Props {
    scenario: Scenario;
    disabled: boolean;
    condition: StepCompletion | ContingencyTrigger;
    /** The squad whose plan this is (for the squads it can wait on). */
    planGroupId: number | null;
    /** The new value, and for a squad condition the 0-based step it waits on. */
    onChange: (value: number, stepIndex?: number) => void;
  }

  let { scenario, disabled, condition, planGroupId, onChange }: Props = $props();

  const value = $derived(conditionValue(condition));
  const groups = $derived(waitableGroups(scenario, planGroupId));
</script>

{#if 'objectiveId' in condition}
  <select
    data-testid="plan-condition-objective"
    {disabled}
    value={String(condition.objectiveId)}
    onchange={(e) => onChange(Number(e.currentTarget.value))}
  >
    {#each scenario.objectiveZones as z (z.id)}
      <option value={String(z.id)}>{z.name}</option>
    {/each}
  </select>
{:else if 'groupId' in condition}
  <span class="plan-condition-group">
    <select
      aria-label="Squad to wait for"
      data-testid="plan-condition-group"
      {disabled}
      value={String(condition.groupId)}
      onchange={(e) => onChange(Number(e.currentTarget.value), condition.stepIndex)}
    >
      {#if !groups.some((g) => g.id === condition.groupId)}
        <option value={String(condition.groupId)}>
          {condition.groupId < 0 ? 'Choose a squad…' : groupLabel(scenario, condition.groupId)}
        </option>
      {/if}
      {#each groups as g (g.id)}
        <option value={String(g.id)}>{g.name}</option>
      {/each}
    </select>
    <input
      type="number"
      min="1"
      step="1"
      aria-label="Its step number"
      title="Its step number"
      data-testid="plan-condition-step"
      {disabled}
      value={condition.stepIndex + 1}
      oninput={(e) => {
        const step = Number(e.currentTarget.value);
        if (Number.isInteger(step) && step >= 1) onChange(condition.groupId, step - 1);
      }}
    />
  </span>
{:else if value !== null}
  <input
    type="number"
    min="0"
    step="1"
    data-testid="plan-condition-value"
    {disabled}
    {value}
    oninput={(e) => onChange(Number(e.currentTarget.value))}
  />
{:else}
  <span></span>
{/if}
