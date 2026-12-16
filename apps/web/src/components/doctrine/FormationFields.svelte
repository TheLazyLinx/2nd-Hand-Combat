<script lang="ts">
  /**
   * Formation & Initiative doctrine (UI plan U6, ADR 0018): squad formation, its spacing and
   * whether it holds over cover (shown only for a drill formation), initiative, and deployment
   * inertia.
   */
  import { formatDecimal } from '../../lib/format';
  import type { Doctrine } from '../../lib/types';
  import DoctrineField from './DoctrineField.svelte';
  import { finiteNumber, type DoctrineFieldsCtx } from './fields';

  let { ctx }: { ctx: DoctrineFieldsCtx } = $props();

  const d = $derived(ctx.effective);
  const rules = $derived(ctx.catalog.doctrineRules);
</script>

<DoctrineField {ctx} field="formation" label="Formation" inputId="formation">
  <select
    id={ctx.tid('formation')}
    data-testid={ctx.tid('formation')}
    disabled={ctx.busy}
    value={d.formation}
    onchange={(e) => ctx.onChange('formation', e.currentTarget.value as Doctrine['formation'])}
  >
    <option value="loose">Loose (individual)</option>
    <option value="line">Line</option>
    <option value="skirmishLine">Skirmish line</option>
    <option value="column">Column</option>
  </select>
</DoctrineField>

{#if d.formation !== 'loose'}
  <DoctrineField
    {ctx}
    field="formationSpacing"
    label={d.formationSpacing > 0
      ? `Formation spacing (${formatDecimal(d.formationSpacing, 2)} m)`
      : 'Formation spacing (default)'}
    inputId="formation-spacing"
  >
    <input
      id={ctx.tid('formation-spacing')}
      data-testid={ctx.tid('formation-spacing')}
      type="number"
      {...rules.formationSpacing}
      disabled={ctx.busy}
      value={d.formationSpacing}
      oninput={(e) => {
        const value = finiteNumber(e.currentTarget.value);
        if (value !== null) ctx.onChange('formationSpacing', value);
      }}
    />
  </DoctrineField>

  <DoctrineField
    {ctx}
    field="formationOverCover"
    label="Hold formation over cover"
    inputId="formation-over-cover"
    toggle
  />
{/if}

<DoctrineField {ctx} field="initiative" label="Initiative" inputId="initiative">
  <select
    id={ctx.tid('initiative')}
    data-testid={ctx.tid('initiative')}
    disabled={ctx.busy}
    value={d.initiative}
    onchange={(e) => ctx.onChange('initiative', e.currentTarget.value as Doctrine['initiative'])}
  >
    <option value="high">High (autonomous)</option>
    <option value="low">Low (wait on leader)</option>
  </select>
</DoctrineField>

<DoctrineField
  {ctx}
  field="deploymentInertia"
  label={`Deployment inertia (${formatDecimal(d.deploymentInertia, 2)}×)`}
  inputId="deployment-inertia"
>
  <input
    id={ctx.tid('deployment-inertia')}
    data-testid={ctx.tid('deployment-inertia')}
    type="number"
    {...rules.deploymentInertia}
    disabled={ctx.busy}
    value={d.deploymentInertia}
    oninput={(e) => {
      const value = finiteNumber(e.currentTarget.value);
      if (value !== null) ctx.onChange('deploymentInertia', value);
    }}
  />
</DoctrineField>
