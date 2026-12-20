<script lang="ts">
  /**
   * Map Maker's slim top bar, as on the battle screens: back to the menu, the screen and document
   * names, saved state, undo/redo, save, save as copy, export and test battle. Presentation only; `MapMaker` decides what each action does and when it is
   * allowed (export needs a structurally valid, current analysis; test battle a startable one).
   */
  interface Props {
    /** The open document's name. */
    name: string;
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
    name,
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

<header class="topbar maker-topbar">
  <button class="back" onclick={onBack}><span aria-hidden="true">&larr;</span> Main menu</button>
  <div class="brand">2ND HAND <span>COMBAT</span> <em>/ MAP MAKER</em></div>
  <h1 class="maker-doc-name">{name}</h1>
  <span class="maker-saved" class:dirty>{dirty ? 'Unsaved changes' : 'Saved'}</span>
  <div class="maker-actions">
    <button disabled={!canUndo} onclick={onUndo}>Undo</button><button
      disabled={!canRedo}
      onclick={onRedo}
    >
      Redo
    </button>
  </div>
  <div class="maker-actions">
    <button onclick={() => onSave(false)}>Save</button><button onclick={() => onSave(true)}>
      Save as copy
    </button><button disabled={!canExport} onclick={onExport}>Export</button>
  </div>
  <button class="maker-test" disabled={!canTest} onclick={onTest}>Test battle</button>
</header>
