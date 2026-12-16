<script lang="ts">
  /**
   * One doctrine field: its label, where its value comes from, an Inherit button while the edited
   * level overrides it, and a left accent bar marking that override. A `toggle` field puts its
   * checkbox in the label; any other field renders its control as `children` below the head.
   */
  import type { Snippet } from 'svelte';
  import type { Doctrine } from '../../lib/types';
  import { isOverridden, sourceLabel, type DoctrineFieldsCtx } from './fields';

  interface Props {
    ctx: DoctrineFieldsCtx;
    field: keyof Doctrine;
    label: string;
    /** Current value shown in bold after the label (sliders). */
    value?: string;
    /** Control id (without the editor prefix); also its test id unless `testId` is given. */
    inputId: string;
    testId?: string;
    /** A checkbox bound to this boolean field. */
    toggle?: boolean;
    children?: Snippet;
  }

  let {
    ctx,
    field,
    label,
    value,
    inputId,
    testId = inputId,
    toggle = false,
    children,
  }: Props = $props();

  const overridden = $derived(isOverridden(ctx, field));
</script>

<div
  class="doctrine-field"
  class:overridden
  data-testid={ctx.tid(`field-${field}`)}
  data-overridden={overridden}
>
  <div class="doctrine-field-head">
    {#if toggle}
      <label class="toggle" for={ctx.tid(inputId)}>
        <span>{label}</span>
        <input
          id={ctx.tid(inputId)}
          data-testid={ctx.tid(testId)}
          type="checkbox"
          disabled={ctx.busy}
          checked={ctx.effective[field] as boolean}
          onchange={(e) => ctx.onChange(field, e.currentTarget.checked)}
        />
      </label>
    {:else}
      <label for={ctx.tid(inputId)}>
        {label}
        {#if value !== undefined}<strong>{value}</strong>{/if}
      </label>
    {/if}
    {#if ctx.provenance}
      <span class="source-tag" data-testid={ctx.tid(`source-${field}`)}>
        {sourceLabel(ctx, field)}
      </span>
    {/if}
    {#if ctx.onReset && overridden}
      <button
        type="button"
        class="inherit-btn"
        data-testid={ctx.tid(`reset-${field}`)}
        disabled={ctx.busy}
        onclick={() => ctx.onReset?.([field])}
      >
        Inherit
      </button>
    {/if}
  </div>
  {@render children?.()}
</div>
