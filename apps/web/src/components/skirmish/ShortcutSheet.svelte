<script lang="ts">
  /**
   * The shortcut sheet: a modal listing the mouse and keyboard controls from `sections` (the
   * Skirmish list, `shortcutSections`, unless a screen passes its own, as Officer Mode does).
   * Position keys (camera, digits) show the labels on the player's own
   * keyboard, US labels until the layout is read or where it cannot be. Opened with "?" or the
   * map's "?" button; closed with Esc, "?", the Close button or a click outside it.
   */
  import { onMount } from 'svelte';
  import { keyLabeller, usKeyLabel } from '../../lib/keyboard';
  import { shortcutSections, type Shortcut } from './skirmish-shortcuts';

  interface Props {
    onClose: () => void;
    /** The sheet's sections for a key labeller. */
    sections?: (key: (code: string) => string) => { title: string; items: Shortcut[] }[];
  }

  let { onClose, sections: sectionsFor = shortcutSections }: Props = $props();

  /** Names key positions as printed on the player's keyboard, US labels until it is read. */
  let labeller = $state.raw<(code: string) => string>(usKeyLabel);
  const sections = $derived(sectionsFor(labeller));
  onMount(() => {
    let live = true;
    void keyLabeller().then((label) => {
      if (live) labeller = label;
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
