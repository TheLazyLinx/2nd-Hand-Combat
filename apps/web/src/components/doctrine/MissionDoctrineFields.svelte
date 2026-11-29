<script lang="ts">
  /**
   * Schema v5 doctrine controls (mission, charge distance, bayonet policy, shooters per target)
   * for DoctrineEditor.
   * Shows effective values with per-field provenance and Inherit buttons; bounds come from
   * `catalog.doctrineRules` (Rust owns validation).
   */
  import { formatDoctrineSource } from '../../lib/doctrine';
  import type { Catalog, Doctrine, DoctrineOverrides, DoctrineProvenance } from '../../lib/types';

  type Field = 'mission' | 'chargeDistance' | 'bayonet' | 'maxShootersPerTarget';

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

  const hasOverride = (field: Field) => overrides[field] !== undefined;
  const sourceLabel = (field: Field) => (provenance ? formatDoctrineSource(provenance[field]) : '');
</script>

{#snippet head(field: Field, inputId: string, label: string)}
  <div class="doctrine-field-head">
    <label for={tid(inputId)}>{label}</label>
    {#if provenance}
      <span class="source-tag" data-testid={tid(`source-${field}`)}>{sourceLabel(field)}</span>
    {/if}
    {#if onReset && hasOverride(field)}
      <button
        type="button"
        class="inherit-btn"
        data-testid={tid(`reset-${field}`)}
        disabled={busy}
        onclick={() => onReset(field)}
      >
        Inherit
      </button>
    {/if}
  </div>
{/snippet}

{@render head('mission', 'mission', 'Mission')}
<select
  id={tid('mission')}
  data-testid={tid('mission')}
  disabled={busy}
  value={effective.mission}
  onchange={(e) => onChange('mission', e.currentTarget.value as Doctrine['mission'])}
>
  <option value="patrol">Patrol</option><option value="hold">Hold position</option>
</select>

{@render head(
  'chargeDistance',
  'charge-distance',
  effective.chargeDistance > 0 ? `Charge within ${effective.chargeDistance} m` : 'Never charge',
)}
<input
  id={tid('charge-distance')}
  data-testid={tid('charge-distance')}
  type="number"
  {...catalog.doctrineRules.chargeDistance}
  disabled={busy}
  value={effective.chargeDistance}
  oninput={(e) => onChange('chargeDistance', Number(e.currentTarget.value))}
/>

{@render head('bayonet', 'bayonet', 'Bayonet / sabre')}
<select
  id={tid('bayonet')}
  data-testid={tid('bayonet')}
  disabled={busy}
  value={effective.bayonet}
  onchange={(e) => onChange('bayonet', e.currentTarget.value as Doctrine['bayonet'])}
>
  <option value="never">Never</option><option value="onCharge">
    Fix / draw when charging
  </option><option value="fixed"> Fixed from the start </option>
</select>

{@render head(
  'maxShootersPerTarget',
  'max-shooters',
  effective.maxShootersPerTarget > 0
    ? `Spread fire after ${effective.maxShootersPerTarget} on a target`
    : 'No fire spreading',
)}
<input
  id={tid('max-shooters')}
  data-testid={tid('max-shooters')}
  type="number"
  {...catalog.doctrineRules.maxShootersPerTarget}
  disabled={busy}
  value={effective.maxShootersPerTarget}
  oninput={(e) => onChange('maxShootersPerTarget', Number(e.currentTarget.value))}
/>
