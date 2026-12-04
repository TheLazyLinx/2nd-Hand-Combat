<script lang="ts">
  /**
   * Reusable doctrine editor for soldiers, groups, and factions.
   * Displays resolved effective values alongside per-field inheritance provenance
   * and allows setting or clearing local overrides.
   */
  import { formatDoctrineSource } from '../lib/doctrine';
  import type { Catalog, Doctrine, DoctrineOverrides, DoctrineProvenance } from '../lib/types';
  import MissionDoctrineFields from './doctrine/MissionDoctrineFields.svelte';
  import SquadDoctrineFields from './doctrine/SquadDoctrineFields.svelte';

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

  function finiteNumber(raw: string): number | null {
    if (raw.trim() === '') return null;
    const value = Number(raw);
    return Number.isFinite(value) ? value : null;
  }

  function nonNegativeInt(raw: string): number | null {
    if (raw.trim() === '') return null;
    const value = Number(raw);
    return Number.isInteger(value) && value >= 0 ? value : null;
  }
</script>

<section class="editor" data-testid={testId}>
  <div class="editor-title">
    <div>
      <p class="eyebrow">{eyebrow}</p>
      <h3>{title}</h3>
      {#if subtitle}<p class="editor-subtitle">{subtitle}</p>{/if}
    </div>
    {#if onClose}
      <button class="text-button" onclick={onClose} aria-label="Close details"> &times; </button>
    {/if}
  </div>

  <div class="doctrine-field-head">
    <label for={tid('distance')}>
      Engagement distance <strong>{effective.engagementDistance}</strong>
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
      Fall back at or below HP <strong>{effective.fallbackHp}%</strong>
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

  <details>
    <summary>
      <span>Grenades</span>
      {#if provenance}
        <span class="source-tag" data-testid={tid('source-grenades')}>
          {sourceLabel('grenades')}
        </span>
      {/if}
    </summary>
    {#if onReset && hasOverride('grenades')}
      <button
        type="button"
        class="inherit-btn"
        data-testid={tid('reset-grenades')}
        disabled={busy}
        onclick={() => onReset('grenades')}
      >
        Inherit grenades
      </button>
    {/if}
    <label for={tid('grenade-policy')}>Grenade policy</label>
    <select
      id={tid('grenade-policy')}
      data-testid={tid('grenade-policy')}
      disabled={busy}
      value={effective.grenades.policy}
      onchange={(e) =>
        onChange('grenades', {
          ...effective.grenades,
          policy: e.currentTarget.value as Doctrine['grenades']['policy'],
        })}
    >
      <option value="never">Never</option><option value="clusters">Enemy clusters</option><option
        value="anySafeTarget"
      >
        Any safe target
      </option><option value="emptyRifleOnly">Only when rifle is empty</option>
    </select>
    {#if effective.grenades.policy !== 'never'}
      <label for={tid('grenade-distance')}>Maximum throw distance (m)</label><input
        id={tid('grenade-distance')}
        data-testid={tid('grenade-distance')}
        type="number"
        {...catalog.doctrineRules.grenadeMaxDistance}
        disabled={busy}
        value={effective.grenades.maxDistance}
        oninput={(e) => {
          const maxDistance = finiteNumber(e.currentTarget.value);
          if (maxDistance !== null) onChange('grenades', { ...effective.grenades, maxDistance });
        }}
      />
      {#if effective.grenades.policy === 'clusters'}<label for={tid('grenade-enemies')}>
          Minimum enemies in blast
        </label><input
          id={tid('grenade-enemies')}
          data-testid={tid('grenade-enemies')}
          type="number"
          {...catalog.doctrineRules.grenadeMinEnemies}
          disabled={busy}
          value={effective.grenades.minEnemies}
          oninput={(e) => {
            const minEnemies = nonNegativeInt(e.currentTarget.value);
            if (minEnemies !== null) onChange('grenades', { ...effective.grenades, minEnemies });
          }}
        />{/if}
      <label for={tid('grenade-safety')}>Friendly safety margin (m)</label><input
        id={tid('grenade-safety')}
        data-testid={tid('grenade-safety')}
        type="number"
        {...catalog.doctrineRules.grenadeSafetyMargin}
        disabled={busy}
        value={effective.grenades.safetyMargin}
        oninput={(e) => {
          const safetyMargin = finiteNumber(e.currentTarget.value);
          if (safetyMargin !== null) onChange('grenades', { ...effective.grenades, safetyMargin });
        }}
      />
    {/if}
  </details>

  <details>
    <summary>
      <span>Medical supplies</span>
      {#if provenance}
        <span class="source-tag" data-testid={tid('source-medical')}>
          {sourceLabel('medical')}
        </span>
      {/if}
    </summary>
    {#if onReset && hasOverride('medical')}
      <button
        type="button"
        class="inherit-btn"
        data-testid={tid('reset-medical')}
        disabled={busy}
        onclick={() => onReset('medical')}
      >
        Inherit medical
      </button>
    {/if}
    <label for={tid('medical-policy')}>Medical policy</label>
    <select
      id={tid('medical-policy')}
      data-testid={tid('medical-policy')}
      disabled={busy}
      value={effective.medical.policy}
      onchange={(e) =>
        onChange('medical', {
          ...effective.medical,
          policy: e.currentTarget.value as Doctrine['medical']['policy'],
        })}
    >
      <option value="never">Never</option><option value="outOfContact">
        When out of contact
      </option><option value="lowHealth">At low health</option>
    </select>
    {#if effective.medical.policy !== 'never'}
      <label for={tid('medical-hp')}>Use at or below HP (%)</label><input
        id={tid('medical-hp')}
        data-testid={tid('medical-hp')}
        type="number"
        {...catalog.doctrineRules.medicalHpThreshold}
        disabled={busy}
        value={effective.medical.hpThreshold}
        oninput={(e) => {
          const hpThreshold = finiteNumber(e.currentTarget.value);
          if (hpThreshold !== null) onChange('medical', { ...effective.medical, hpThreshold });
        }}
      />
      {#if effective.medical.policy === 'outOfContact'}<label for={tid('medical-safe')}>
          Time out of contact (seconds)
        </label><input
          id={tid('medical-safe')}
          data-testid={tid('medical-safe')}
          type="number"
          {...catalog.doctrineRules.medicalSafeSeconds}
          disabled={busy}
          value={effective.medical.safeSeconds}
          oninput={(e) => {
            const safeSeconds = finiteNumber(e.currentTarget.value);
            if (safeSeconds !== null) onChange('medical', { ...effective.medical, safeSeconds });
          }}
        />{/if}
      <label for={tid('medical-cooldown')}>Time between uses (seconds)</label><input
        id={tid('medical-cooldown')}
        data-testid={tid('medical-cooldown')}
        type="number"
        {...catalog.doctrineRules.medicalCooldownSeconds}
        disabled={busy}
        value={effective.medical.cooldownSeconds}
        oninput={(e) => {
          const cooldownSeconds = finiteNumber(e.currentTarget.value);
          if (cooldownSeconds !== null)
            onChange('medical', { ...effective.medical, cooldownSeconds });
        }}
      />
    {/if}
  </details>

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
