<script lang="ts">
  /**
   * Header row of a battle screen's map stage: the left and right dock toggles around the
   * screen's own strip controls (`children`). Presentation only; the screen owns the open state.
   */
  import type { Snippet } from 'svelte';

  interface Props {
    leftOpen: boolean;
    rightOpen: boolean;
    children?: Snippet;
  }

  let { leftOpen = $bindable(), rightOpen = $bindable(), children }: Props = $props();
</script>

<div class="stage-head">
  <button
    class="dock-toggle"
    aria-label={leftOpen ? 'Hide left panel' : 'Show left panel'}
    aria-pressed={leftOpen}
    onclick={() => (leftOpen = !leftOpen)}
  >
    &#9664;&#9654;
  </button>
  {@render children?.()}
  <button
    class="dock-toggle"
    aria-label={rightOpen ? 'Hide right panel' : 'Show right panel'}
    aria-pressed={rightOpen}
    onclick={() => (rightOpen = !rightOpen)}
  >
    &#9664;&#9654;
  </button>
</div>
