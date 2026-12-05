<script lang="ts">
  /**
   * Value editor for one plan condition (step completion or contingency trigger): an objective
   * picker, a number field, or an empty grid cell when the condition carries no value.
   */
  import { conditionValue } from '../../lib/order-plan';
  import type { ContingencyTrigger, Scenario, StepCompletion } from '../../lib/types';

  interface Props {
    scenario: Scenario;
    disabled: boolean;
    condition: StepCompletion | ContingencyTrigger;
    onChange: (value: number) => void;
  }

  let { scenario, disabled, condition, onChange }: Props = $props();

  const value = $derived(conditionValue(condition));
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
