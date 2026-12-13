<script lang="ts">
  /**
   * The Skirmish shortcut sheet: a modal listing the mouse and keyboard controls from
   * `shortcutSections`. Position keys (camera, digits) show the labels on the player's own
   * keyboard, US labels until the layout is read or where it cannot be. Opened with "?" or the
   * map's "?" button; closed with Esc, "?", the Close button or a click outside it.
   */
  import { onMount } from 'svelte';
  import { keyLabeller, usKeyLabel } from '../../lib/keyboard';
  import { shortcutSections } from './skirmish-shortcuts';

  interface Props {
    onClose: () => void;
  }

  let { onClose }: Props = $props();

  let sections = $state.raw(shortcutSections(usKeyLabel));
  onMount(() => {
    let live = true;
    void keyLabeller().then((label) => {
      if (live) sections = shortcutSections(label);
    });
    return () => {
      live = false;
    };
  });
</script>

<div
  class="modal-backdrop"
  role="presentation"
  onclick={(e) => {
    if (e.target === e.currentTarget) onClose();
  }}
>
  <div
    class="modal shortcut-sheet"
    role="dialog"
    aria-modal="true"
    aria-label="Shortcuts"
    data-testid="shortcut-sheet"
  >
    <p class="eyebrow">CONTROLS</p>
    <h2>Shortcuts</h2>
    {#each sections as section (section.title)}
      <h3>{section.title}</h3>
      <dl>
        {#each section.items as item (item.keys)}
          <dt><kbd>{item.keys}</kbd></dt>
          <dd>{item.action}</dd>
        {/each}
      </dl>
    {/each}
    <button onclick={onClose}>Close</button>
  </div>
</div>
