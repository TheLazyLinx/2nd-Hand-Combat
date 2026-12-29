<script lang="ts">
  /**
   * Stacked order plan builder (ADR 0024 §2–§3): records a step queue and Plan B/C contingency
   * branches. Officer Mode sends the draft to each selected squad as an `OrderInput.plan` (`onSend`,
   * capacity from the commander's experience); Map Maker edits a group's standing plan in place
   * (no `onSend`, engine capacity). Map clicks append steps while a slot is recording (wired by
   * the parent); this panel edits completions, triggers and labels. Rust validates every plan: the
   * parent passes Rust's `issues` (Officer Mode's order check); this panel never repeats them.
   */
  import {
    addBranch,
    appendStep,
    BRANCH_MAX_STEPS,
    LABEL_MAX,
    removeBranch,
    removeStep,
    setStepCompletion,
    slotHasRoom,
    TRIGGER_KINDS,
    triggerOfKind,
    updateBranch,
    waitableGroups,
    type PlanCaps,
    type PlanDraft,
    type PlanSlot,
  } from '../../lib/order-plan';
  import type { ContingencyTrigger, OrderPayload, Scenario, StepCompletion } from '../../lib/types';
  import OfficerPlanSteps from './OfficerPlanSteps.svelte';
  import Icon from '../Icon.svelte';
  import PlanConditionField from './PlanConditionField.svelte';

  interface Props {
    scenario: Scenario;
    /** Step and contingency capacity, and an optional line explaining it. */
    caps: PlanCaps;
    capsNote?: string | null;
    /** What a map click adds while recording (shown as a hint). */
    recordHint: string;
    groupId: number | null;
    disabled: boolean;
    draft: PlanDraft;
    recording: PlanSlot | null;
    onDraftChange: (draft: PlanDraft) => void;
    onRecordingChange: (slot: PlanSlot | null) => void;
    /** Rust's refusals for the draft; Send stays disabled while there are any. */
    issues?: readonly string[];
    /** A check of the current draft is in flight; Send waits for it. */
    checking?: boolean;
    /** How many squads Send reaches. */
    recipients?: number;
    /** Sends the draft as an order; omitted where the draft is the document itself. */
    onSend?: () => void;
  }

  let {
    scenario,
    caps,
    capsNote = null,
    recordHint,
    groupId,
    disabled,
    draft,
    recording,
    onDraftChange,
    onRecordingChange,
    issues = [],
    checking = false,
    recipients = 1,
    onSend,
  }: Props = $props();
  const editing = $derived(
    !onSend || recording !== null || draft.steps.length > 0 || draft.contingencies.length > 0,
  );
  const hasObjectives = $derived(scenario.objectiveZones.length > 0);
  const canWait = $derived(waitableGroups(scenario, groupId).length > 0);

  /** Standing steps added without a map click. */
  const QUICK_STEPS: readonly { key: string; label: string; payload: OrderPayload }[] = [
    { key: 'hold', label: 'Hold where they stand', payload: { kind: 'hold' } },
    { key: 'line', label: 'Form line', payload: { kind: 'setFormation', formation: 'line' } },
    {
      key: 'skirmishLine',
      label: 'Form skirmish line',
      payload: { kind: 'setFormation', formation: 'skirmishLine' },
    },
    {
      key: 'volley',
      label: 'Volley fire',
      payload: { kind: 'setFireDiscipline', discipline: 'volley' },
    },
    {
      key: 'atWill',
      label: 'Fire at will',
      payload: { kind: 'setFireDiscipline', discipline: 'atWill' },
    },
    {
      key: 'holdFire',
      label: 'Hold fire',
      payload: { kind: 'setFireDiscipline', discipline: 'holdFire' },
    },
  ];

  function slotName(slot: PlanSlot): string {
    return slot === 'main' ? 'main plan' : (draft.contingencies[slot]?.label ?? 'branch');
  }

  function addQuick(key: string) {
    const quick = QUICK_STEPS.find((q) => q.key === key);
    if (quick && recording !== null) {
      onDraftChange(appendStep(draft, recording, quick.payload, caps));
    }
  }

  function toggleRecording(slot: PlanSlot) {
    onRecordingChange(recording === slot ? null : slot);
  }

  function changeCompletion(slot: PlanSlot, index: number, c: StepCompletion) {
    onDraftChange(setStepCompletion(draft, slot, index, c));
  }

  function changeTrigger(index: number, trigger: ContingencyTrigger) {
    onDraftChange(updateBranch(draft, index, { trigger }));
  }

  function dropBranch(index: number) {
    if (recording !== null && recording !== 'main') {
      if (recording === index) onRecordingChange(null);
      else if (recording > index) onRecordingChange(recording - 1);
    }
    onDraftChange(removeBranch(draft, index));
  }
</script>

<section class="editor officer-card plan-builder" data-testid="officer-plan-builder">
  <p class="eyebrow">
    ORDER PLAN · STEPS {draft.steps.length}/{caps.steps} · CONTINGENCIES
    {draft.contingencies.length}/{caps.branches}
  </p>
  {#if groupId === null}
    <p class="plan-empty">Choose a squad recipient to plan a sequence of orders.</p>
  {:else}
    {#if capsNote}
      <p class="plan-meta">{capsNote}</p>
    {/if}
    <div class="plan-row">
      <button
        class:recording={recording === 'main'}
        data-testid="plan-record-main"
        disabled={disabled || (recording !== 'main' && !slotHasRoom(draft, 'main', caps))}
        onclick={() => toggleRecording('main')}
      >
        {recording === 'main' ? 'Stop recording' : 'Record steps'}
      </button>
      {#if editing}<select
          aria-label="Add a standing step"
          data-testid="plan-add-step"
          disabled={disabled || recording === null || !slotHasRoom(draft, recording, caps)}
          value=""
          onchange={(e) => {
            addQuick(e.currentTarget.value);
            e.currentTarget.value = '';
          }}
        >
          <option value="">+ Standing step…</option>
          {#each QUICK_STEPS as q (q.key)}
            <option value={q.key}>{q.label}</option>
          {/each}
        </select>{/if}
    </div>
    {#if recording !== null}
      <p class="plan-hint" data-testid="plan-recording-hint">
        Recording {slotName(recording)}: {recordHint}
      </p>
    {/if}
    {#if editing}
      <OfficerPlanSteps
        {scenario}
        {disabled}
        steps={draft.steps}
        planGroupId={groupId}
        onCompletion={(i, c) => changeCompletion('main', i, c)}
        onRemove={(i) => onDraftChange(removeStep(draft, 'main', i))}
      />

      {#each draft.contingencies as branch, bi (bi)}
        <div class="plan-branch" data-testid="plan-branch">
          <div class="plan-branch-head">
            <input
              aria-label="Contingency label"
              data-testid="plan-branch-label"
              maxlength={LABEL_MAX}
              {disabled}
              value={branch.label}
              oninput={(e) =>
                onDraftChange(updateBranch(draft, bi, { label: e.currentTarget.value }))}
            />
            <button
              class="plan-remove"
              aria-label="Remove contingency"
              {disabled}
              onclick={() => dropBranch(bi)}
            >
              <Icon name="close" size={14} />
            </button>
          </div>
          <div class="plan-step-controls">
            <select
              aria-label="Contingency trigger"
              data-testid="plan-branch-trigger"
              {disabled}
              value={branch.trigger.kind}
              onchange={(e) =>
                changeTrigger(
                  bi,
                  triggerOfKind(
                    e.currentTarget.value as ContingencyTrigger['kind'],
                    scenario,
                    undefined,
                    0,
                    groupId,
                  ),
                )}
            >
              {#each TRIGGER_KINDS as k (k.kind)}
                {#if (k.kind !== 'objectiveCaptured' || hasObjectives) && (k.kind !== 'groupStepCompleted' || canWait || branch.trigger.kind === k.kind)}
                  <option value={k.kind}>{k.label}</option>
                {/if}
              {/each}
            </select>
            <PlanConditionField
              {scenario}
              {disabled}
              condition={branch.trigger}
              planGroupId={groupId}
              onChange={(v, stepIndex) =>
                changeTrigger(
                  bi,
                  triggerOfKind(branch.trigger.kind, scenario, v, stepIndex, groupId),
                )}
            />
          </div>
          <button
            class:recording={recording === bi}
            data-testid="plan-record-branch"
            disabled={disabled || (recording !== bi && !slotHasRoom(draft, bi, caps))}
            onclick={() => toggleRecording(bi)}
          >
            {recording === bi
              ? 'Stop recording'
              : `Record ${branch.label || 'branch'} steps (${branch.steps.length}/${BRANCH_MAX_STEPS})`}
          </button>
          <OfficerPlanSteps
            {scenario}
            {disabled}
            steps={branch.steps}
            planGroupId={groupId}
            onCompletion={(i, c) => changeCompletion(bi, i, c)}
            onRemove={(i) => onDraftChange(removeStep(draft, bi, i))}
          />
        </div>
      {/each}

      <div class="plan-row">
        <button
          data-testid="plan-add-branch"
          disabled={disabled || draft.contingencies.length >= caps.branches}
          onclick={() => onDraftChange(addBranch(draft, caps))}
        >
          + Contingency plan
        </button>
        <button
          data-testid="plan-clear"
          disabled={disabled || (draft.steps.length === 0 && draft.contingencies.length === 0)}
          onclick={() => {
            onRecordingChange(null);
            onDraftChange({ steps: [], contingencies: [] });
          }}
        >
          Clear
        </button>
      </div>
    {/if}
    {#if issues.length > 0}
      <ul
        class="plan-issues"
        class:empty-plan={draft.steps.length === 0 && !draft.contingencies.length}
        data-testid="plan-issues"
      >
        {#each issues as issue (issue)}
          <li>{issue}</li>
        {/each}
      </ul>
    {/if}
    {#if onSend}
      <button
        class="plan-send"
        data-testid="plan-send"
        disabled={disabled || checking || issues.length > 0}
        onclick={onSend}
      >
        {recipients > 1 ? `Send plan to ${recipients} squads` : 'Send plan'}
      </button>
    {/if}
  {/if}
</section>
