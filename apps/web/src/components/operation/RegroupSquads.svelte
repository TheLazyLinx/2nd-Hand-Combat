<script lang="ts">
  /**
   * Right dock in the break: a card for each squad that can fight on, so that two can be compared
   * (leader, men ready of those who started, how they hold up, who is missing and why, and what the
   * losses still weigh), with its post and doctrine for the second battle and its men one by one.
   * Reinforcements stand apart, and squads with nobody left are listed last. Presentation only.
   */
  import { groupEffectiveDoctrine, resolveFactionDoctrineLocal } from '../../lib/doctrine';
  import { unitDefinition } from '../../lib/factions';
  import {
    areasHolding,
    readySquads,
    spentSquads,
    type Posts,
    type ReadySquad,
  } from '../../lib/regroup';
  import {
    counted,
    FATE_LABELS,
    lossesWords,
    missingMen,
    nerve,
    taskWords,
  } from '../../lib/regroup-words';
  import type {
    Catalog,
    Deployment,
    OperationSetup,
    RegroupReport,
    Scenario,
  } from '../../lib/types';
  import PostSelect from './PostSelect.svelte';

  interface Props {
    catalog: Catalog;
    setup: OperationSetup;
    report: RegroupReport;
    /** The men as posted; `null` when there is no second battle. */
    deployment: Deployment | null;
    /** The second battle as the player may see it; `null` when there is none. */
    preview: Scenario | null;
    posts: Posts;
    selected: number | null;
    busy: boolean;
    canPost: (groupId: number, area: number | null) => boolean;
    onPost: (groupId: number, area: number | null) => void;
    onSelect: (groupId: number) => void;
    /** Whose doctrine is open, and the button that opens it: a squad's, or the side's with `null`. */
    doctrineOpen: (groupId: number | null) => boolean;
    onDoctrine: (groupId: number | null) => void;
  }

  let {
    catalog,
    setup,
    report,
    deployment,
    preview,
    posts,
    selected,
    busy,
    canPost,
    onPost,
    onSelect,
    doctrineOpen,
    onDoctrine,
  }: Props = $props();

  const squads = $derived(deployment ? readySquads(report, deployment) : { fought: [], fresh: [] });
  const spent = $derived(spentSquads(report));
  const nameOf = (id: number | null) =>
    setup.first.groups.find((g) => g.id === id)?.name ?? 'Men in no squad';

  function man(id: number, definitionId: string) {
    return `${unitDefinition(catalog, definitionId).name} #${id}`;
  }
  function leader({ tally, group, men }: ReadySquad): string | null {
    const id = tally ? tally.leader : group.leader;
    const found = men.find((u) => u.id === id);
    return found ? man(found.id, found.definitionId) : null;
  }
  const originalPost = (squad: ReadySquad) => {
    const ids = new Set(squad.men.map((u) => u.id));
    const men = report.deployment?.units.filter((u) => ids.has(u.id)) ?? [];
    return areasHolding(report.deploymentAreas, men).join(' and ');
  };
  const side = $derived(preview?.factions.find((f) => f.id === report.faction));
  const sideTask = $derived(
    side ? taskWords(resolveFactionDoctrineLocal(side, catalog.defaultDoctrine).effective) : '',
  );
  const task = (groupId: number) =>
    preview
      ? taskWords(groupEffectiveDoctrine(null, preview, groupId, catalog.defaultDoctrine).effective)
      : '';
</script>

{#snippet doctrineButton(groupId: number | null, label: string)}
  <button
    class="doctrine"
    data-testid={`doctrine-${groupId ?? 'side'}`}
    aria-label={label}
    aria-pressed={doctrineOpen(groupId)}
    disabled={busy}
    onclick={() => onDoctrine(groupId)}
  >
    {groupId === null ? label : 'Doctrine'}
  </button>
{/snippet}

{#snippet men(groupId: number | null)}
  {@const roll = report.men.filter((m) => m.group === groupId)}
  {#if roll.length > 0}
    <details data-testid={`roll-${groupId}`}>
      <summary>Every man and his rounds</summary>
      <ul class="roll">
        {#each roll as m (m.id)}
          <li data-testid={`man-${m.id}`}>
            <span>{man(m.id, m.definitionId)}{m.led === null ? '' : ' (led the squad)'}</span>
            <span>
              {m.fate !== 'fit'
                ? FATE_LABELS[m.fate]
                : `${m.walkingWounded ? 'Lightly wounded, ' : ''}${counted(m.rounds, 'round')}`}
            </span>
          </li>
        {/each}
      </ul>
    </details>
  {/if}
{/snippet}

{#snippet card(squad: ReadySquad)}
  {@const { group, tally } = squad}
  {@const low = report.men.filter((m) => m.group === group.id && m.fate === 'fit' && m.lowOnRounds)}
  <article class:selected={selected === group.id} data-testid={`squad-${group.id}`}>
    <button class="name" aria-pressed={selected === group.id} onclick={() => onSelect(group.id)}>
      <strong>{group.name}</strong><small>
        {tally
          ? `${tally.fit} of ${tally.started} ready`
          : `${counted(squad.men.length, 'man', 'men')}, fresh`}
      </small>
    </button>
    {#if leader(squad)}<p>Leader: {leader(squad)}</p>{/if}
    {#if tally}
      {@const morale = nerve(tally)}
      <p data-testid={`nerve-${group.id}`}>
        When it ended: Steady {morale.steady} · Wary {morale.wary} · Shaken {morale.shaken}
      </p>
      {#if tally.fitWounded > 0}<p data-testid={`wounded-${group.id}`}>
          {tally.fitWounded} of the {tally.fit} ready {tally.fitWounded === 1 ? 'is' : 'are'} lightly
          wounded.
        </p>{/if}
      <p data-testid={`missing-${group.id}`}>
        {missingMen(tally)
          .map(({ label, count }) => `${label} ${count}`)
          .join(' · ') || 'Nobody is missing.'}
      </p>
      <p data-testid={`losses-${group.id}`}>{lossesWords(tally, report.lossesWeigh)}</p>
      {#if low.length > 0}<p class="warning" data-testid={`low-rounds-${group.id}`}>
          Low on rounds: {low.map((m) => `#${m.id} (${m.rounds})`).join(', ')}
        </p>{/if}
    {/if}
    {#if task(group.id) !== sideTask}<p data-testid={`task-${group.id}`}>
        Its men {task(group.id)}.
      </p>{/if}
    <PostSelect
      {group}
      areas={report.deploymentAreas}
      post={posts[group.id]}
      planned={originalPost(squad)}
      {busy}
      {canPost}
      {onPost}
    />
    {@render doctrineButton(group.id, `Doctrine of ${group.name}`)}
    {@render men(group.id)}
  </article>
{/snippet}

<div class="squads" data-testid="regroup-squads">
  {#if side}
    <p data-testid="task-side">In the second battle your men {sideTask}.</p>
    {@render doctrineButton(null, 'Doctrine of your side')}
  {/if}
  {#if squads.fought.length > 0}
    <h2>Squads that fought</h2>
    <p class="note">The break calms the men, as far as their squad's losses let them.</p>
    {#each squads.fought as squad (squad.group.id)}{@render card(squad)}{/each}
  {/if}
  {#if squads.fresh.length > 0}
    <h2>Reinforcements</h2>
    {#each squads.fresh as squad (squad.group.id)}{@render card(squad)}{/each}
  {/if}
  {#if spent.length > 0}
    <h2>{report.deployment ? 'Nobody left' : 'What is left of your squads'}</h2>
    {#each spent as tally (tally.group)}
      <article data-testid={`spent-${tally.group}`}>
        <strong>{nameOf(tally.group)}</strong>
        <p>
          {[
            `${tally.fit} of ${tally.started} ready`,
            ...missingMen(tally).map(({ label, count }) => `${label} ${count}`),
          ].join(' · ')}
        </p>
        {@render men(tally.group)}
      </article>
    {/each}
  {/if}
</div>

<style>
  .squads {
    padding: 14px 16px;
    font-size: 12px;
    line-height: 1.45;
  }
  h2 {
    margin: 0 0 6px;
    font-size: 18px;
  }
  article + h2 {
    margin-top: 18px;
  }
  article {
    margin-top: 8px;
    padding: 8px 10px;
    border: 1px solid var(--line);
    border-left: 3px solid var(--line-strong);
  }
  article.selected {
    border-left-color: var(--accent);
    background: #fbf8ef;
  }
  p {
    margin: 4px 0;
  }
  .note {
    color: var(--ink-muted);
  }
  .name {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    width: 100%;
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    text-align: left;
    font-size: 13px;
  }
  .warning {
    color: var(--danger);
    font-weight: 700;
  }
  .doctrine {
    margin-bottom: 8px;
    padding: 2px 8px;
    font-size: 11px;
  }
  .doctrine[aria-pressed='true'] {
    border-color: var(--accent);
  }
  .roll {
    margin: 4px 0 0;
    padding: 0;
    list-style: none;
    font-size: 11px;
  }
  .roll li {
    display: flex;
    justify-content: space-between;
    gap: 8px;
  }
</style>
