<script lang="ts">
  /**
   * Officer Mode order status: orders still in transit (recipient, payload, transport, ETA) and
   * each squad's active order as the commander gave it or last saw or heard of it, with its age
   * (Commander-POV `OfficerSnapshot`). Display only.
   */
  import { formatDecimal } from '../../lib/format';
  import { secondsUntil } from '../../lib/officer-events';
  import { groupLabel as nameOfGroup, payloadLabel as describePayload } from '../../lib/order-plan';
  import { reportAgeSeconds, reportAgeText } from '../../lib/report-age';
  import type { OfficerSnapshot, OrderPayload, OrderTarget, Scenario } from '../../lib/types';

  interface Props {
    scenario: Scenario;
    officer: OfficerSnapshot | null;
    tick: number;
  }

  let { scenario, officer, tick }: Props = $props();

  const groupLabel = (groupId: number) => nameOfGroup(scenario, groupId);
  const payloadLabel = (payload: OrderPayload) => describePayload(scenario, payload);
  const etaSeconds = (deliverTick: number) => secondsUntil(deliverTick, tick);

  function targetLabel(target: OrderTarget): string {
    if (target.kind === 'commanderSelf') return 'Commander';
    if (target.kind === 'group') return groupLabel(target.groupId);
    return `Nearby (${formatDecimal(target.radiusM, 1)} m)`;
  }
</script>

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
        {@const age = reportAgeSeconds(active.knownTick, tick)}
        <li>
          <strong>{groupLabel(active.groupId)}</strong>
          <span>
            {active.maneuver ? payloadLabel(active.maneuver) : 'Autonomous'}
            {active.beatenZone
              ? ` + Beaten Zone (${formatDecimal(active.beatenZoneRadius ?? 8, 1)} m)`
              : ''}
          </span>
          {#if age !== null && age >= 1}<small>Last known {reportAgeText(age)}</small>{/if}
        </li>
      {/each}
    </ul>
  {/if}
</section>
