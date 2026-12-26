<script lang="ts">
  /**
   * Engagement & Movement doctrine: mission, engagement and charge distances, what
   * the charge waits for (ADR 0032 §1), when to fall back, and position and route preferences.
   * A soldier who keeps with his leader has no mission of his own, so it is hidden for him.
   * Bounds come from `catalog.doctrineRules`; Rust validates the values.
   */
  import { formatDecimal } from '../../lib/format';
  import type { Doctrine } from '../../lib/types';
  import DoctrineField from './DoctrineField.svelte';
  import { finiteNumber, isOverridden, type DoctrineFieldsCtx } from './fields';

  interface Props {
    ctx: DoctrineFieldsCtx;
    /** Engagement-distance slider maximum (weapon range); defaults to the doctrine rule. */
    engagementMax?: number;
  }

  let { ctx, engagementMax }: Props = $props();

  const d = $derived(ctx.effective);
  const rules = $derived(ctx.catalog.doctrineRules);
  const followsLeader = $derived(
    ctx.squadRole === 'follower' && (d.formation !== 'loose' || d.initiative === 'low'),
  );
  /** One step below the lowest fall-back line stands for never. */
  const neverFallsBack = $derived(rules.fallbackHp.min - rules.fallbackHp.step);
  const chargeLabel = $derived(
    d.chargeDistance > 0
      ? `Charge within ${formatDecimal(d.chargeDistance, 1)} m`
      : d.chargeDistance === 0
        ? 'Never charge'
        : `Charge distance (${formatDecimal(d.chargeDistance, 1)} m)`,
  );
</script>

{#if followsLeader && !isOverridden(ctx, 'mission')}
  <small data-testid={ctx.tid('mission-from-leader')}>
    Mission: he keeps with his leader, so the squad's mission counts.
  </small>
{:else}
  <DoctrineField {ctx} field="mission" label="Mission" inputId="mission">
    <select
      id={ctx.tid('mission')}
      data-testid={ctx.tid('mission')}
      disabled={ctx.busy}
      value={d.mission}
      onchange={(e) => ctx.onChange('mission', e.currentTarget.value as Doctrine['mission'])}
    >
      <option value="patrol">Patrol</option><option value="hold">Hold position</option>
    </select>
  </DoctrineField>
{/if}

<DoctrineField
  {ctx}
  field="engagementDistance"
  label="Approach distance"
  value={formatDecimal(d.engagementDistance, 1)}
  inputId="distance"
  testId="engagement-distance"
>
  <input
    id={ctx.tid('distance')}
    data-testid={ctx.tid('engagement-distance')}
    aria-describedby={ctx.tid('approach-help')}
    type="range"
    min={rules.engagementDistance.min}
    max={engagementMax ?? rules.engagementDistance.max}
    step={rules.engagementDistance.step}
    disabled={ctx.busy}
    value={d.engagementDistance}
    oninput={(e) => ctx.onChange('engagementDistance', Number(e.currentTarget.value))}
  />
  <div class="range-labels"><span>CLOSE</span><span>FAR</span></div>
  <small id={ctx.tid('approach-help')}>
    How close soldiers try to get. With a 5 m approach, Hold can fire at a visible enemy 60 m away
    if the weapon reaches. Patrol may move closer first.
  </small>
</DoctrineField>

<DoctrineField {ctx} field="chargeDistance" label={chargeLabel} inputId="charge-distance">
  <input
    id={ctx.tid('charge-distance')}
    data-testid={ctx.tid('charge-distance')}
    type="number"
    {...rules.chargeDistance}
    disabled={ctx.busy}
    value={d.chargeDistance}
    oninput={(e) => {
      const value = finiteNumber(e.currentTarget.value);
      if (value !== null) ctx.onChange('chargeDistance', value);
    }}
  />
</DoctrineField>

<DoctrineField {ctx} field="chargeTrigger" label="Charge when" inputId="charge-trigger">
  <select
    id={ctx.tid('charge-trigger')}
    data-testid={ctx.tid('charge-trigger')}
    disabled={ctx.busy}
    value={d.chargeTrigger}
    onchange={(e) =>
      ctx.onChange('chargeTrigger', e.currentTarget.value as Doctrine['chargeTrigger'])}
  >
    <option value="distance">Within charge distance</option>
    <option value="enemySuppressed">Enemy down and his fire slackened</option>
  </select>
</DoctrineField>

<DoctrineField
  {ctx}
  field="fallbackHp"
  label="Fall back at or below HP"
  value={d.fallbackHp > neverFallsBack ? `${formatDecimal(d.fallbackHp, 1)}%` : 'Never'}
  inputId="fallback"
  testId="fallback-hp"
>
  <input
    id={ctx.tid('fallback')}
    data-testid={ctx.tid('fallback-hp')}
    type="range"
    min={neverFallsBack}
    max={rules.fallbackHp.max}
    step={rules.fallbackHp.step}
    disabled={ctx.busy}
    value={Math.max(d.fallbackHp, neverFallsBack)}
    oninput={(e) => {
      const value = Number(e.currentTarget.value);
      ctx.onChange('fallbackHp', value > neverFallsBack ? value : 0);
    }}
  />
  <div class="range-labels"><span>NEVER</span><span>EARLY</span></div>
</DoctrineField>

<DoctrineField
  {ctx}
  field="positionPreference"
  label="Position preference"
  inputId="position-preference"
>
  <select
    id={ctx.tid('position-preference')}
    data-testid={ctx.tid('position-preference')}
    disabled={ctx.busy}
    value={d.positionPreference}
    onchange={(e) =>
      ctx.onChange('positionPreference', e.currentTarget.value as Doctrine['positionPreference'])}
  >
    <option value="cover">Cover</option>
    <option value="concealment">Concealment</option>
  </select>
</DoctrineField>

<DoctrineField {ctx} field="routePreference" label="Route preference" inputId="route-preference">
  <select
    id={ctx.tid('route-preference')}
    data-testid={ctx.tid('route-preference')}
    disabled={ctx.busy}
    value={d.routePreference}
    onchange={(e) =>
      ctx.onChange('routePreference', e.currentTarget.value as Doctrine['routePreference'])}
  >
    <option value="fastest">Fastest</option><option value="protected">Protected</option>
  </select>
</DoctrineField>
