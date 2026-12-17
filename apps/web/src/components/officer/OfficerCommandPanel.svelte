<script lang="ts">
  /**
   * Officer Mode live command panel (ADR 0021 Part B): composes the HQ card
   * (`OfficerHqCard`), the clickable squad strip (`OfficerSquadStrip`, U5), squad & nearby-voice
   * order buttons with standing formation / fire-discipline controls, and the in-transit / active
   * order readout (`OfficerOrderStatus`).
   */
  import { orderedGroupsForFaction } from '../../lib/doctrine';
  import { formatDecimal } from '../../lib/format';
  import type { StripRow } from '../../lib/officer-strip';
  import type { ArmedOrderTool } from '../../lib/order-plan';
  import OfficerHqCard from './OfficerHqCard.svelte';
  import OfficerSquadStrip from './OfficerSquadStrip.svelte';
  import OfficerOrderStatus from './OfficerOrderStatus.svelte';
  import type {
    Catalog,
    FireDiscipline,
    Formation,
    OfficerSnapshot,
    OrderInput,
    OrderTarget,
    RoutePreference,
    Scenario,
  } from '../../lib/types';

  interface Props {
    catalog: Catalog;
    scenario: Scenario;
    officer: OfficerSnapshot | null;
    tick: number;
    disabled: boolean;
    armedTool: ArmedOrderTool;
    selectedTarget: string;
    /** Names of further squads each squad order also goes to (Shift-clicked on the map). */
    alsoOrdering?: string[];
    /** The squad strip's rows, and the squads Shift-clicked besides the recipient. */
    stripRows: StripRow[];
    extraGroups: readonly number[];
    onToggleSquad: (groupId: number) => void;
    onCenterSquad: (groupId: number) => void;
    moveRoute: RoutePreference | 'doctrine';
    beatenRadius: number;
    followGroupId: number | null;
    followDistance: number;
    onSelectTool: (tool: ArmedOrderTool) => void;
    onSelectTarget: (targetKey: string) => void;
    onClearExtras?: () => void;
    onMoveRouteChange: (route: RoutePreference | 'doctrine') => void;
    onBeatenRadiusChange: (radius: number) => void;
    onFollowGroupChange: (groupId: number | null) => void;
    onFollowDistanceChange: (distance: number) => void;
    onIssueOrder: (order: OrderInput) => void;
  }

  let {
    catalog,
    scenario,
    officer,
    tick,
    disabled,
    armedTool,
    selectedTarget,
    alsoOrdering = [],
    stripRows,
    extraGroups,
    onToggleSquad,
    onCenterSquad,
    moveRoute,
    beatenRadius,
    followGroupId,
    followDistance,
    onSelectTool,
    onSelectTarget,
    onClearExtras,
    onMoveRouteChange,
    onBeatenRadiusChange,
    onFollowGroupChange,
    onFollowDistanceChange,
    onIssueOrder,
  }: Props = $props();

  const friendlyGroups = $derived(
    officer ? orderedGroupsForFaction(scenario.groups, officer.playerFaction) : [],
  );

  const isGroupTarget = $derived(selectedTarget.startsWith('group:'));

  function currentTarget(): OrderTarget {
    if (selectedTarget.startsWith('group:')) {
      return { kind: 'group', groupId: Number(selectedTarget.slice('group:'.length)) };
    }
    return {
      kind: 'nearbyVoice',
      radiusM: Math.max(5, officer?.effectiveVoiceRange ?? 30),
    };
  }

  const FORMATIONS: readonly { id: Formation; label: string }[] = [
    { id: 'loose', label: 'Loose' },
    { id: 'line', label: 'Line' },
    { id: 'skirmishLine', label: 'Skirmish' },
    { id: 'column', label: 'Column' },
  ];

  const DISCIPLINES: readonly { id: FireDiscipline; label: string }[] = [
    { id: 'atWill', label: 'At will' },
    { id: 'volley', label: 'Volley fire' },
    { id: 'holdFire', label: 'Hold fire' },
  ];
</script>

<OfficerHqCard
  {catalog}
  {scenario}
  {officer}
  {tick}
  {disabled}
  {armedTool}
  {followGroupId}
  {followDistance}
  {onSelectTool}
  {onFollowGroupChange}
  {onFollowDistanceChange}
  {onIssueOrder}
/>

<OfficerSquadStrip
  rows={stripRows}
  {selectedTarget}
  {extraGroups}
  {disabled}
  onSelect={onSelectTarget}
  onToggle={onToggleSquad}
  onCenter={onCenterSquad}
/>

<section class="editor officer-card" data-testid="officer-orders-panel">
  <p class="eyebrow">SQUAD & VOICE ORDERS</p>
  <label>
    Recipient
    <select
      data-testid="officer-target-select"
      {disabled}
      value={selectedTarget}
      onchange={(e) => onSelectTarget(e.currentTarget.value)}
    >
      {#each friendlyGroups as { group, depth } (group.id)}
        <option value={`group:${group.id}`}>{'— '.repeat(depth)}{group.name}</option>
      {/each}
      <option value="nearby">Nearby soldiers (voice)</option>
    </select>
  </label>
  {#if alsoOrdering.length > 0}
    <p class="officer-also" data-testid="officer-also-ordering">
      Also ordering: {alsoOrdering.join(', ')}
      {#if onClearExtras}<button class="text-button" onclick={onClearExtras}>clear</button>{/if}
    </p>
  {:else}
    <p class="officer-also muted">
      Tip: click a soldier on the map to pick his squad; Shift-click adds more.
    </p>
  {/if}

  <div class="officer-grid">
    <button
      class:active-tool={armedTool === 'moveAdvance'}
      data-testid="order-move-advance"
      {disabled}
      onclick={() => onSelectTool('moveAdvance')}
    >
      Move / Advance
    </button>
    <button
      data-testid="order-hold-here"
      {disabled}
      onclick={() => onIssueOrder({ target: currentTarget(), payload: { kind: 'hold' } })}
    >
      Hold Here
    </button>
    <button
      class:active-tool={armedTool === 'holdAtPoint'}
      data-testid="order-hold-point"
      {disabled}
      onclick={() => onSelectTool('holdAtPoint')}
    >
      Hold at Point
    </button>
    <button
      class:active-tool={armedTool === 'assaultCharge'}
      data-testid="order-assault-charge"
      {disabled}
      onclick={() => onSelectTool('assaultCharge')}
    >
      Assault / Charge
    </button>
    <button
      class:active-tool={armedTool === 'fallBackRally'}
      data-testid="order-fallback-rally"
      {disabled}
      onclick={() => onSelectTool('fallBackRally')}
    >
      Fall Back / Rally
    </button>
    <button
      class:active-tool={armedTool === 'beatenZone'}
      data-testid="order-beaten-zone"
      {disabled}
      onclick={() => onSelectTool('beatenZone')}
    >
      Fire Beaten Zone
    </button>
    <button
      data-testid="order-cancel"
      {disabled}
      onclick={() => onIssueOrder({ target: currentTarget(), payload: { kind: 'cancelOrder' } })}
    >
      Cancel Order
    </button>
  </div>

  {#if armedTool === 'moveAdvance'}
    <label>
      Route preference
      <select
        data-testid="order-route-select"
        {disabled}
        value={moveRoute}
        onchange={(e) => onMoveRouteChange(e.currentTarget.value as RoutePreference | 'doctrine')}
      >
        <option value="doctrine">Squad doctrine</option>
        <option value="fastest">Fastest</option>
        <option value="protected">Protected</option>
      </select>
    </label>
  {:else if armedTool === 'beatenZone'}
    <label>
      Beaten zone radius ({formatDecimal(beatenRadius, 1)} m)
      <input
        type="range"
        min="4"
        max="25"
        step="1"
        {disabled}
        value={beatenRadius}
        oninput={(e) => onBeatenRadiusChange(Number(e.currentTarget.value))}
      />
    </label>
  {/if}

  {#if isGroupTarget}
    <p class="officer-subhead">Formation</p>
    <div class="officer-grid">
      {#each FORMATIONS as f (f.id)}
        <button
          data-testid={`order-formation-${f.id}`}
          {disabled}
          onclick={() =>
            onIssueOrder({
              target: currentTarget(),
              payload: { kind: 'setFormation', formation: f.id },
            })}
        >
          {f.label}
        </button>
      {/each}
    </div>
  {/if}

  <p class="officer-subhead">Fire discipline</p>
  <div class="officer-row">
    {#each DISCIPLINES as d (d.id)}
      <button
        data-testid={`order-discipline-${d.id}`}
        {disabled}
        onclick={() =>
          onIssueOrder({
            target: currentTarget(),
            payload: { kind: 'setFireDiscipline', discipline: d.id },
          })}
      >
        {d.label}
      </button>
    {/each}
  </div>
</section>

<OfficerOrderStatus {scenario} {officer} {tick} />
