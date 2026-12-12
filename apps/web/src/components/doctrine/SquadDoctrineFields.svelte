<script lang="ts">
  /**
   * Squad formation, volley fire, fire posture and fire between rushes (ADR 0025), fire tempo and
   * tempo latitude (ADR 0026 §3), initiative,
   * deployment inertia, suspected-contact fire, and the catalog doctrine preset selector
   * (ADR 0018, ADR 0019) for DoctrineEditor.
   * Applying a preset writes its `DoctrineOverrides` into the target so scenarios stay portable.
   */
  import { formatDoctrineSource } from '../../lib/doctrine';
  import { formatDecimal } from '../../lib/format';
  import type { Catalog, Doctrine, DoctrineOverrides, DoctrineProvenance } from '../../lib/types';

  type Field =
    | 'formation'
    | 'formationSpacing'
    | 'formationOverCover'
    | 'fireDiscipline'
    | 'firePosture'
    | 'fireTempo'
    | 'tempoLatitude'
    | 'fireWhileRushing'
    | 'initiative'
    | 'deploymentInertia'
    | 'fireAtSuspected';

  interface Props {
    effective: Doctrine;
    overrides: DoctrineOverrides;
    provenance?: DoctrineProvenance;
    busy: boolean;
    catalog: Catalog;
    tid: (name: string) => string;
    onChange: (field: keyof Doctrine, value: Doctrine[keyof Doctrine]) => void;
    onReset?: (field: keyof Doctrine) => void;
    onApplyPreset?: (presetOverrides: DoctrineOverrides) => void;
  }

  let {
    effective,
    overrides,
    provenance,
    busy,
    catalog,
    tid,
    onChange,
    onReset,
    onApplyPreset,
  }: Props = $props();

  let selectedPresetId = $state('');

  const hasOverride = (field: Field) => overrides[field] !== undefined;
  const sourceLabel = (field: Field) => (provenance ? formatDoctrineSource(provenance[field]) : '');

  function handleFiniteInput(field: 'formationSpacing' | 'deploymentInertia', raw: string) {
    if (raw.trim() === '') return;
    const value = Number(raw);
    if (Number.isFinite(value)) onChange(field, value);
  }

  function applySelectedPreset() {
    if (!onApplyPreset || !selectedPresetId) return;
    const preset = catalog.doctrinePresets.find((p) => p.id === selectedPresetId);
    if (preset) onApplyPreset(structuredClone(preset.doctrine));
  }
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

{#if onApplyPreset && catalog.doctrinePresets.length > 0}
  <div class="doctrine-field-head">
    <label for={tid('doctrine-preset')}>Doctrine preset</label>
  </div>
  <div class="preset-row">
    <select
      id={tid('doctrine-preset')}
      data-testid={tid('doctrine-preset')}
      disabled={busy}
      bind:value={selectedPresetId}
    >
      <option value="">Choose a preset…</option>
      {#each catalog.doctrinePresets as preset (preset.id)}
        <option value={preset.id}>{preset.name}</option>
      {/each}
    </select>
    <button
      type="button"
      class="inherit-btn"
      data-testid={tid('apply-doctrine-preset')}
      disabled={busy || !selectedPresetId}
      onclick={applySelectedPreset}
    >
      Apply
    </button>
  </div>
{/if}

<details data-testid={tid('squad-doctrine-section')}>
  <summary>
    <span>Squad &amp; 1914 doctrine</span>
  </summary>

  {@render head('formation', 'formation', 'Formation')}
  <select
    id={tid('formation')}
    data-testid={tid('formation')}
    disabled={busy}
    value={effective.formation}
    onchange={(e) => onChange('formation', e.currentTarget.value as Doctrine['formation'])}
  >
    <option value="loose">Loose (individual)</option>
    <option value="line">Line</option>
    <option value="skirmishLine">Skirmish line</option>
    <option value="column">Column</option>
  </select>

  {#if effective.formation !== 'loose'}
    {@render head(
      'formationSpacing',
      'formation-spacing',
      effective.formationSpacing > 0
        ? `Formation spacing (${formatDecimal(effective.formationSpacing, 2)} m)`
        : 'Formation spacing (default)',
    )}
    <input
      id={tid('formation-spacing')}
      data-testid={tid('formation-spacing')}
      type="number"
      {...catalog.doctrineRules.formationSpacing}
      disabled={busy}
      value={effective.formationSpacing}
      oninput={(e) => handleFiniteInput('formationSpacing', e.currentTarget.value)}
    />

    <div class="doctrine-field-head">
      <label class="toggle" for={tid('formation-over-cover')}>
        <span>Hold formation over cover</span>
        <input
          id={tid('formation-over-cover')}
          data-testid={tid('formation-over-cover')}
          type="checkbox"
          disabled={busy}
          checked={effective.formationOverCover}
          onchange={(e) => onChange('formationOverCover', e.currentTarget.checked)}
        />
      </label>
      {#if provenance}
        <span class="source-tag" data-testid={tid('source-formationOverCover')}>
          {sourceLabel('formationOverCover')}
        </span>
      {/if}
      {#if onReset && hasOverride('formationOverCover')}
        <button
          type="button"
          class="inherit-btn"
          data-testid={tid('reset-formationOverCover')}
          disabled={busy}
          onclick={() => onReset('formationOverCover')}
        >
          Inherit
        </button>
      {/if}
    </div>
  {/if}

  {@render head('fireDiscipline', 'fire-discipline', 'Fire discipline')}
  <select
    id={tid('fire-discipline')}
    data-testid={tid('fire-discipline')}
    disabled={busy}
    value={effective.fireDiscipline}
    onchange={(e) =>
      onChange('fireDiscipline', e.currentTarget.value as Doctrine['fireDiscipline'])}
  >
    <option value="atWill">At will</option>
    <option value="volley">Volley fire</option>
    <option value="holdFire">Hold fire</option>
  </select>

  {@render head('firePosture', 'fire-posture', 'Fire posture')}
  <select
    id={tid('fire-posture')}
    data-testid={tid('fire-posture')}
    disabled={busy}
    value={effective.firePosture}
    onchange={(e) => onChange('firePosture', e.currentTarget.value as Doctrine['firePosture'])}
  >
    <option value="auto">Auto (lowest that still sees)</option>
    <option value="standing">Standing</option>
    <option value="kneeling">Kneeling</option>
    <option value="prone">Prone</option>
  </select>

  {@render head('fireTempo', 'fire-tempo', 'Fire tempo')}
  <select
    id={tid('fire-tempo')}
    data-testid={tid('fire-tempo')}
    disabled={busy}
    value={effective.fireTempo}
    onchange={(e) => onChange('fireTempo', e.currentTarget.value as Doctrine['fireTempo'])}
  >
    <option value="rapid">Rapid (snap shots)</option>
    <option value="aimed">Aimed (until on the target)</option>
    <option value="deliberate">Deliberate (slow, careful)</option>
  </select>

  {@render head('tempoLatitude', 'tempo-latitude', 'Tempo latitude')}
  <select
    id={tid('tempo-latitude')}
    data-testid={tid('tempo-latitude')}
    disabled={busy}
    value={effective.tempoLatitude}
    onchange={(e) => onChange('tempoLatitude', e.currentTarget.value as Doctrine['tempoLatitude'])}
  >
    <option value="strict">Strict (always this tempo)</option>
    <option value="limited">Limited (one step for range or a charge)</option>
    <option value="free">Free (soldier's own choice)</option>
  </select>

  <div class="doctrine-field-head">
    <label class="toggle" for={tid('fire-while-rushing')}>
      <span>Fire between rushes</span>
      <input
        id={tid('fire-while-rushing')}
        data-testid={tid('fire-while-rushing')}
        type="checkbox"
        disabled={busy}
        checked={effective.fireWhileRushing}
        onchange={(e) => onChange('fireWhileRushing', e.currentTarget.checked)}
      />
    </label>
    {#if provenance}
      <span class="source-tag" data-testid={tid('source-fireWhileRushing')}>
        {sourceLabel('fireWhileRushing')}
      </span>
    {/if}
    {#if onReset && hasOverride('fireWhileRushing')}
      <button
        type="button"
        class="inherit-btn"
        data-testid={tid('reset-fireWhileRushing')}
        disabled={busy}
        onclick={() => onReset('fireWhileRushing')}
      >
        Inherit
      </button>
    {/if}
  </div>

  {@render head('initiative', 'initiative', 'Initiative')}
  <select
    id={tid('initiative')}
    data-testid={tid('initiative')}
    disabled={busy}
    value={effective.initiative}
    onchange={(e) => onChange('initiative', e.currentTarget.value as Doctrine['initiative'])}
  >
    <option value="high">High (autonomous)</option>
    <option value="low">Low (wait on leader)</option>
  </select>

  {@render head(
    'deploymentInertia',
    'deployment-inertia',
    `Deployment inertia (${formatDecimal(effective.deploymentInertia, 2)}×)`,
  )}
  <input
    id={tid('deployment-inertia')}
    data-testid={tid('deployment-inertia')}
    type="number"
    {...catalog.doctrineRules.deploymentInertia}
    disabled={busy}
    value={effective.deploymentInertia}
    oninput={(e) => handleFiniteInput('deploymentInertia', e.currentTarget.value)}
  />

  <div class="doctrine-field-head">
    <label class="toggle" for={tid('fire-at-suspected')}>
      <span>Fire at suspected contacts</span>
      <input
        id={tid('fire-at-suspected')}
        data-testid={tid('fire-at-suspected')}
        type="checkbox"
        disabled={busy}
        checked={effective.fireAtSuspected}
        onchange={(e) => onChange('fireAtSuspected', e.currentTarget.checked)}
      />
    </label>
    {#if provenance}
      <span class="source-tag" data-testid={tid('source-fireAtSuspected')}>
        {sourceLabel('fireAtSuspected')}
      </span>
    {/if}
    {#if onReset && hasOverride('fireAtSuspected')}
      <button
        type="button"
        class="inherit-btn"
        data-testid={tid('reset-fireAtSuspected')}
        disabled={busy}
        onclick={() => onReset('fireAtSuspected')}
      >
        Inherit
      </button>
    {/if}
  </div>
</details>

<style>
  .preset-row {
    display: flex;
    gap: 0.45rem;
    align-items: center;
    margin-bottom: 0.4rem;
  }
  .preset-row select {
    flex: 1;
    margin: 0;
  }
</style>
