<script module lang="ts">
  /** Id of the action bar's "After-action report" pill, which gets focus back on close. */
  export const AAR_TRIGGER_ID = 'aar-reopen';
</script>

<script lang="ts">
  /**
   * After-action report modal, opened when a battle finishes, in Skirmish and
   * Officer Mode. A dialog (`aria-modal`, labelled by its headline) that keeps Tab and Shift+Tab
   * inside it, closes on Esc, "Inspect battlefield" or a click outside, and then returns focus to
   * the action bar's "After-action report" pill (`AAR_TRIGGER_ID`), which reopens it.
   * "Reset battle" resets as the action bar's Reset does. Presentation only.
   */
  import { onMount } from 'svelte';
  import type {
    BattleResult,
    FactionDefinition,
    ObjectiveZoneDefinition,
    ObjectiveZoneSnapshot,
  } from '../lib/types';
  import Results from './Results.svelte';

  interface Props {
    result: BattleResult;
    factions: FactionDefinition[];
    zones?: readonly ObjectiveZoneDefinition[];
    lastKnown: boolean;
    zoneState?: readonly ObjectiveZoneSnapshot[];
    onClose: () => void;
    onReset: () => void;
  }

  let { result, factions, lastKnown, zones, zoneState, onClose, onReset }: Props = $props();

  let dialog = $state<HTMLDivElement>();
  let inspect = $state<HTMLButtonElement>();

  onMount(() => inspect?.focus());

  function close() {
    onClose();
    // The pill renders in the same flush; focus it once it is there.
    queueMicrotask(() => document.getElementById(AAR_TRIGGER_ID)?.focus());
  }

  function keydown(e: KeyboardEvent) {
    // Keep the screen's own shortcuts out while the report is open.
    e.stopPropagation();
    if (e.key === 'Escape') {
      e.preventDefault();
      close();
      return;
    }
    if (e.key !== 'Tab' || !dialog) return;
    const focusable = [...dialog.querySelectorAll<HTMLElement>('button:not([disabled])')];
    const first = focusable[0];
    const last = focusable[focusable.length - 1];
    if (!first || !last) return;
    if (e.shiftKey && document.activeElement === first) {
      e.preventDefault();
      last.focus();
    } else if (!e.shiftKey && document.activeElement === last) {
      e.preventDefault();
      first.focus();
    }
  }
</script>

<div
  class="modal-backdrop"
  role="presentation"
  onclick={(e) => {
    if (e.target === e.currentTarget) close();
  }}
>
  <div
    bind:this={dialog}
    class="modal aar-modal"
    role="dialog"
    aria-modal="true"
    aria-labelledby="aar-heading"
    data-testid="aar-modal"
    tabindex="-1"
    onkeydown={keydown}
  >
    <Results {lastKnown} {result} {factions} {zones} {zoneState} headingId="aar-heading" />
    <div class="aar-actions">
      <button bind:this={inspect} data-testid="aar-inspect" onclick={close}>
        Inspect battlefield
      </button>
      <button class="primary" data-testid="reset-battle" onclick={onReset}>Reset battle</button>
    </div>
  </div>
</div>

<style>
  .aar-modal {
    width: min(100%, 680px);
    max-height: calc(100vh - 40px);
    overflow: auto;
  }
  .aar-modal :global(.result) {
    padding: 0 0 8px;
  }
  .aar-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 16px;
  }
</style>
