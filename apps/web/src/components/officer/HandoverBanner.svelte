<script lang="ts">
  /**
   * Officer Mode notice over the map that command has just passed to another soldier. It clears
   * after a few seconds of battle and names only the newest change; the event log keeps a line for
   * every one (#318). Presentation only.
   */
  import { handoverNotice } from '../../lib/officer-events';
  import type { Scenario } from '../../lib/types';
  import type { LiveBattle } from '../live-battle.svelte';

  interface Props {
    battle: LiveBattle;
    scenario: Scenario | null;
  }

  let { battle, scenario }: Props = $props();

  const notice = $derived(
    battle.catalog && scenario
      ? handoverNotice(battle.officer, battle.catalog, scenario, battle.snapshot?.tick ?? 0)
      : null,
  );
</script>

{#if notice}
  <div class="handover-banner" role="status" data-testid="officer-handover-banner">{notice}</div>
{/if}
