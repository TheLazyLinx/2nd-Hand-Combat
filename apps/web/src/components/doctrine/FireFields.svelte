<script lang="ts">
  /**
   * Fire & Discipline doctrine: fire discipline, tempo and latitude (ADR 0026 §3),
   * fire posture and fire between rushes (ADR 0025), fire on the move, fire spreading,
   * suspected-contact fire (ADR 0019), and the bayonet (ADR 0015).
   */
  import type { Doctrine } from '../../lib/types';
  import DoctrineField from './DoctrineField.svelte';
  import { nonNegativeInt, type DoctrineFieldsCtx } from './fields';

  let { ctx }: { ctx: DoctrineFieldsCtx } = $props();

  const d = $derived(ctx.effective);
</script>

<DoctrineField {ctx} field="fireDiscipline" label="Fire discipline" inputId="fire-discipline">
  <select
    id={ctx.tid('fire-discipline')}
    data-testid={ctx.tid('fire-discipline')}
    disabled={ctx.busy}
    value={d.fireDiscipline}
    onchange={(e) =>
      ctx.onChange('fireDiscipline', e.currentTarget.value as Doctrine['fireDiscipline'])}
  >
    <option value="atWill">At will</option>
    <option value="volley">Volley fire</option>
    <option value="holdFire">Hold fire</option>
  </select>
</DoctrineField>

<DoctrineField {ctx} field="fireTempo" label="Fire tempo" inputId="fire-tempo">
  <select
    id={ctx.tid('fire-tempo')}
    data-testid={ctx.tid('fire-tempo')}
    disabled={ctx.busy}
    value={d.fireTempo}
    onchange={(e) => ctx.onChange('fireTempo', e.currentTarget.value as Doctrine['fireTempo'])}
  >
    <option value="rapid">Rapid (snap shots)</option>
    <option value="aimed">Aimed (until on the target)</option>
    <option value="deliberate">Deliberate (slow, careful)</option>
  </select>
</DoctrineField>

<DoctrineField {ctx} field="tempoLatitude" label="Tempo latitude" inputId="tempo-latitude">
  <select
    id={ctx.tid('tempo-latitude')}
    data-testid={ctx.tid('tempo-latitude')}
    disabled={ctx.busy}
    value={d.tempoLatitude}
    onchange={(e) =>
      ctx.onChange('tempoLatitude', e.currentTarget.value as Doctrine['tempoLatitude'])}
  >
    <option value="strict">Strict (always this tempo)</option>
    <option value="limited">Limited (one step for range or a charge)</option>
    <option value="free">Free (soldier's own choice)</option>
  </select>
</DoctrineField>

<DoctrineField {ctx} field="firePosture" label="Fire posture" inputId="fire-posture">
  <select
    id={ctx.tid('fire-posture')}
    data-testid={ctx.tid('fire-posture')}
    disabled={ctx.busy}
    value={d.firePosture}
    onchange={(e) => ctx.onChange('firePosture', e.currentTarget.value as Doctrine['firePosture'])}
  >
    <option value="auto">Auto (lowest that still sees)</option>
    <option value="standing">Standing</option>
    <option value="kneeling">Kneeling</option>
    <option value="prone">Prone</option>
  </select>
</DoctrineField>

<DoctrineField
  {ctx}
  field="fireWhileMoving"
  label="Fire while moving"
  inputId="fire-while-moving"
  toggle
/>
<DoctrineField
  {ctx}
  field="fireWhileRushing"
  label="Fire between rushes"
  inputId="fire-while-rushing"
  toggle
/>

<DoctrineField
  {ctx}
  field="maxShootersPerTarget"
  label={d.maxShootersPerTarget > 0
    ? `Spread fire after ${d.maxShootersPerTarget} on a target`
    : 'No fire spreading'}
  inputId="max-shooters"
>
  <input
    id={ctx.tid('max-shooters')}
    data-testid={ctx.tid('max-shooters')}
    type="number"
    {...ctx.catalog.doctrineRules.maxShootersPerTarget}
    disabled={ctx.busy}
    value={d.maxShootersPerTarget}
    oninput={(e) => {
      const value = nonNegativeInt(e.currentTarget.value);
      if (value !== null) ctx.onChange('maxShootersPerTarget', value);
    }}
  />
  <small>Riflemen only: machine guns are not counted and do not spread.</small>
</DoctrineField>

<DoctrineField
  {ctx}
  field="fireAtSuspected"
  label="Fire at suspected contacts"
  inputId="fire-at-suspected"
  toggle
>
  <small>Riflemen only: machine guns always fire at suspected contacts.</small>
</DoctrineField>

<DoctrineField {ctx} field="bayonet" label="Bayonet / sabre" inputId="bayonet">
  <select
    id={ctx.tid('bayonet')}
    data-testid={ctx.tid('bayonet')}
    disabled={ctx.busy}
    value={d.bayonet}
    onchange={(e) => ctx.onChange('bayonet', e.currentTarget.value as Doctrine['bayonet'])}
  >
    <option value="never">Never</option>
    <option value="onCharge">Fix / draw when charging</option>
    <option value="fixed">Fixed from the start</option>
  </select>
</DoctrineField>
