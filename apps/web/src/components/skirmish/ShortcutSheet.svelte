<script lang="ts">
  /**
   * The Skirmish shortcut sheet: a modal listing the mouse and keyboard controls from
   * `SHORTCUTS`. Opened with "?" or the map's "?" button; closed with Esc, "?", the Close button
   * or a click outside it.
   */
  import { SHORTCUTS } from './skirmish-shortcuts';

  interface Props {
    onClose: () => void;
  }

  let { onClose }: Props = $props();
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
    {#each SHORTCUTS as section (section.title)}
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
