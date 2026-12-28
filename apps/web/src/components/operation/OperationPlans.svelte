<script lang="ts">
  /**
   * The choice between the plans the author wrote for the battle to come, in the briefing or the
   * break. Nothing is shown when there is no choice. Presentation only.
   */
  import type { OperationPlan } from '../../lib/types';

  interface Props {
    plans: readonly OperationPlan[];
    battle: 'first' | 'second';
    chosen: number;
    busy: boolean;
    onChoose: (index: number) => void;
  }

  let { plans, battle, chosen, busy, onChoose }: Props = $props();
</script>

{#if plans.length > 1}
  <fieldset data-testid="operation-plans" disabled={busy}>
    <legend>Plan for the {battle} battle</legend>
    {#each plans as plan, i (i)}
      <label>
        <input
          type="radio"
          name="operation-plan"
          data-testid={`plan-${i}`}
          checked={chosen === i}
          onchange={() => onChoose(i)}
        />
        <span><strong>{plan.name}</strong><small>{plan.description}</small></span>
      </label>
    {/each}
  </fieldset>
{/if}

<style>
  fieldset {
    margin: 16px;
    padding: 0;
    border: 0;
    font-size: 12px;
    line-height: 1.45;
  }
  legend {
    margin-bottom: 6px;
    padding: 0;
    font-weight: 700;
  }
  label {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    margin-top: 6px;
    padding: 8px 10px;
    border: 1px solid var(--line);
  }
  label:has(:checked) {
    border-color: var(--accent);
    background: #fbf8ef;
  }
  strong,
  small {
    display: block;
  }
</style>
