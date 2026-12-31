<script lang="ts">
  /**
   * Officer Mode's orders during a battle: `OfficerCommandPanel` on the screen's order drafting
   * (`OfficerOrders`) and map readouts. It also asks Rust, whenever the drafted plan or whoever would
   * send or get it changes, whether the plan would be accepted.
   */
  import type { Scenario } from '../../lib/types';
  import type { LiveBattle } from '../live-battle.svelte';
  import OfficerCommandPanel from './OfficerCommandPanel.svelte';
  import type { OfficerMapView } from './officer-map-view.svelte';
  import type { OfficerOrders } from './officer-orders.svelte';
  import SquadGroups from './SquadGroups.svelte';

  interface Props {
    battle: LiveBattle;
    orders: OfficerOrders;
    view: OfficerMapView;
    scenario: Scenario;
    /** Orders cannot be sent (battle over or no active commander). */
    disabled: boolean;
  }

  let { battle, orders, view, scenario, disabled }: Props = $props();

  /** Who is selected besides the recipient. */
  const alsoOrdering = $derived([
    ...orders.extraGroups.map((id) => scenario.groups.find((g) => g.id === id)?.name ?? `#${id}`),
    ...(orders.withOfficer ? ['your officer'] : []),
  ]);
  /** What Rust's plan check depends on besides the draft: the live commander and his capacity. */
  const planCheckKey = $derived.by(() => {
    const { officer } = battle;
    if (!officer) return '';
    return `${officer.activeCommanderId}:${officer.maxQueueSteps}:${officer.maxContingencies}`;
  });
  $effect(() => {
    void planCheckKey;
    void orders.planDraft;
    void orders.targetGroups;
    if (battle.live) void orders.checkPlan();
  });
</script>

{#if battle.catalog}
  <OfficerCommandPanel
    catalog={battle.catalog}
    {scenario}
    officer={battle.officer}
    groupCues={battle.snapshot?.groups ?? []}
    tick={battle.snapshot?.tick ?? 0}
    {disabled}
    armedTool={orders.armedTool}
    selectedTarget={orders.selectedTarget}
    {alsoOrdering}
    stripRows={view.stripRows}
    extraGroups={orders.extraGroups}
    affected={orders.affected}
    canArm={(tool) => orders.canArm(tool)}
    targeting={!orders.resting || orders.stack.length > 0}
    recording={orders.planRecording !== null}
    onCancel={() => orders.cancelTargeting()}
    onToggleSquad={(id) => orders.toggleSquad(id)}
    onCenterSquad={(id) => view.centerOnSquad(id)}
    moveRoute={orders.moveRoute}
    beatenRadius={orders.beatenRadius}
    followGroupId={orders.followGroupId}
    followDistance={orders.followDistance}
    onSelectTool={(tool) => orders.arm(tool)}
    onSelectTarget={(t) => orders.selectTarget(t)}
    onClearExtras={() => {
      orders.extraGroups = [];
      orders.withOfficer = false;
    }}
    onMoveRouteChange={(r) => (orders.moveRoute = r)}
    onBeatenRadiusChange={(r) => (orders.beatenRadius = r)}
    onFollowGroupChange={(g) => (orders.followGroupId = g)}
    onFollowDistanceChange={(d) => (orders.followDistance = d)}
    onIssueOrder={(order) => {
      orders.cancelTargeting();
      void orders.issue(order);
    }}
  >
    <SquadGroups {orders} {scenario} {disabled} />
  </OfficerCommandPanel>
{/if}
