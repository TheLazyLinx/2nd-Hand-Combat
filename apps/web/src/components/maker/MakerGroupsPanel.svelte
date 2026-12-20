<script lang="ts">
  /** MapMaker sidebar group tree panel: create, select, and browse faction group hierarchies. */
  import { orderedGroupsForFaction } from '../../lib/doctrine';
  import { factionColorHex } from '../../lib/factions';
  import type { Scenario } from '../../lib/types';

  interface Props {
    scenario: Scenario;
    selectedGroupId: number | null;
    onAddGroup: (factionId: number) => void;
    onSelectGroup: (groupId: number) => void;
  }

  let { scenario, selectedGroupId, onAddGroup, onSelectGroup }: Props = $props();

  const memberCount = (groupId: number) => scenario.units.filter((u) => u.group === groupId).length;
</script>

<section aria-label="Groups" data-testid="maker-groups">
  <h3 class="dock-eyebrow">Groups</h3>
  {#each scenario.factions as side (side.id)}
    {@const tree = orderedGroupsForFaction(scenario.groups, side.id)}
    <div class="group-faction-block" data-testid={`groups-faction-${side.id}`}>
      <div class="group-faction-head">
        <span>
          <i class="dot" style={`background:${factionColorHex(side.color)}`}></i>
          <strong>{side.name}</strong>
        </span>
        <button data-testid={`add-group-${side.id}`} onclick={() => onAddGroup(side.id)}>
          + Group
        </button>
      </div>
      {#if tree.length === 0}
        <p class="group-empty">No groups</p>
      {:else}
        {#each tree as { group, depth } (group.id)}
          <button
            class="group-row"
            class:active={selectedGroupId === group.id}
            data-testid={`select-group-${group.id}`}
            style={`margin-left: ${depth * 14}px`}
            onclick={() => onSelectGroup(group.id)}
          >
            <span>{depth > 0 ? '↳ ' : ''}{group.name}</span>
            <small>
              {memberCount(group.id)}u{group.leader !== undefined ? ` · L#${group.leader}` : ''}
            </small>
          </button>
        {/each}
      {/if}
    </div>
  {/each}
</section>
