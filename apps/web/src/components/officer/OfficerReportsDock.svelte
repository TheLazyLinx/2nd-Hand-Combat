<script lang="ts">
  /**
   * Officer Mode right dock: the "How to command" help (briefing) or, during the battle, three
   * tabs: Plan (the contingency plan builder), Events (the officer's event
   * log, with an unread badge for reports that came in while another tab was open) and Inspect
   * (the live status of the soldier or heavy MG picked on the map; a map pick opens it). WAI-ARIA
   * tabs: ArrowLeft, ArrowRight, Home and End move between them. Plan drafting and the open tab live in
   * `OfficerOrders`. The after-action report is a modal (`ResultsModal`).
   */
  import { inventoryPending, livePosture, liveUnitState } from '../../lib/live-frame';
  import { squadOf } from '../../lib/live-status';
  import { officerLogLines } from '../../lib/officer-events';
  import { groupLabel, planCaps } from '../../lib/order-plan';
  import { tabKeyTarget } from '../../lib/tab-keys';
  import type { Scenario } from '../../lib/types';
  import type { LiveBattle } from '../live-battle.svelte';
  import LiveGunStatus from '../LiveGunStatus.svelte';
  import LiveUnitStatus from '../skirmish/LiveUnitStatus.svelte';
  import OfficerOrderStatus from './OfficerOrderStatus.svelte';
  import MissionBrief from './MissionBrief.svelte';
  import OfficerEventLog from './OfficerEventLog.svelte';
  import type { DockTab, OfficerOrders } from './officer-orders.svelte';
  import OfficerPlanBuilder from './OfficerPlanBuilder.svelte';

  interface Props {
    battle: LiveBattle;
    orders: OfficerOrders;
    scenario: Scenario | null;
    /** Orders cannot be sent (battle over or no active commander). */
    disabled: boolean;
  }

  let { battle, orders, scenario, disabled }: Props = $props();

  const TABS: readonly { id: DockTab; label: string }[] = [
    { id: 'plan', label: 'Plan' },
    { id: 'events', label: 'Events' },
    { id: 'inspect', label: 'Inspect' },
  ];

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

  /** Event lines already shown in the Events tab, by key. */
  let seen = $state.raw<ReadonlySet<string>>(new Set());
  const eventKeys = $derived(
    battle.catalog && scenario
      ? officerLogLines(officer, battle.catalog, scenario).map((l) => l.key)
      : [],
  );
  const unread = $derived(
    orders.dockTab === 'events' ? 0 : eventKeys.filter((k) => !seen.has(k)).length,
  );
  $effect(() => {
    if (orders.dockTab === 'events') seen = new Set([...seen, ...eventKeys]);
  });
  $effect(() => {
    // A new battle starts with nothing read.
    if (phase === 'setup') seen = new Set();
  });

  const tabButtons: Partial<Record<DockTab, HTMLButtonElement>> = {};

  function onTabKey(event: KeyboardEvent, index: number) {
    const next = tabKeyTarget(event.key, index, TABS.length);
    if (next === null) return;
    event.preventDefault();
    orders.dockTab = TABS[next].id;
    tabButtons[TABS[next].id]?.focus();
  }
</script>

<aside class="dock dock-right sidebar" aria-label="Plans and reports">
  {#if phase === 'setup'}
    {#if scenario?.officerMode}<MissionBrief
        {scenario}
        faction={scenario.officerMode.playerFaction}
        onLocate={(point) => battle.battlefield?.centerOn(point)}
      />{/if}
    <div class="sidebar-head">
      <p class="eyebrow">COMMAND</p>
      <h2>How to command</h2>
      <p>
        Drag your squads to where they should start. In battle, click a squad or drag a box round
        several, then right-click where they should go. They line up side by side.
      </p>
      <p>
        Hold Shift to line up several orders, and let go to send them. Your officer is selected and
        sent the same way. For any other order, choose it, then click the place.
      </p>
    </div>
  {:else if battle.catalog && scenario}
    <div class="dock-tabs" role="tablist" aria-label="Plans and reports">
      {#each TABS as tab, i (tab.id)}
        <button
          bind:this={tabButtons[tab.id]}
          role="tab"
          id={`officer-tab-${tab.id}`}
          aria-selected={orders.dockTab === tab.id}
          aria-controls={`officer-panel-${tab.id}`}
          tabindex={orders.dockTab === tab.id ? 0 : -1}
          class:active={orders.dockTab === tab.id}
          data-testid={`dock-tab-${tab.id}`}
          onclick={() => (orders.dockTab = tab.id)}
          onkeydown={(e) => onTabKey(e, i)}
        >
          {tab.label}{#if tab.id === 'events' && unread > 0}<span
              class="unread-badge"
              aria-label={`${unread} unread`}
              data-testid="events-unread"
            >
              {unread}
            </span>{/if}
        </button>
      {/each}
    </div>
    <div
      class="dock-tab-panel"
      role="tabpanel"
      id={`officer-panel-${orders.dockTab}`}
      aria-labelledby={`officer-tab-${orders.dockTab}`}
    >
      {#if orders.dockTab === 'plan'}
        <section class="editor officer-card recipient-summary">
          <p class="eyebrow">ORDER RECIPIENT</p>
          <h3>
            {orders.planGroupId !== null
              ? groupLabel(scenario, orders.planGroupId)
              : orders.selectedTarget === 'officer'
                ? 'Officer only'
                : orders.selectedTarget === 'nearby'
                  ? 'Nearby soldiers'
                  : 'No recipient'}
          </h3>
          {#if orders.affected.size > 1 || orders.withOfficer}
            <p class="officer-meta">
              {orders.affected.size}
              {orders.affected.size === 1 ? 'group' : 'groups'} selected{orders.withOfficer
                ? ' · plus officer'
                : ''}
            </p>
          {/if}
          {#if orders.planRecording !== null || orders.planDraft.steps.length}
            <p class="plan-hint" data-testid="draft-status">
              Unsent draft · {orders.planDraft.steps.length}/{planCaps(officer).steps} steps
            </p>
          {/if}
        </section>
        <OfficerOrderStatus {scenario} {officer} tick={battle.snapshot?.tick ?? 0} />
        <OfficerPlanBuilder
          {scenario}
          caps={planCaps(officer)}
          capsNote={officer
            ? `Capacity set by your ${officer.commanderExperience} commander.`
            : null}
          recordHint="arm Move, Hold, Charge, Rally or Beaten Zone and click the map for each step."
          groupId={orders.planGroupId}
          {disabled}
          draft={orders.planDraft}
          recording={orders.planRecording}
          onDraftChange={(d) => orders.editPlan(d)}
          onRecordingChange={(slot) => orders.record(slot)}
          issues={orders.planRefusals}
          checking={orders.planChecking}
          recipients={orders.targetGroups.length}
          onSend={() => void orders.sendPlan()}
        />
      {:else if orders.dockTab === 'events'}
        <OfficerEventLog catalog={battle.catalog} {scenario} {officer} />
      {:else if orders.selectedGunId !== null}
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
          contactsWithheld={battle.snapshot?.unitSummary(selectedUnit.id)?.stateWithheld}
          reportAge={battle.snapshot?.unitSummary(selectedUnit.id)?.reportAge ?? null}
        />
      {:else}
        <p class="officer-empty" data-testid="inspect-empty">
          Click a soldier or gun on the map to inspect it (the Inspect tool picks any soldier you
          can see).
        </p>
      {/if}
    </div>
  {/if}
</aside>
