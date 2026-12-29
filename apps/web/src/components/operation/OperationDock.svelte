<script lang="ts">
  /**
   * Right dock of an operation: the player's force, or in the break the squads he has left. While he
   * prepares a battle, the squad he picked can be placed and its doctrine, or his side's, changed
   * below. There is no control here for a battle under way.
   */
  import { areasHolding } from '../../lib/regroup';
  import type { Scenario } from '../../lib/types';
  import type { OperationBattle } from './operation-battle.svelte';
  import OperationDoctrine from './OperationDoctrine.svelte';
  import OperationForces from './OperationForces.svelte';
  import PostSelect from './PostSelect.svelte';
  import RegroupSquads from './RegroupSquads.svelte';

  interface Props {
    battle: OperationBattle;
    /** The battle on the map. */
    scenario: Scenario | null;
    /** The break is on screen. */
    posting: boolean;
    /** The soldiers picked on the field of a battle. */
    selection: number[];
    /** The squad picked while preparing one. */
    squad: number | null;
    /** Whose doctrine is open. */
    editing: 'side' | 'squad' | null;
  }

  let {
    battle,
    scenario,
    posting,
    selection = $bindable(),
    squad = $bindable(),
    editing = $bindable(),
  }: Props = $props();

  const catalog = $derived(battle.catalog);
  const setup = $derived(battle.setup);
  const report = $derived(battle.report);
  const briefing = $derived(battle.stage === 'briefing');
  const preparing = $derived(briefing || (posting && battle.preview !== null));
  const group = $derived(setup?.first.groups.find((g) => g.id === squad) ?? null);
  const planned = $derived(
    setup && battle.preset
      ? areasHolding(
          setup.startAreas,
          battle.preset.setup.first.units.filter((u) => u.group === squad),
        ).join(' and ')
      : '',
  );

  function pickSquad(groupId: number | null) {
    squad = groupId;
    editing = groupId === null ? null : 'squad';
  }

  const isOpen = (groupId: number | null) =>
    groupId === null ? editing === 'side' : editing === 'squad' && squad === groupId;

  function toggleDoctrine(groupId: number | null) {
    const open = isOpen(groupId);
    if (groupId !== null) squad = groupId;
    editing = open ? null : groupId === null ? 'side' : 'squad';
  }

  function post(groupId: number, area: number | null) {
    squad = groupId;
    battle.post(groupId, area);
  }
</script>

<aside class="dock dock-right sidebar split-dock" aria-label={posting ? 'Squads' : 'Force roster'}>
  {#if posting && catalog && setup && report}
    <div class="roster-pane">
      <RegroupSquads
        {catalog}
        {setup}
        {report}
        deployment={battle.deployment}
        preview={battle.preview}
        posts={battle.posts}
        dragged={(groupId) => battle.wasDragged(groupId)}
        selected={squad}
        busy={battle.busy}
        canPost={(groupId, area) => battle.canPost(groupId, area)}
        onPost={post}
        onSelect={(groupId) => (squad = squad === groupId ? null : groupId)}
        doctrineOpen={isOpen}
        onDoctrine={toggleDoctrine}
      />
    </div>
  {:else if scenario && setup}
    <OperationForces
      {battle}
      {scenario}
      faction={setup.faction}
      selection={briefing
        ? scenario.units.filter((u) => u.group === squad).map((u) => u.id)
        : selection}
      onSelect={(ids) => (selection = ids)}
      onSquad={pickSquad}
      doctrineOpen={editing === 'side'}
      onDoctrine={() => toggleDoctrine(null)}
    />
  {/if}
  {#if preparing && catalog && setup && scenario && editing && (editing === 'side' || squad !== null)}
    <div class="detail-pane" data-testid="prepare-pane">
      {#if briefing && editing === 'squad' && group && setup.startAreas.some((a) => a.places.length)}
        <div class="post">
          <PostSelect
            {group}
            areas={setup.startAreas}
            post={battle.starts[group.id]}
            {planned}
            busy={battle.busy}
            canPost={(groupId, area) => battle.canPost(groupId, area)}
            onPost={post}
          />
        </div>
      {/if}
      <OperationDoctrine
        {catalog}
        {scenario}
        faction={setup.faction}
        squad={editing === 'side' ? null : squad}
        busy={battle.busy}
        onEdit={(change) => battle.changeDoctrine(change)}
        onClose={() => (editing = null)}
      />
    </div>
  {/if}
</aside>

<style>
  .post {
    padding: 8px 16px 0;
    font-size: 12px;
  }
</style>
