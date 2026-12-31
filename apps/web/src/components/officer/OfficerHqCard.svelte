<script lang="ts">
  /**
   * Officer Mode HQ card (ADR 0021 Part B): the active commander, attenuated voice/whistle
   * ranges, current self-move or follow, 2IC handover lag, and the commander's own controls
   * (move, inspect, hold, stand by, follow a squad). Issues orders through `onIssueOrder`.
   */
  import { unitDefinition } from '../../lib/factions';
  import { formatFixed, formatWhole } from '../../lib/format';
  import { secondsUntil } from '../../lib/officer-events';
  import { followableGroups } from '../../lib/officer-setup';
  import { groupLabel as nameOfGroup, type ArmedOrderTool } from '../../lib/order-plan';
  import type {
    Catalog,
    GroupSnapshot,
    OfficerSnapshot,
    OrderInput,
    Scenario,
  } from '../../lib/types';

  interface Props {
    catalog: Catalog;
    scenario: Scenario;
    officer: OfficerSnapshot | null;
    /** The frame's group cues: who leads each group, as last seen or reported. */
    groupCues: readonly GroupSnapshot[];
    tick: number;
    disabled: boolean;
    shortcut: (n: number) => string;
    recording: boolean;
    armedTool: ArmedOrderTool;
    followGroupId: number | null;
    followDistance: number;
    onSelectTool: (tool: ArmedOrderTool) => void;
    onFollowGroupChange: (groupId: number | null) => void;
    onFollowDistanceChange: (distance: number) => void;
    onIssueOrder: (order: OrderInput) => void;
  }

  let {
    catalog,
    scenario,
    officer,
    groupCues,
    tick,
    disabled,
    shortcut,
    recording,
    armedTool,
    followGroupId,
    followDistance,
    onSelectTool,
    onFollowGroupChange,
    onFollowDistanceChange,
    onIssueOrder,
  }: Props = $props();

  /** The groups he may follow: never one he leads himself (#335), whoever commands now. */
  const friendlyGroups = $derived(
    officer
      ? followableGroups(scenario, officer.playerFaction, officer.activeCommanderId, groupCues)
      : [],
  );
  const canFollow = $derived(friendlyGroups.some(({ group }) => group.id === followGroupId));

  const commanderUnit = $derived(
    officer && officer.activeCommanderId !== null
      ? (scenario.units.find((u) => u.id === officer.activeCommanderId) ?? null)
      : null,
  );

  const groupLabel = (groupId: number) => nameOfGroup(scenario, groupId);
  const etaSeconds = (deliverTick: number) => secondsUntil(deliverTick, tick);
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
      Voice: <strong>{formatFixed(officer.effectiveVoiceRange, 1)} m</strong> · Whistle:
      <strong>{formatFixed(officer.effectiveWhistleRange, 1)} m</strong>
      {#if officer.commandStretch > 1.05}
        · {formatFixed(officer.commandStretch, 1)}× as far along his line, less across it
      {/if}
    </p>
    {#if officer.followGroupId !== null}
      <p class="officer-meta">
        Following {groupLabel(officer.followGroupId)} at {formatWhole(
          officer.followDistanceM ?? 12,
        )} m
      </p>
    {:else if officer.commanderMove}
      <p class="officer-meta">
        Moving to ({formatFixed(officer.commanderMove.x, 1)}, {formatFixed(
          officer.commanderMove.y,
          1,
        )})
      </p>
    {/if}
    {#if officer.handoverUntilTick > tick}
      <p class="officer-warn" data-testid="officer-handover-lag">
        2IC handover disruption: {etaSeconds(officer.handoverUntilTick)}s
      </p>
    {/if}
  {/if}
  <div class="officer-row">
    {#if scenario.map.battlefield?.batteries.some((b) => b.faction === officer?.playerFaction)}
      <button
        class:active-tool={armedTool === 'requestFire'}
        data-testid="request-fire"
        disabled={disabled || recording}
        onclick={() => onSelectTool('requestFire')}
      >
        {armedTool === 'requestFire' ? 'Pick battery target' : 'Request artillery'}
      </button>
    {/if}
    <button
      class:active-tool={armedTool === 'commanderMove'}
      data-testid="tool-commander-move"
      disabled={disabled || recording}
      onclick={() => onSelectTool('commanderMove')}
    >
      <kbd>{shortcut(1)}</kbd>Move HQ
    </button>
    <button
      class:active-tool={armedTool === 'inspect'}
      data-testid="tool-inspect-unit"
      {disabled}
      onclick={() => onSelectTool('inspect')}
    >
      <kbd>{shortcut(2)}</kbd>Inspect soldier
    </button>
  </div>
  <div class="officer-row">
    <button
      data-testid="cmd-self-hold"
      disabled={disabled || recording}
      onclick={() => onIssueOrder({ target: { kind: 'commanderSelf' }, payload: { kind: 'hold' } })}
    >
      HQ Hold
    </button>
    <button
      data-testid="cmd-self-cancel"
      title="Withdraws his order: he stays here, takes cover close by and defends himself."
      disabled={disabled || recording}
      onclick={() =>
        onIssueOrder({ target: { kind: 'commanderSelf' }, payload: { kind: 'cancelOrder' } })}
    >
      HQ Stand By
    </button>
  </div>
  {#if friendlyGroups.length > 0}
    <div class="officer-follow">
      <label>
        Follow squad
        <select
          data-testid="officer-follow-group"
          disabled={disabled || recording}
          value={canFollow ? String(followGroupId) : ''}
          onchange={(e) =>
            onFollowGroupChange(e.currentTarget.value ? Number(e.currentTarget.value) : null)}
        >
          {#if !canFollow}
            <option value="" disabled>Pick a group</option>
          {/if}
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
          disabled={disabled || recording}
          value={followDistance}
          oninput={(e) => onFollowDistanceChange(Number(e.currentTarget.value) || 12)}
        />
      </label>
      <button
        data-testid="cmd-self-follow"
        disabled={disabled || recording || !canFollow}
        onclick={() => {
          if (followGroupId !== null && canFollow) {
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
