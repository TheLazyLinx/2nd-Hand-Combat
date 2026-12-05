<script lang="ts">
  /**
   * One plan slot's step list (main queue or a Plan B/C branch): numbered steps with their map
   * point, a "when it finishes" selector with its value, and a remove button. Edits go out
   * through callbacks; the builder owns the draft.
   */
  import {
    COMPLETION_KINDS,
    completionOfKind,
    payloadLabel,
    payloadPoint,
  } from '../../lib/order-plan';
  import type { OrderStep, Scenario, StepCompletion } from '../../lib/types';
  import PlanConditionField from './PlanConditionField.svelte';

  interface Props {
    scenario: Scenario;
    disabled: boolean;
    steps: readonly OrderStep[];
    onCompletion: (index: number, completion: StepCompletion) => void;
    onRemove: (index: number) => void;
  }

  let { scenario, disabled, steps, onCompletion, onRemove }: Props = $props();

  const hasObjectives = $derived(scenario.objectiveZones.length > 0);

  function stepText(step: OrderStep): string {
    const p = payloadPoint(step.payload);
    const where = p ? ` (${p.x.toFixed(0)}, ${p.y.toFixed(0)})` : '';
    return `${payloadLabel(scenario, step.payload)}${where}`;
  }
</script>

{#if steps.length === 0}
  <p class="plan-empty">No steps yet.</p>
{:else}
  <ol class="plan-steps">
    {#each steps as step, i (i)}
      <li data-testid="plan-step">
        <span class="plan-step-text">{i + 1}. {stepText(step)}</span>
        <div class="plan-step-controls">
          <select
            aria-label="Advance when"
            data-testid="plan-step-completion"
            {disabled}
            value={step.advanceWhen.kind}
            onchange={(e) =>
              onCompletion(
                i,
                completionOfKind(e.currentTarget.value as StepCompletion['kind'], scenario),
              )}
          >
            {#each COMPLETION_KINDS as k (k.kind)}
              {#if k.kind !== 'onObjectiveCaptured' || hasObjectives}
                <option value={k.kind}>{k.label}</option>
              {/if}
            {/each}
          </select>
          <PlanConditionField
            {scenario}
            {disabled}
            condition={step.advanceWhen}
            onChange={(v) => onCompletion(i, completionOfKind(step.advanceWhen.kind, scenario, v))}
          />
          <button
            class="plan-remove"
            aria-label="Remove step"
            {disabled}
            onclick={() => onRemove(i)}
          >
            ✕
          </button>
        </div>
      </li>
    {/each}
  </ol>
{/if}
