<script lang="ts">
  /**
   * Reusable doctrine editor for soldiers, groups, and factions: a preset picker with
   * a description preview at the top, then four collapsible sections (`lib/doctrine-sections.ts`)
   * that count the edited level's local overrides and can reset them all. Each field shows its
   * resolved effective value, where it comes from, and an Inherit button while overridden; the
   * section field lists live in `doctrine/`.
   */
  import { DOCTRINE_SECTIONS } from '../lib/doctrine-sections';
  import type { SquadRole } from '../lib/squads';
  import Icon from './Icon.svelte';
  import type { Catalog, Doctrine, DoctrineOverrides, DoctrineProvenance } from '../lib/types';
  import DoctrineSection from './doctrine/DoctrineSection.svelte';
  import EngagementFields from './doctrine/EngagementFields.svelte';
  import FireFields from './doctrine/FireFields.svelte';
  import FormationFields from './doctrine/FormationFields.svelte';
  import PresetPicker from './doctrine/PresetPicker.svelte';
  import SupplyDoctrineFields from './doctrine/SupplyDoctrineFields.svelte';
  import type { DoctrineFieldsCtx } from './doctrine/fields';

  interface Props {
    eyebrow?: string;
    title: string;
    subtitle?: string;
    effective: Doctrine;
    overrides: DoctrineOverrides;
    provenance?: DoctrineProvenance;
    busy: boolean;
    catalog: Catalog;
    testId?: string;
    idPrefix?: string;
    onClose?: () => void;
    onChange: (field: keyof Doctrine, value: Doctrine[keyof Doctrine]) => void;
    /** Clears these local overrides in one edit. */
    onReset?: (fields: (keyof Doctrine)[]) => void;
    /** Replaces the local overrides with these: what they are once a preset is applied. */
    onApplyPreset?: (overrides: DoctrineOverrides) => void;
    onRemove?: () => void;
    removeLabel?: string;
    /** The edited soldier's place in his squad, which decides the settings that count for him. */
    squadRole?: SquadRole;
    /** Engagement-distance slider maximum (weapon range); defaults to the doctrine rule. */
    engagementMax?: number;
  }

  let {
    eyebrow = 'INDIVIDUAL DOCTRINE',
    title,
    subtitle = '',
    effective,
    overrides,
    provenance,
    busy,
    catalog,
    testId = 'selected-unit',
    idPrefix = '',
    onClose,
    onChange,
    onReset,
    onApplyPreset,
    onRemove,
    removeLabel = 'Remove soldier',
    engagementMax,
    squadRole,
  }: Props = $props();

  const tid = (name: string) => `${idPrefix}${name}`;
  const ctx: DoctrineFieldsCtx = $derived({
    effective,
    overrides,
    provenance,
    busy,
    catalog,
    tid,
    onChange,
    onReset,
    squadRole,
  });
  const [engagement, fire, formation, supplies] = DOCTRINE_SECTIONS;
</script>

<section class="editor" data-testid={testId}>
  <div class="editor-title">
    <div>
      <p class="eyebrow">{eyebrow}</p>
      <h3>{title}</h3>
      {#if subtitle}<p class="editor-subtitle">{subtitle}</p>{/if}
    </div>
    {#if onClose}
      <button class="text-button" onclick={onClose} aria-label="Close details">
        <Icon name="close" size={14} />
      </button>
    {/if}
  </div>

  {#if onApplyPreset && catalog.doctrinePresets.length > 0}
    <PresetPicker {catalog} {overrides} {busy} {tid} onApply={onApplyPreset} />
  {/if}

  <DoctrineSection {ctx} section={engagement}>
    <EngagementFields {ctx} {engagementMax} />
  </DoctrineSection>
  <DoctrineSection {ctx} section={fire}>
    <FireFields {ctx} />
  </DoctrineSection>
  <DoctrineSection {ctx} section={formation}>
    <FormationFields {ctx} />
  </DoctrineSection>
  <DoctrineSection {ctx} section={supplies}>
    <SupplyDoctrineFields {ctx} />
  </DoctrineSection>

  {#if onRemove}
    <button class="delete" disabled={busy} onclick={onRemove}>{removeLabel}</button>
  {/if}
</section>
