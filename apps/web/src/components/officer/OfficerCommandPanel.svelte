<script lang="ts">
  /**
   * Officer Mode live command panel (ADR 0021 Part B):
   * displays active commander voice/whistle radii, commander self-movement controls,
   * squad & nearby-voice order buttons, standing formation/fire-discipline controls,
   * and live in-transit + active order readouts.
   */
  import { orderedGroupsForFaction } from '../../lib/doctrine';
  import { unitDefinition } from '../../lib/factions';
  import type {
    Catalog,
    FireDiscipline,
    Formation,
    OfficerSnapshot,
    OrderInput,
    OrderPayload,
    OrderTarget,
    RoutePreference,
    Scenario,
  } from '../../lib/types';

  export type ArmedOrderTool =
    | 'commanderMove'
    | 'inspect'
    | 'moveAdvance'
    | 'holdAtPoint'
    | 'assaultCharge'
    | 'fallBackRally'
    | 'beatenZone';

  interface Props {
    catalog: Catalog;
    scenario: Scenario;
    officer: OfficerSnapshot | null;
    tick: number;
    disabled: boolean;
    armedTool: ArmedOrderTool;
    selectedTarget: string;
    moveRoute: RoutePreference | 'doctrine';
    beatenRadius: number;
    followGroupId: number | null;
    followDistance: number;
    onSelectTool: (tool: ArmedOrderTool) => void;
    onSelectTarget: (targetKey: string) => void;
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
    moveRoute,
    beatenRadius,
    followGroupId,
    followDistance,
    onSelectTool,
    onSelectTarget,
    onMoveRouteChange,
    onBeatenRadiusChange,
    onFollowGroupChange,
    onFollowDistanceChange,
    onIssueOrder,
  }: Props = $props();

  const friendlyGroups = $derived(
    officer ? orderedGroupsForFaction(scenario.groups, officer.playerFaction) : [],
  );

  const commanderUnit = $derived(
    officer && officer.activeCommanderId !== null
      ? (scenario.units.find((u) => u.id === officer.activeCommanderId) ?? null)
      : null,
  );

  const isGroupTarget = $derived(selectedTarget.startsWith('group:'));

  function currentTarget(): OrderTarget {
    if (selectedTarget.startsWith('group:')) {
      return { kind: 'group', groupId: Number(selectedTarget.slice('group:'.length)) };
    }
    return {
      kind: 'nearbyVoice',
      radiusM: Math.max(5, Math.round(officer?.effectiveVoiceRange ?? 30)),
    };
  }

  function groupLabel(groupId: number): string {
    return scenario.groups.find((g) => g.id === groupId)?.name ?? `Group #${groupId}`;
  }

  function targetLabel(target: OrderTarget): string {
    if (target.kind === 'commanderSelf') return 'Commander';
    if (target.kind === 'group') return groupLabel(target.groupId);
    return `Nearby (${Math.round(target.radiusM)} m)`;
  }

  function payloadLabel(payload: OrderPayload): string {
    switch (payload.kind) {
      case 'commanderMove':
        return 'Move Commander';
      case 'commanderFollow':
        return `Follow ${groupLabel(payload.groupId)}`;
      case 'moveAdvance':
        return 'Move / Advance';
      case 'hold':
        return payload.position ? 'Hold Position' : 'Hold Here';
      case 'assaultCharge':
        return 'Assault / Charge';
      case 'fallBackRally':
        return 'Fall Back / Rally';
      case 'fireOnBeatenZone':
        return `Beaten Zone (${payload.radius} m)`;
      case 'setFormation':
        return `Formation: ${payload.formation}`;
      case 'setFireDiscipline':
        return `Fire: ${payload.discipline}`;
      case 'orientEmplaced':
        return `Orient MG #${payload.mountId}`;
      case 'relocateEmplaced':
        return `Relocate MG #${payload.mountId}`;
      case 'cancelOrder':
        return 'Cancel Orders';
    }
  }

  function etaSeconds(deliverTick: number): string {
    return Math.max(0, (deliverTick - tick) * 0.05).toFixed(1);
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
  ];
</script>

<section class="editor officer-card" data-testid="officer-status">
  <p class="eyebrow">ACTIVE COMMANDER</p>
  <h3>
    {#if commanderUnit}
      {unitDefinition(catalog, commanderUnit.definitionId).name} #{commanderUnit.id}
    {:else}
      No combat-effective commander
    {/if}
  </h3>
  {#if officer}
    <p class="officer-meta">
      Voice: <strong>{officer.effectiveVoiceRange.toFixed(1)} m</strong> · Whistle:
      <strong>{officer.effectiveWhistleRange.toFixed(1)} m</strong>
    </p>
    {#if officer.followGroupId !== null}
      <p class="officer-meta">
        Following {groupLabel(officer.followGroupId)} at {officer.followDistanceM?.toFixed(0) ?? 12} m
      </p>
    {:else if officer.commanderMove}
      <p class="officer-meta">
        Moving to ({officer.commanderMove.x.toFixed(1)}, {officer.commanderMove.y.toFixed(1)})
      </p>
    {/if}
    {#if officer.handoverUntilTick > tick}
      <p class="officer-warn" data-testid="officer-handover-lag">
        2IC handover disruption: {etaSeconds(officer.handoverUntilTick)}s
      </p>
    {/if}
  {/if}
  <div class="officer-row">
    <button
      class:active-tool={armedTool === 'commanderMove'}
      data-testid="tool-commander-move"
      {disabled}
      onclick={() => onSelectTool('commanderMove')}
    >
      Click map: Move HQ
    </button>
    <button
      class:active-tool={armedTool === 'inspect'}
      data-testid="tool-inspect-unit"
      {disabled}
      onclick={() => onSelectTool('inspect')}
    >
      Inspect soldier
    </button>
  </div>
  <div class="officer-row">
    <button
      data-testid="cmd-self-hold"
      {disabled}
      onclick={() => onIssueOrder({ target: { kind: 'commanderSelf' }, payload: { kind: 'hold' } })}
    >
      HQ Hold
    </button>
    <button
      data-testid="cmd-self-cancel"
      {disabled}
      onclick={() =>
        onIssueOrder({ target: { kind: 'commanderSelf' }, payload: { kind: 'cancelOrder' } })}
    >
      HQ Autonomous
    </button>
  </div>
  {#if friendlyGroups.length > 0}
    <div class="officer-follow">
      <label>
        Follow squad
        <select
          data-testid="officer-follow-group"
          {disabled}
          value={followGroupId === null ? '' : String(followGroupId)}
          onchange={(e) =>
            onFollowGroupChange(e.currentTarget.value ? Number(e.currentTarget.value) : null)}
        >
          {#each friendlyGroups as { group, depth } (group.id)}
            <option value={String(group.id)}>{'— '.repeat(depth)}{group.name}</option>
          {/each}
        </select>
      </label>
      <label>
        Dist (m)
        <input
          type="number"
          min="3"
          max="80"
          step="1"
          {disabled}
          value={followDistance}
          oninput={(e) => onFollowDistanceChange(Number(e.currentTarget.value) || 12)}
        />
      </label>
      <button
        data-testid="cmd-self-follow"
        disabled={disabled || followGroupId === null}
        onclick={() => {
          if (followGroupId !== null) {
            onIssueOrder({
              target: { kind: 'commanderSelf' },
              payload: {
                kind: 'commanderFollow',
                groupId: followGroupId,
                distanceM: followDistance,
              },
            });
          }
        }}
      >
        Follow
      </button>
    </div>
  {/if}
</section>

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
      Beaten zone radius ({beatenRadius} m)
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

<section class="editor officer-card" data-testid="officer-in-transit">
  <p class="eyebrow">IN-TRANSIT ORDERS ({officer?.inTransitOrders.length ?? 0})</p>
  {#if !officer || officer.inTransitOrders.length === 0}
    <p class="officer-empty">No orders in transit.</p>
  {:else}
    <ul class="officer-list">
      {#each officer.inTransitOrders as item (item.seq)}
        <li data-testid={`in-transit-${item.seq}`}>
          <strong>#{item.seq} {targetLabel(item.target)}</strong>
          <span>{payloadLabel(item.payload)}</span>
          <small>{item.transport.toUpperCase()} · ETA {etaSeconds(item.deliverTick)}s</small>
        </li>
      {/each}
    </ul>
  {/if}
  <p class="officer-subhead">ACTIVE SQUAD ORDERS ({officer?.activeGroupOrders.length ?? 0})</p>
  {#if !officer || officer.activeGroupOrders.length === 0}
    <p class="officer-empty" data-testid="officer-active-orders">Autonomous doctrine.</p>
  {:else}
    <ul class="officer-list" data-testid="officer-active-orders">
      {#each officer.activeGroupOrders as active (active.groupId)}
        <li>
          <strong>{groupLabel(active.groupId)}</strong>
          <span>
            {active.maneuver ? payloadLabel(active.maneuver) : 'Autonomous'}
            {active.beatenZone ? ` + Beaten Zone (${active.beatenZoneRadius ?? 8} m)` : ''}
          </span>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .officer-card {
    border-bottom: 1px solid #deded0;
  }
  .officer-meta {
    font-size: 12px;
    color: #555e4e;
    margin: 4px 0;
  }
  .officer-warn {
    font-size: 11px;
    font-weight: 700;
    color: #9e3d28;
    margin: 6px 0;
  }
  .officer-subhead {
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.12em;
    color: #7d8172;
    margin: 12px 0 6px;
    text-transform: uppercase;
  }
  .officer-row,
  .officer-grid {
    display: grid;
    gap: 6px;
    margin-top: 8px;
  }
  .officer-row {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .officer-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .officer-row button,
  .officer-grid button,
  .officer-follow button {
    border: 1px solid #a5aa98;
    background: #f5f2e8;
    color: #30382d;
    padding: 7px 8px;
    font-size: 11px;
    font-weight: 700;
  }
  button.active-tool {
    background: #bd6b42;
    border-color: #bd6b42;
    color: #ffffff;
  }
  .officer-follow {
    display: grid;
    grid-template-columns: 1fr 70px auto;
    gap: 6px;
    align-items: end;
    margin-top: 10px;
  }
  .officer-follow label {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin: 0;
    font-size: 10px;
  }
  .officer-follow select,
  .officer-follow input,
  .officer-card select {
    width: 100%;
    padding: 4px 6px;
    border: 1px solid #b8bca9;
    background: #ffffff;
    font-size: 11px;
  }
  .officer-empty {
    font-size: 11px;
    color: #7d8172;
    margin-top: 6px;
  }
  .officer-list {
    list-style: none;
    padding: 0;
    margin: 6px 0 0;
    display: grid;
    gap: 6px;
  }
  .officer-list li {
    background: #f5f2e8;
    border: 1px solid #d8d8c8;
    padding: 6px 8px;
    font-size: 11px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .officer-list small {
    color: #a15b39;
    font-weight: 700;
    font-size: 10px;
  }
</style>
