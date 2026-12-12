<script lang="ts">
  /**
   * Reusable doctrine editor for soldiers, groups, and factions.
   * Displays resolved effective values alongside per-field inheritance provenance
   * and allows setting or clearing local overrides. Field groups live in `doctrine/`
   * (supplies, mission, squad); this file keeps the core movement and fire fields.
   */
  import { formatDoctrineSource } from '../lib/doctrine';
  import { formatDecimal } from '../lib/format';
  import Icon from './Icon.svelte';
  import type { Catalog, Doctrine, DoctrineOverrides, DoctrineProvenance } from '../lib/types';
  import MissionDoctrineFields from './doctrine/MissionDoctrineFields.svelte';
  import SquadDoctrineFields from './doctrine/SquadDoctrineFields.svelte';
  import SupplyDoctrineFields from './doctrine/SupplyDoctrineFields.svelte';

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
    onReset?: (field: keyof Doctrine) => void;
    onApplyPreset?: (presetOverrides: DoctrineOverrides) => void;
    onRemove?: () => void;
    removeLabel?: string;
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
  }: Props = $props();
  const engagementRule = $derived(catalog.doctrineRules.engagementDistance);

  const tid = (name: string) => `${idPrefix}${name}`;
  const hasOverride = (field: keyof Doctrine) => overrides[field] !== undefined;
  const sourceLabel = (field: keyof Doctrine) =>
    provenance ? formatDoctrineSource(provenance[field]) : '';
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

  <div class="doctrine-field-head">
    <label for={tid('distance')}>
      Engagement distance <strong>{formatDecimal(effective.engagementDistance, 1)}</strong>
    </label>
    {#if provenance}
      <span class="source-tag" data-testid={tid('source-engagementDistance')}>
        {sourceLabel('engagementDistance')}
      </span>
    {/if}
    {#if onReset && hasOverride('engagementDistance')}
      <button
        type="button"
        class="inherit-btn"
        data-testid={tid('reset-engagementDistance')}
        disabled={busy}
        onclick={() => onReset('engagementDistance')}
      >
        Inherit
      </button>
    {/if}
  </div>
  <input
    id={tid('distance')}
    data-testid={tid('engagement-distance')}
    type="range"
    min={engagementRule.min}
    max={engagementMax ?? engagementRule.max}
    step={engagementRule.step}
    disabled={busy}
    value={effective.engagementDistance}
    oninput={(e) => onChange('engagementDistance', Number(e.currentTarget.value))}
  />
  <div class="range-labels"><span>CLOSE</span><span>FAR</span></div>

  <div class="doctrine-field-head">
    <label for={tid('fallback')}>
      Fall back at or below HP <strong>{formatDecimal(effective.fallbackHp, 1)}%</strong>
    </label>
    {#if provenance}
      <span class="source-tag" data-testid={tid('source-fallbackHp')}>
        {sourceLabel('fallbackHp')}
      </span>
    {/if}
    {#if onReset && hasOverride('fallbackHp')}
      <button
        type="button"
        class="inherit-btn"
        data-testid={tid('reset-fallbackHp')}
        disabled={busy}
        onclick={() => onReset('fallbackHp')}
      >
        Inherit
      </button>
    {/if}
  </div>
  <input
    id={tid('fallback')}
    data-testid={tid('fallback-hp')}
    type="range"
    min="0"
    max="100"
    step="1"
    disabled={busy}
    value={effective.fallbackHp}
    oninput={(e) => onChange('fallbackHp', Number(e.currentTarget.value))}
  />
  <div class="range-labels"><span>NEVER</span><span>EARLY</span></div>

  <div class="doctrine-field-head">
    <label for={tid('position-preference')}>Position preference</label>
    {#if provenance}
      <span class="source-tag" data-testid={tid('source-positionPreference')}>
        {sourceLabel('positionPreference')}
      </span>
    {/if}
    {#if onReset && hasOverride('positionPreference')}
      <button
        type="button"
        class="inherit-btn"
        data-testid={tid('reset-positionPreference')}
        disabled={busy}
        onclick={() => onReset('positionPreference')}
      >
        Inherit
      </button>
    {/if}
  </div>
  <select
    id={tid('position-preference')}
    data-testid={tid('position-preference')}
    disabled={busy}
    value={effective.positionPreference}
    onchange={(e) =>
      onChange('positionPreference', e.currentTarget.value as Doctrine['positionPreference'])}
  >
    <option value="balanced">Balanced</option><option value="cover">Cover</option><option
      value="concealment"
    >
      Concealment
    </option>
  </select>

  <div class="doctrine-field-head">
    <label for={tid('route-preference')}>Route preference</label>
    {#if provenance}
      <span class="source-tag" data-testid={tid('source-routePreference')}>
        {sourceLabel('routePreference')}
      </span>
    {/if}
    {#if onReset && hasOverride('routePreference')}
      <button
        type="button"
        class="inherit-btn"
        data-testid={tid('reset-routePreference')}
        disabled={busy}
        onclick={() => onReset('routePreference')}
      >
        Inherit
      </button>
    {/if}
  </div>
  <select
    id={tid('route-preference')}
    data-testid={tid('route-preference')}
    disabled={busy}
    value={effective.routePreference}
    onchange={(e) =>
      onChange('routePreference', e.currentTarget.value as Doctrine['routePreference'])}
  >
    <option value="fastest">Fastest</option><option value="protected">Protected</option>
  </select>

  <div class="doctrine-field-head">
    <label class="toggle" for={tid('fire-while-moving')}>
      <span>Fire while moving</span>
      <input
        id={tid('fire-while-moving')}
        data-testid={tid('fire-while-moving')}
        type="checkbox"
        disabled={busy}
        checked={effective.fireWhileMoving}
        onchange={(e) => onChange('fireWhileMoving', e.currentTarget.checked)}
      />
    </label>
    {#if provenance}
      <span class="source-tag" data-testid={tid('source-fireWhileMoving')}>
        {sourceLabel('fireWhileMoving')}
      </span>
    {/if}
    {#if onReset && hasOverride('fireWhileMoving')}
      <button
        type="button"
        class="inherit-btn"
        data-testid={tid('reset-fireWhileMoving')}
        disabled={busy}
        onclick={() => onReset('fireWhileMoving')}
      >
        Inherit
      </button>
    {/if}
  </div>

  <SupplyDoctrineFields
    {effective}
    {overrides}
    {provenance}
    {busy}
    {catalog}
    {tid}
    {onChange}
    {onReset}
  />

  <MissionDoctrineFields
    {effective}
    {overrides}
    {provenance}
    {busy}
    {catalog}
    {tid}
    {onChange}
    {onReset}
  />

  <SquadDoctrineFields
    {effective}
    {overrides}
    {provenance}
    {busy}
    {catalog}
    {tid}
    {onChange}
    {onReset}
    {onApplyPreset}
  />

  <div class="doctrine-field-head">
    <label for={tid('ammo-behavior')}>When rifle ammunition runs out</label>
    {#if provenance}
      <span class="source-tag" data-testid={tid('source-outOfAmmoBehavior')}>
        {sourceLabel('outOfAmmoBehavior')}
      </span>
    {/if}
    {#if onReset && hasOverride('outOfAmmoBehavior')}
      <button
        type="button"
        class="inherit-btn"
        data-testid={tid('reset-outOfAmmoBehavior')}
        disabled={busy}
        onclick={() => onReset('outOfAmmoBehavior')}
      >
        Inherit
      </button>
    {/if}
  </div>
  <select
    id={tid('ammo-behavior')}
    data-testid={tid('ammo-behavior')}
    disabled={busy}
    value={effective.outOfAmmoBehavior}
    onchange={(e) =>
      onChange('outOfAmmoBehavior', e.currentTarget.value as Doctrine['outOfAmmoBehavior'])}
  >
    <option value="withdraw">Withdraw</option><option value="continueDoctrine">
      Continue doctrine
    </option>
  </select>

  {#if onRemove}
    <button class="delete" disabled={busy} onclick={onRemove}>{removeLabel}</button>
  {/if}
</section>
