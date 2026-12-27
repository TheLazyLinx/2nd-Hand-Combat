<script lang="ts">
  /**
   * Right dock while a battle of the operation is fought or looked at: the player's own men by
   * squad, and the selected soldier's live status as the viewer may see it. The other side has no
   * roster here, since its size is not the player's to know. Presentation only.
   */
  import { inventoryPending, livePosture, liveUnitState } from '../../lib/live-frame';
  import { squadOf } from '../../lib/live-status';
  import { rosterPoint, type RosterTarget } from '../../lib/roster-focus';
  import type { Scenario } from '../../lib/types';
  import FactionPanel from '../FactionPanel.svelte';
  import LiveUnitStatus from '../skirmish/LiveUnitStatus.svelte';
  import type { OperationBattle } from './operation-battle.svelte';

  interface Props {
    battle: OperationBattle;
    scenario: Scenario;
    faction: number;
    selection: readonly number[];
    onSelect: (ids: number[]) => void;
  }

  let { battle, scenario, faction, selection, onSelect }: Props = $props();

  const side = $derived(scenario.factions.findIndex((f) => f.id === faction));
  const briefing = $derived(battle.stage === 'briefing');
  const selected = $derived(selection.length === 1 ? selection[0] : null);
  const unit = $derived(scenario.units.find((u) => u.id === selected) ?? null);
  const state = $derived(
    liveUnitState(battle.snapshot, selected, battle.inspectedInventory, battle.inspectedContacts),
  );

  function center(target: RosterTarget) {
    const point = rosterPoint(target, scenario, battle.snapshot);
    if (point) battle.battlefield?.centerOn(point);
  }
</script>

<div class="roster-pane">
  <div class="sidebar-head">
    <p class="eyebrow">FORCE ROSTER</p>
    <h2>Your force</h2>
  </div>
  {#if scenario.factions[side]}
    <FactionPanel
      faction={scenario.factions[side]}
      {side}
      {scenario}
      snapshot={battle.snapshot}
      catalog={battle.catalog}
      {selection}
      editable={briefing}
      busy={battle.busy}
      onSelect={(id) => onSelect([id])}
      onSelectSquad={(groupId) =>
        onSelect(scenario.units.filter((u) => u.group === groupId).map((u) => u.id))}
      onCenter={center}
    />
  {/if}
</div>
<div class="detail-pane">
  {#if battle.catalog && unit && state}
    <LiveUnitStatus
      catalog={battle.catalog}
      {unit}
      {state}
      squad={squadOf(scenario, unit)}
      posture={livePosture(battle.snapshot, unit.id)}
      inventoryPending={inventoryPending(battle.snapshot, unit.id, battle.inspectedInventory)}
      contactsWithheld={battle.snapshot?.unitSummary(unit.id)?.stateWithheld}
    />
  {/if}
</div>
