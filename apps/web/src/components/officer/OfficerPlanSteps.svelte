<script lang="ts">
  /**
   * One plan slot's step list (main queue or a Plan B/C branch): numbered steps with their map
   * point, a "when it finishes" selector with its value, and a remove button. Edits go out
   * through callbacks; the builder owns the draft.
   */
  import { formatWhole } from '../../lib/format';
  import Icon from '../Icon.svelte';
  import {
    COMPLETION_KINDS,
    completionOfKind,
    payloadLabel,
    payloadPoint,
    waitableGroups,
  } from '../../lib/order-plan';
  import type { OrderStep, Scenario, StepCompletion } from '../../lib/types';
  import PlanConditionField from './PlanConditionField.svelte';

  interface Props {
    scenario: Scenario;
    disabled: boolean;
    steps: readonly OrderStep[];
    /** The squad whose plan this is (for "after another squad's step"). */
    planGroupId: number | null;
    onCompletion: (index: number, completion: StepCompletion) => void;
    onRemove: (index: number) => void;
  }

  let { scenario, disabled, steps, planGroupId, onCompletion, onRemove }: Props = $props();

  const hasObjectives = $derived(scenario.objectiveZones.length > 0);
  const canWait = $derived(waitableGroups(scenario, planGroupId).length > 0);

  function stepText(step: OrderStep): string {
    const p = payloadPoint(step.payload);
    const where = p ? ` (${formatWhole(p.x)}, ${formatWhole(p.y)})` : '';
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
                completionOfKind(
                  e.currentTarget.value as StepCompletion['kind'],
                  scenario,
                  undefined,
                  0,
                  planGroupId,
                ),
              )}
          >
            {#each COMPLETION_KINDS as k (k.kind)}
              {#if (k.kind !== 'onObjectiveCaptured' || hasObjectives) && (k.kind !== 'onGroupStepCompleted' || canWait || step.advanceWhen.kind === k.kind)}
                <option value={k.kind}>{k.label}</option>
              {/if}
            {/each}
          </select>
          <PlanConditionField
            {scenario}
            {disabled}
            condition={step.advanceWhen}
            {planGroupId}
            onChange={(v, stepIndex) =>
              onCompletion(
                i,
                completionOfKind(step.advanceWhen.kind, scenario, v, stepIndex, planGroupId),
              )}
          />
          <button
            class="plan-remove"
            aria-label="Remove step"
            {disabled}
            onclick={() => onRemove(i)}
          >
            <Icon name="close" size={14} />
          </button>
        </div>
      </li>
    {/each}
  </ol>
{/if}
