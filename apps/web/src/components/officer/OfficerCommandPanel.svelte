<script lang="ts">
  /**
   * Officer Mode live command panel (ADR 0021 Part B): composes the HQ card
   * (`OfficerHqCard`), the clickable squad strip (`OfficerSquadStrip`), squad & nearby-voice
   * order buttons with standing formation / fire-discipline controls, and a pinned recipient selector.
   */
  import type { Snippet } from 'svelte';
  import { orderedGroupsForFaction } from '../../lib/doctrine';
  import { formatDecimal } from '../../lib/format';
  import type { StripRow } from '../../lib/officer-strip';
  import type { ArmedOrderTool } from '../../lib/order-plan';
  import OfficerHqCard from './OfficerHqCard.svelte';
  import OfficerSquadStrip from './OfficerSquadStrip.svelte';
  import { onMount } from 'svelte';
  import { keyLabeller, usKeyLabel } from '../../lib/keyboard';
  import { preferences } from '../preferences.svelte';
  import type {
    Catalog,
    FireDiscipline,
    Formation,
    GroupSnapshot,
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
    /** The frame's group cues, for who leads each group. */
    groupCues: readonly GroupSnapshot[];
    tick: number;
    disabled: boolean;
    armedTool: ArmedOrderTool;
    selectedTarget: string;
    /** Names of further squads each squad order also goes to (Shift-clicked on the map). */
    alsoOrdering?: string[];
    /** The squad strip's rows, and the squads Shift-clicked besides the recipient. */
    stripRows: StripRow[];
    extraGroups: readonly number[];
    affected: ReadonlySet<number>;
    canArm: (tool: ArmedOrderTool) => boolean;
    targeting: boolean;
    recording: boolean;
    onCancel: () => void;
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
    /** Shown below the squad strip. */
    children?: Snippet;
  }

  let {
    catalog,
    scenario,
    officer,
    groupCues,
    tick,
    disabled,
    armedTool,
    selectedTarget,
    alsoOrdering = [],
    stripRows,
    extraGroups,
    affected,
    canArm,
    targeting,
    recording,
    onCancel,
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
    children,
  }: Props = $props();

  const friendlyGroups = $derived(
    officer ? orderedGroupsForFaction(scenario.groups, officer.playerFaction) : [],
  );

  /** The officer himself can be sent somewhere, told to stay, or stopped. */
  const isOfficer = $derived(selectedTarget === 'officer');
  const isGroupTarget = $derived(selectedTarget.startsWith('group:'));

  function currentTarget(): OrderTarget {
    if (selectedTarget.startsWith('group:')) {
      return { kind: 'group', groupId: Number(selectedTarget.slice('group:'.length)) };
    }
    if (isOfficer) return { kind: 'commanderSelf' };
    return {
      kind: 'nearbyVoice',
      radiusM: Math.max(5, officer?.effectiveVoiceRange ?? 30),
    };
  }

  const noTarget = $derived(selectedTarget === 'none');
  const immediateDisabled = $derived(disabled || noTarget || recording);
  let key = $state.raw<(code: string) => string>(usKeyLabel);
  onMount(() => {
    void keyLabeller().then((label) => (key = label));
  });
  const shortcut = (n: number) =>
    (preferences.value.digitsRecallGroups ? 'Alt+' : '') + key(`Digit${n}`);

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

<div class="command-roster">
  <OfficerHqCard
    {shortcut}
    {recording}
    {catalog}
    {scenario}
    {officer}
    {groupCues}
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
    {affected}
    {disabled}
    onSelect={onSelectTarget}
    onToggle={onToggleSquad}
    onCenter={onCenterSquad}
  />

  {@render children?.()}
</div>

<section class="editor officer-card command-actions" data-testid="officer-orders-panel">
  <label>
    Recipient
    <select
      data-testid="officer-target-select"
      {disabled}
      value={selectedTarget}
      onchange={(e) => onSelectTarget(e.currentTarget.value)}
    >
      {#each friendlyGroups as { group, depth } (group.id)}
        <option value={`group:${group.id}`}> {'— '.repeat(depth)}{group.name}</option>
      {/each}
      <option value="officer">Officer only</option>
      <option value="nearby">Nearby soldiers (voice)</option>
      <option value="none">No recipient</option>
    </select>
  </label>
  {#if affected.size > 1 + extraGroups.length}
    <p class="officer-meta">Includes subordinates · {affected.size} groups total</p>
  {/if}
  {#if alsoOrdering.length > 0}
    <p class="officer-also" data-testid="officer-also-ordering">
      Also ordering: {alsoOrdering.join(', ')}
      {#if onClearExtras}<button class="text-button" onclick={onClearExtras}>clear</button>{/if}
    </p>
  {/if}
  {#if recording}<p class="officer-meta">Recording plan · Orders below add steps</p>{/if}
  <div class="officer-grid">
    <button
      class:active-tool={armedTool === 'moveAdvance'}
      data-testid="order-move-advance"
      disabled={disabled || !canArm('moveAdvance')}
      onclick={() => onSelectTool('moveAdvance')}
    >
      <kbd>{shortcut(3)}</kbd>Move / Advance
    </button>
    <button
      data-testid="order-hold-here"
      disabled={immediateDisabled}
      onclick={() => onIssueOrder({ target: currentTarget(), payload: { kind: 'hold' } })}
    >
      Hold Here
    </button>
    <button
      class:active-tool={armedTool === 'holdAtPoint'}
      data-testid="order-hold-point"
      disabled={disabled || !canArm('holdAtPoint')}
      onclick={() => onSelectTool('holdAtPoint')}
    >
      <kbd>{shortcut(4)}</kbd>Hold at Point
    </button>
    <button
      class:active-tool={armedTool === 'assaultCharge'}
      data-testid="order-assault-charge"
      disabled={disabled || !canArm('assaultCharge')}
      onclick={() => onSelectTool('assaultCharge')}
    >
      <kbd>{shortcut(5)}</kbd>Assault / Charge
    </button>
    <button
      class:active-tool={armedTool === 'fallBackRally'}
      data-testid="order-fallback-rally"
      disabled={disabled || !canArm('fallBackRally')}
      onclick={() => onSelectTool('fallBackRally')}
    >
      <kbd>{shortcut(6)}</kbd>Fall Back / Rally
    </button>
    <button
      class:active-tool={armedTool === 'beatenZone'}
      data-testid="order-beaten-zone"
      disabled={disabled || !canArm('beatenZone')}
      onclick={() => onSelectTool('beatenZone')}
    >
      <kbd>{shortcut(7)}</kbd>Fire Beaten Zone
    </button>
    <button
      data-testid="order-cancel"
      disabled={immediateDisabled}
      onclick={() => onIssueOrder({ target: currentTarget(), payload: { kind: 'cancelOrder' } })}
    >
      Revoke orders
    </button>
    <button data-testid="cancel-targeting" disabled={!targeting} onclick={onCancel}>
      <kbd>Esc</kbd>{recording ? 'Stop recording' : 'Cancel targeting'}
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
    <div class="officer-grid formations">
      {#each FORMATIONS as f (f.id)}
        <button
          data-testid={`order-formation-${f.id}`}
          disabled={immediateDisabled}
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
        disabled={immediateDisabled || isOfficer}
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
