<script module lang="ts">
  /** Id of the button that shows the last battle's field, which gets focus back on return. */
  export const INSPECT_BUTTON_ID = 'inspect-last-battle';
</script>

<script lang="ts">
  /**
   * Bottom bar of two linked battles while nobody fights: starts the first battle from the briefing;
   * in the break shows the last battle's field, starts the operation again, or confirms the squads'
   * posts and starts the second battle. Presentation only.
   */
  import type { OperationStage } from './operation-battle.svelte';

  interface Props {
    stage: OperationStage;
    busy: boolean;
    /** There is a second battle to fight. */
    canGoOn: boolean;
    inspecting: boolean;
    onBegin: () => void;
    onInspect: (inspecting: boolean) => void;
    onRestart: () => void;
    onGoOn: () => void;
  }

  let { stage, busy, canGoOn, inspecting, onBegin, onInspect, onRestart, onGoOn }: Props = $props();

  const words = $derived(
    stage === 'briefing'
      ? ['Two battles, one force', 'The men who come through the first fight the second.']
      : inspecting
        ? ['The first battle as it ended', 'Click a soldier to look at him.']
        : canGoOn
          ? ['Post your squads', 'Leaving now loses this attempt: it is not saved.']
          : ['The operation is over', 'You can look at the field or start again.'],
  );
</script>

<div class="action-bar">
  <div><strong>{words[0]}</strong><small>{words[1]}</small></div>
  <div class="actions">
    {#if stage === 'briefing'}
      <button class="primary" data-testid="begin-operation" disabled={busy} onclick={onBegin}>
        Start the first battle <span>&rarr;</span>
      </button>
    {:else}
      <button
        id={INSPECT_BUTTON_ID}
        data-testid="inspect-first"
        disabled={busy}
        onclick={() => onInspect(!inspecting)}
      >
        {inspecting ? 'Back to the regroup' : 'Look at the last battle'}
      </button>
      <button data-testid="restart-operation" disabled={busy} onclick={onRestart}>
        Restart from the briefing
      </button>
      {#if canGoOn}<button
          class="primary"
          data-testid="start-second"
          disabled={busy || inspecting}
          onclick={onGoOn}
        >
          Start the second battle <span>&rarr;</span>
        </button>{/if}
    {/if}
  </div>
</div>
