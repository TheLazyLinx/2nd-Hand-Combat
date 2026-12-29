<script lang="ts">
  /**
   * Header row of a battle screen's map stage: the left and right dock toggles around the
   * screen's own strip controls (`children`). Presentation only; the screen owns the open state.
   */
  import type { Snippet } from 'svelte';
  import type { BattleEdits } from './battle-edits.svelte';
  import Icon from './Icon.svelte';

  const directions = ['undo', 'redo'] as const;

  interface Props {
    leftOpen: boolean;
    rightOpen: boolean;
    children?: Snippet;
    edits?: BattleEdits | null;
  }

  let { leftOpen = $bindable(), rightOpen = $bindable(), edits, children }: Props = $props();
</script>

<div class="stage-head">
  <button
    class="dock-toggle"
    aria-label={leftOpen ? 'Hide left panel' : 'Show left panel'}
    aria-pressed={leftOpen}
    onclick={() => (leftOpen = !leftOpen)}
  >
    <Icon name="dock-left" />
  </button>
  {@render children?.()}
  {#if edits}
    <span class="edit-buttons">
      {#each directions as action (action)}
        {@const name = action === 'undo' ? 'Undo' : 'Redo'}
        {@const label = edits.label(action)}
        <button
          class="dock-toggle"
          aria-label={name}
          title={`${name}${label ? ' ' + label : ''} (Ctrl+${action === 'undo' ? 'Z' : 'Y'})`}
          disabled={!label}
          onclick={() => edits?.travel(action)}
        >
          <Icon name={action} />
        </button>
      {/each}
    </span>
  {/if}
  <button
    class="dock-toggle"
    aria-label={rightOpen ? 'Hide right panel' : 'Show right panel'}
    aria-pressed={rightOpen}
    onclick={() => (rightOpen = !rightOpen)}
  >
    <Icon name="dock-right" />
  </button>
</div>

<style>
  .edit-buttons {
    display: flex;
    gap: 2px;
  }
</style>
