<script lang="ts">
  /**
   * Supply doctrine controls (grenade and medical policies with their thresholds) for
   * DoctrineEditor. Shows effective values with per-field provenance and Inherit buttons; bounds
   * come from `catalog.doctrineRules`, and Rust validates the values.
   */
  import { formatDoctrineSource } from '../../lib/doctrine';
  import type { Catalog, Doctrine, DoctrineOverrides, DoctrineProvenance } from '../../lib/types';

  interface Props {
    effective: Doctrine;
    overrides: DoctrineOverrides;
    provenance?: DoctrineProvenance;
    busy: boolean;
    catalog: Catalog;
    tid: (name: string) => string;
    onChange: (field: keyof Doctrine, value: Doctrine[keyof Doctrine]) => void;
    onReset?: (field: keyof Doctrine) => void;
  }

  let { effective, overrides, provenance, busy, catalog, tid, onChange, onReset }: Props = $props();

  const hasOverride = (field: 'grenades' | 'medical') => overrides[field] !== undefined;
  const sourceLabel = (field: 'grenades' | 'medical') =>
    provenance ? formatDoctrineSource(provenance[field]) : '';

  /** A typed number, or `null` while the field is empty or not a number (the edit is ignored). */
  function finiteNumber(raw: string): number | null {
    if (raw.trim() === '') return null;
    const value = Number(raw);
    return Number.isFinite(value) ? value : null;
  }

  /** As `finiteNumber`, for whole counts (Rust stores them unsigned). */
  function nonNegativeInt(raw: string): number | null {
    if (raw.trim() === '') return null;
    const value = Number(raw);
    return Number.isInteger(value) && value >= 0 ? value : null;
  }
</script>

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
