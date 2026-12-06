<script lang="ts">
  /**
   * Map Maker header bar: back to the menu, saved state, undo/redo, save, save as copy, export
   * and test battle. Presentation only; `MapMaker` decides what each action does and when it is
   * allowed (export needs a structurally valid, current analysis; test battle a startable one).
   */
  interface Props {
    dirty: boolean;
    canUndo: boolean;
    canRedo: boolean;
    canExport: boolean;
    canTest: boolean;
    onBack: () => void;
    onUndo: () => void;
    onRedo: () => void;
    onSave: (asNew: boolean) => void;
    onExport: () => void;
    onTest: () => void;
  }

  let {
    dirty,
    canUndo,
    canRedo,
    canExport,
    canTest,
    onBack,
    onUndo,
    onRedo,
    onSave,
    onExport,
    onTest,
  }: Props = $props();
</script>

<header>
  <button onclick={onBack}>Main menu</button>
  <h1>MapMaker</h1>
  <span>{dirty ? 'Unsaved changes' : 'Saved'}</span><button disabled={!canUndo} onclick={onUndo}>
    Undo
  </button><button disabled={!canRedo} onclick={onRedo}>Redo</button><button
    onclick={() => onSave(false)}
  >
    Save
  </button><button onclick={() => onSave(true)}>Save as copy</button><button
    disabled={!canExport}
    onclick={onExport}
  >
    Export
  </button><button disabled={!canTest} onclick={onTest}>Test battle</button>
</header>
