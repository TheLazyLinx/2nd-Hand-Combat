<script lang="ts">
  /** Confirmation and rename modal dialogs for MapMaker library and unsaved-changes guards. */
  import MakerDialog from './MakerDialog.svelte';

  interface Props {
    showRename: boolean;
    renameValue: string;
    showDelete: boolean;
    showUnsavedGuard: boolean;
    onConfirmRename: () => void;
    onConfirmDelete: () => void;
    onSaveAndContinue: () => void;
    onDiscardAndContinue: () => void;
    /** Closes whichever dialog is open. */
    onCancel: () => void;
  }

  let {
    showRename,
    renameValue = $bindable(),
    showDelete,
    showUnsavedGuard,
    onConfirmRename,
    onConfirmDelete,
    onSaveAndContinue,
    onDiscardAndContinue,
    onCancel,
  }: Props = $props();
</script>

{#if showRename}
  <MakerDialog label="Rename scenario" {onCancel}>
    <h2>Rename scenario</h2>
    <label>Name <input bind:value={renameValue} maxlength="100" data-initial-focus /></label><button
      onclick={onConfirmRename}
    >
      Rename
    </button><button onclick={onCancel}>Cancel</button>
  </MakerDialog>
{/if}
{#if showDelete}
  <MakerDialog label="Delete scenario" {onCancel}>
    <h2>Delete scenario?</h2>
    <p>This removes the saved copy from the library.</p>
    <button onclick={onConfirmDelete}>Delete</button><button onclick={onCancel} data-initial-focus>
      Cancel
    </button>
  </MakerDialog>
{/if}
{#if showUnsavedGuard}
  <MakerDialog label="Unsaved changes" {onCancel}>
    <h2>Unsaved changes</h2>
    <p>Save this scenario before leaving?</p>
    <button onclick={onSaveAndContinue} data-initial-focus>Save</button><button
      onclick={onDiscardAndContinue}
    >
      Discard
    </button><button onclick={onCancel}>Cancel</button>
  </MakerDialog>
{/if}
