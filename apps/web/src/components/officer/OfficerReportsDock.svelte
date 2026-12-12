<script lang="ts">
  /**
   * Officer Mode right dock: the after-action report, then either the "How to command" help
   * (briefing) or, during the battle, the contingency plan builder, the officer's event log and the
   * live status of the inspected soldier or heavy MG. Plan drafting state lives in `OfficerOrders`.
   */
  import { inventoryPending, livePosture, liveUnitState } from '../../lib/live-frame';
  import { squadOf } from '../../lib/live-status';
  import { planCaps } from '../../lib/order-plan';
  import type { Scenario } from '../../lib/types';
  import type { LiveBattle } from '../live-battle.svelte';
  import LiveGunStatus from '../LiveGunStatus.svelte';
  import Results from '../Results.svelte';
  import LiveUnitStatus from '../skirmish/LiveUnitStatus.svelte';
  import OfficerEventLog from './OfficerEventLog.svelte';
  import type { OfficerOrders } from './officer-orders.svelte';
  import OfficerPlanBuilder from './OfficerPlanBuilder.svelte';

  interface Props {
    battle: LiveBattle;
    orders: OfficerOrders;
    scenario: Scenario | null;
    /** Orders cannot be sent (battle over or no active commander). */
    disabled: boolean;
  }

  let { battle, orders, scenario, disabled }: Props = $props();

  const officer = $derived(battle.officer);
  const phase = $derived(battle.phase);
  const selectedUnit = $derived(
    scenario?.units.find((u) => u.id === orders.selectedUnitId) ?? null,
  );
  const selectedState = $derived(
    liveUnitState(
      battle.snapshot,
      orders.selectedUnitId,
      battle.inspectedInventory,
      battle.inspectedContacts,
    ),
  );
  const selectedInventoryPending = $derived(
    inventoryPending(battle.snapshot, orders.selectedUnitId, battle.inspectedInventory),
  );
</script>

<aside class="dock dock-right sidebar" aria-label="Plans and reports">
  {#if battle.result}<Results result={battle.result} factions={scenario?.factions ?? []} />{/if}
  {#if phase === 'setup'}
    <div class="sidebar-head">
      <p class="eyebrow">COMMAND</p>
      <h2>How to command</h2>
      <p>
        Click a soldier of yours to select his squad; Shift-click adds more squads, and each order
        goes to all of them. Click open ground to walk your officer there, or arm an order and click
        its target.
      </p>
    </div>
  {:else if battle.catalog && scenario}
    <OfficerPlanBuilder
      {scenario}
      caps={planCaps(officer)}
      capsNote={officer
        ? `${officer.commanderExperience} commander: up to ${planCaps(officer).steps} step(s) and ${planCaps(officer).branches} contingency plan(s).`
        : null}
      recordHint="arm Move, Hold, Charge, Rally or Beaten Zone and click the map for each step."
      groupId={orders.planGroupId}
      {disabled}
      draft={orders.planDraft}
      recording={orders.planRecording}
      onDraftChange={(d) => (orders.planDraft = d)}
      onRecordingChange={(slot) => (orders.planRecording = slot)}
      issues={orders.planRefusal ? [orders.planRefusal] : []}
      checking={orders.planChecking}
      onSend={() => void orders.sendPlan()}
    />
    <OfficerEventLog catalog={battle.catalog} {scenario} {officer} />
    {#if scenario && orders.selectedGunId !== null}
      <LiveGunStatus
        catalog={battle.catalog}
        {scenario}
        frame={battle.snapshot}
        gunId={orders.selectedGunId}
        onSelectUnit={(id) => {
          orders.selectedGunId = null;
          orders.selectedUnitId = id;
        }}
        onClose={() => (orders.selectedGunId = null)}
      />
    {:else if selectedUnit && selectedState}
      <LiveUnitStatus
        catalog={battle.catalog}
        unit={selectedUnit}
        state={selectedState}
        squad={squadOf(scenario, selectedUnit)}
        posture={livePosture(battle.snapshot, selectedUnit.id)}
        inventoryPending={selectedInventoryPending}
      />
    {/if}
  {/if}
</aside>
