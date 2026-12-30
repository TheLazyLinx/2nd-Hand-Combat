<script lang="ts">
  /**
   * The shortcut sheet: a modal listing the mouse and keyboard controls from `sections` (the
   * Skirmish list, `shortcutSections`, unless a screen passes its own, as Officer Mode does).
   * Position keys (camera, digits) show the labels on the player's own
   * keyboard, US labels until the layout is read or where it cannot be. Opened with "?" or the
   * map's "?" button; closed with Esc, "?", the Close button or a click outside it.
   */
  import { trapTab } from '../../lib/focus-trap';
  import type { LiveBattle } from '../live-battle.svelte';
  import { onMount } from 'svelte';
  import { keyLabeller, usKeyLabel } from '../../lib/keyboard';
  import { shortcutSections, type Shortcut } from './skirmish-shortcuts';

  interface Props {
    onClose: () => void;
    battle?: LiveBattle;
    /** The sheet's sections for a key labeller. */
    sections?: (key: (code: string) => string) => { title: string; items: Shortcut[] }[];
  }

  let dialog: HTMLDialogElement;
  let { onClose, battle, sections: sectionsFor = shortcutSections }: Props = $props();

  /** Names key positions as printed on the player's keyboard, US labels until it is read. */
  let labeller = $state.raw<(code: string) => string>(usKeyLabel);
  const sections = $derived(sectionsFor(labeller));
  onMount(() => {
    const previous = document.activeElement;
    const resume = battle?.phase === 'running';
    if (resume) battle?.pause();
    const modal = dialog;
    modal.showModal();
    modal.querySelector('button')?.focus({ preventScroll: true });
    let live = true;
    void keyLabeller().then((label) => {
      if (live) labeller = label;
    });
    return () => {
      live = false;
      modal.close();
      if (resume && !document.hidden && !battle?.autoPausedReason) battle?.resume();
      if (previous instanceof HTMLElement && previous.isConnected)
        previous.focus({ preventScroll: true });
      else document.querySelector<HTMLElement>('[data-testid="open-shortcuts"]')?.focus();
    };
  });
</script>

<dialog
  bind:this={dialog}
  aria-label="Shortcuts"
  data-testid="shortcut-sheet"
  onkeydown={(event) => trapTab(event, dialog)}
  oncancel={(event) => {
    event.preventDefault();
    onClose();
  }}
  onclick={(e) => {
    if (e.target === e.currentTarget) onClose();
  }}
>
  <div class="modal shortcut-sheet">
    <header>
      <h2>Shortcuts</h2>
      <button onclick={onClose}>Close</button>
    </header>
    {#each sections as section (section.title)}
      <h3>{section.title}</h3>
      <dl>
        {#each section.items as item (item.keys)}
          <dt><kbd>{item.keys}</kbd></dt>
          <dd>{item.action}</dd>
        {/each}
      </dl>
    {/each}
  </div>
</dialog>

<style>
  dialog {
    color: inherit;
    border: 0;
    background: none;
    padding: 0;
    width: min(520px, 94vw);
    max-height: 94vh;
  }
  .modal.shortcut-sheet {
    padding-top: 0;
  }
  .shortcut-sheet header {
    position: sticky;
    top: 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 0;
    background: var(--surface-card);
    border-bottom: 1px solid var(--line);
  }
  .shortcut-sheet button {
    margin: 0;
  }
  dialog::backdrop {
    background: #202b22b8;
  }
</style>
