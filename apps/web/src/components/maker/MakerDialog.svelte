<script lang="ts">
  /**
   * One Map Maker modal dialog: focuses the control marked `data-initial-focus`, keeps Tab inside,
   * cancels on Esc, and gives focus back to where it was when it closes. The map's shortcuts are
   * held off by `makerShortcuts` while a dialog is open.
   */
  import { onMount, type Snippet } from 'svelte';
  import { trapTab } from '../../lib/focus-trap';

  interface Props {
    label: string;
    onCancel: () => void;
    children: Snippet;
  }

  let { label, onCancel, children }: Props = $props();

  let dialog = $state<HTMLDivElement>();

  onMount(() => {
    const opener = document.activeElement;
    dialog?.querySelector<HTMLElement>('[data-initial-focus]')?.focus();
    return () => {
      if (opener instanceof HTMLElement && opener.isConnected) opener.focus();
    };
  });

  function keydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      // Once closed, the same key must not go on to clear the map's selection.
      e.stopPropagation();
      e.preventDefault();
      onCancel();
    } else if (dialog) trapTab(e, dialog);
  }
</script>

<div
  bind:this={dialog}
  class="modal"
  role="dialog"
  aria-modal="true"
  aria-label={label}
  tabindex="-1"
  onkeydown={keydown}
>
  <div>{@render children()}</div>
</div>
