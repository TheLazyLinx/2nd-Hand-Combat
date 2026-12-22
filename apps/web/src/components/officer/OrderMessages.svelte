<script lang="ts">
  /**
   * Officer Mode messages under the map: the last order sent, why an order was refused, and the
   * battle's own error. Presentation only.
   */
  import type { LiveBattle } from '../live-battle.svelte';

  interface Props {
    battle: LiveBattle;
  }

  let { battle }: Props = $props();
</script>

{#if battle.orderNotice}<p class="order-notice" data-testid="officer-order-notice">
    {battle.orderNotice}
  </p>{/if}
{#if battle.orderError}<p class="error" role="alert" data-testid="officer-order-error">
    {battle.orderError}
  </p>{/if}
{#if battle.error}<p class="error" role="alert">{battle.error}</p>{/if}
