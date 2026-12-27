<script lang="ts">
  /**
   * What the second battle's after-action report adds for two linked battles: how both ended, the
   * squad leaders lost in each, and the men and rounds the first handed on. Presentation only.
   */
  import { reasonLabel } from '../../lib/after-action';
  import type { CompactSnapshotView } from '../../lib/compact-snapshot';
  import { factionName } from '../../lib/factions';
  import { formatDuration } from '../../lib/format';
  import {
    fitMen,
    leadersLostInFirst,
    leadersLostInSecond,
    type LostLeader,
  } from '../../lib/regroup';
  import { counted } from '../../lib/regroup-words';
  import type { BattleResult, OperationSetup, RegroupReport } from '../../lib/types';

  interface Props {
    setup: OperationSetup;
    report: RegroupReport;
    result: BattleResult;
    /** The second battle's last frame; `null` when the viewer does not see the player's men. */
    frame: CompactSnapshotView | null;
  }

  let { setup, report, result, frame }: Props = $props();

  const handedOn = $derived(fitMen(report));
  const rounds = $derived(handedOn.reduce((sum, man) => sum + man.rounds, 0));

  function outcome({ winner, reason, elapsed, ...rest }: BattleResult): string {
    const who = winner === null ? 'Draw' : `${factionName(setup.first.factions, winner)} won`;
    return `${who}. ${reasonLabel({ winner, reason, elapsed, ...rest })} after ${formatDuration(elapsed)}.`;
  }
  function leaders(lost: LostLeader[]): string {
    const groups = [...setup.first.groups, ...setup.second.groups];
    const named = lost.map(
      ({ id, groupId }) => `#${id} (${groups.find((g) => g.id === groupId)?.name ?? 'no squad'})`,
    );
    return named.join(', ') || 'none';
  }
</script>

<section class="operation" data-testid="operation-summary">
  <h3>Both battles</h3>
  <dl>
    <dt>First battle</dt>
    <dd data-testid="summary-first">{outcome(report.result)}</dd>
    <dt>Second battle</dt>
    <dd data-testid="summary-second">{outcome(result)}</dd>
    <dt>Carried forward</dt>
    <dd data-testid="summary-carried">
      {counted(handedOn.length, 'man', 'men')} of {report.men.length}, with {counted(
        rounds,
        'round',
      )} between them
    </dd>
    <dt>Squad leaders lost</dt>
    <dd data-testid="summary-leaders">
      First battle: {leaders(leadersLostInFirst(report))}. Second battle: {frame
        ? leaders(leadersLostInSecond(report, frame))
        : 'not known to this viewer'}.
    </dd>
  </dl>
  <p>A restart plays the same operation from the briefing, on seed {setup.first.seed}.</p>
</section>

<style>
  .operation {
    margin-top: 12px;
    padding-top: 12px;
    border-top: 1px solid var(--line);
    font-size: 12px;
  }
  h3 {
    margin: 0 0 6px;
    font-size: 11px;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--ink-muted);
  }
  dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 4px 14px;
    margin: 0;
  }
  dt {
    font-weight: 700;
  }
  dd {
    margin: 0;
  }
</style>
