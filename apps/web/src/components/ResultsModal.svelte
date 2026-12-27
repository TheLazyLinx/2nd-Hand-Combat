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
  import { onMount, type Snippet } from 'svelte';
  import { trapTab } from '../lib/focus-trap';
  import type {
    BattleResult,
    FactionDefinition,
    ObjectiveZoneDefinition,
    ObjectiveZoneSnapshot,
  } from '../lib/types';
  import Results from './Results.svelte';

  interface Props {
    result: BattleResult;
    /** The seed the battle ran on. */
    seed?: number;
    factions: FactionDefinition[];
    zones?: readonly ObjectiveZoneDefinition[];
    lastKnown: boolean;
    zoneState?: readonly ObjectiveZoneSnapshot[];
    onClose: () => void;
    onReset: () => void;
    /** More to say under the report, such as on the first of two linked battles. */
    children?: Snippet;
    resetLabel?: string;
  }

  let {
    result,
    seed,
    factions,
    lastKnown,
    zones,
    zoneState,
    onClose,
    onReset,
    children,
    resetLabel = 'Reset battle',
  }: Props = $props();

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
    if (dialog) trapTab(e, dialog);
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
    <Results {lastKnown} {result} {seed} {factions} {zones} {zoneState} headingId="aar-heading" />
    {@render children?.()}
    <div class="aar-actions">
      <button bind:this={inspect} data-testid="aar-inspect" onclick={close}>
        Inspect battlefield
      </button>
      <button class="primary" data-testid="reset-battle" onclick={onReset}>{resetLabel}</button>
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
