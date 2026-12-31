<script lang="ts">
  /**
   * Officer Mode messages over the foot of the map: the last order sent, why an order was refused,
   * and the battle's own error. They lie over the map rather than below it, so the map keeps its
   * size and scale when one comes or goes: a drag or click is never aimed at a map that is about
   * to shift. Presentation only.
   */
  import type { LiveBattle } from '../live-battle.svelte';

  interface Props {
    battle: LiveBattle;
  }

  let { battle }: Props = $props();
</script>

<div class="order-messages">
  <div class="order-messages-stack">
    {#if battle.orderNotice}<p class="order-notice" data-testid="officer-order-notice">
        {battle.orderNotice}
      </p>{/if}
    {#if battle.orderError}<p class="error" role="alert" data-testid="officer-order-error">
        {battle.orderError}
      </p>{/if}
    {#if battle.error}<p class="error" role="alert">{battle.error}</p>{/if}
  </div>
</div>
