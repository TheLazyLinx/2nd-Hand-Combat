<script lang="ts">
  /**
   * A collapsible Doctrine Editor section (UI plan U6). Its header counts the fields the edited
   * level overrides, so they stand out while it is closed, and offers `Reset all` to clear them in
   * one edit. Only its initial open state comes from the section definition; the player's own
   * opening and closing is kept while the editor stays mounted.
   */
  import type { Snippet } from 'svelte';
  import {
    overrideCountLabel,
    overriddenFields,
    type DoctrineSectionDef,
  } from '../../lib/doctrine-sections';
  import type { DoctrineFieldsCtx } from './fields';

  interface Props {
    ctx: DoctrineFieldsCtx;
    section: DoctrineSectionDef;
    children: Snippet;
  }

  let { ctx, section, children }: Props = $props();

  const overridden = $derived(overriddenFields(section, ctx.overrides));

  function resetAll(event: MouseEvent) {
    // The button sits in the summary: do not toggle the section as well.
    event.preventDefault();
    ctx.onReset?.(overridden);
  }
</script>

<details
  class="doctrine-section"
  open={section.open}
  data-testid={ctx.tid(`${section.id}-section`)}
>
  <summary>
    <span class="section-title">{section.title}</span>
    {#if overridden.length > 0}
      <span class="override-badge" data-testid={ctx.tid(`${section.id}-overrides`)}>
        {overrideCountLabel(overridden.length)}
      </span>
      {#if ctx.onReset}
        <button
          type="button"
          class="inherit-btn section-reset"
          data-testid={ctx.tid(`${section.id}-reset-all`)}
          disabled={ctx.busy}
          onclick={resetAll}
        >
          Reset all
        </button>
      {/if}
    {/if}
  </summary>
  <div class="section-body">
    {@render children()}
  </div>
</details>
