<script lang="ts">
  /**
   * Per-faction roster: soldiers grouped under their squads (unassigned soldiers last), each with
   * live behavior/HP status. A soldier click selects him, Shift/Ctrl-click adds or removes him; a
   * squad header selects the whole squad; during a battle it shows the squad's fit soldiers and
   * state (Steady, Wary, Shaken, Pinned, Broken). The faction's heavy MGs follow (in setup its
   * placements, in battle the guns the frame shows it holding), each naming its crew squad; a
   * click selects the gun. Presentation only.
   *
   * Each squad's chevron shows or hides its soldier rows (the header itself still selects). A
   * faction larger than `AUTO_COLLAPSE_UNIT_THRESHOLD` starts a live battle collapsed, except a
   * squad holding the inspected soldier; selecting a single soldier (e.g. on the map) opens his
   * squad. A double-click on a soldier, squad header or gun asks the screen to centre the camera.
   * While editable, the header's Doctrine button opens the faction's doctrine.
   */
  import { untrack } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import type { PointerModifiers } from '../lib/battlefield';
  import { AUTO_COLLAPSE_UNIT_THRESHOLD, type RosterTarget } from '../lib/roster-focus';
  import Icon from './Icon.svelte';
  import type { CompactSnapshotView } from '../lib/compact-snapshot';
  import { orderedGroupsForFaction } from '../lib/doctrine';
  import { behaviorLabel, factionColorHex, unitDefinition } from '../lib/factions';
  import { formatHp, formatWhole } from '../lib/format';
  import { gunsOf } from '../lib/guns';
  import { squadStatus } from '../lib/squad-status';
  import type { Catalog, FactionDefinition, Scenario, UnitPlacement } from '../lib/types';

  interface Props {
    faction: FactionDefinition;
    side: number;
    scenario: Scenario | null;
    snapshot: CompactSnapshotView | null;
    catalog: Catalog | null;
    selection: readonly number[];
    editable: boolean;
    busy: boolean;
    onSelect: (id: number, modifiers: PointerModifiers) => void;
    onSelectSquad: (groupId: number, modifiers: PointerModifiers) => void;
    /** The selected gun, and its selection; guns are listed only when given. */
    selectedGun?: number | null;
    onSelectGun?: (id: number) => void;
    /** Centre the camera on a double-clicked row; rows are not centred when omitted. */
    onCenter?: (target: RosterTarget) => void;
    /** Opens the faction's doctrine; the header offers it only while `editable`. */
    onEditDoctrine?: () => void;
    /** Whether the faction's doctrine is the one open. */
    doctrineOpen?: boolean;
  }

  let {
    faction,
    side,
    scenario,
    snapshot,
    catalog,
    selection,
    editable,
    busy,
    onSelect,
    onSelectSquad,
    selectedGun = null,
    onSelectGun,
    onCenter,
    onEditDoctrine,
    doctrineOpen = false,
  }: Props = $props();

  const roster = $derived(scenario?.units.filter((u) => u.faction === faction.id) ?? []);
  const squads = $derived(
    scenario
      ? orderedGroupsForFaction(scenario.groups, faction.id).map(({ group, depth }) => ({
          group,
          depth,
          members: roster.filter((u) => u.group === group.id),
        }))
      : [],
  );
  const unassigned = $derived(roster.filter((u) => u.group === undefined));
  /** Setup placements, or during a battle the guns the frame shows this faction holding. */
  const guns: {
    id: number;
    definitionId: string;
    assignedGroup?: number | null;
    destroyed?: boolean;
  }[] = $derived(
    !onSelectGun
      ? []
      : snapshot
        ? snapshot.emplacedWeapons.filter((m) => m.faction === faction.id)
        : (scenario ? gunsOf(scenario) : []).filter((m) => m.initialFaction === faction.id),
  );
  const modifiers = (e: MouseEvent): PointerModifiers => ({
    additive: e.shiftKey || e.ctrlKey || e.metaKey,
  });

  /** Squads whose soldier rows are hidden. */
  const collapsed = new SvelteSet<number>();
  const live = $derived(snapshot !== null && !editable);
  const anyOpen = $derived(
    squads.some(({ group, members }) => members.length > 0 && !collapsed.has(group.id)),
  );
  const groupsOf = (ids: readonly number[]) =>
    new Set(roster.filter((u) => ids.includes(u.id)).map((u) => u.group));

  // A large faction starts each live battle collapsed; back in setup every squad is open again.
  let wasLive = false;
  $effect(() => {
    const now = live;
    untrack(() => {
      if (now === wasLive) return;
      wasLive = now;
      collapsed.clear();
      if (!now || roster.length <= AUTO_COLLAPSE_UNIT_THRESHOLD) return;
      const keep = groupsOf(selection);
      for (const { group } of squads) if (!keep.has(group.id)) collapsed.add(group.id);
    });
  });

  // Selecting one soldier (on the map or in the roster) opens his squad so his row stays visible.
  $effect(() => {
    const ids = selection;
    untrack(() => {
      if (ids.length !== 1) return;
      const [group] = groupsOf(ids);
      if (group !== undefined) collapsed.delete(group);
    });
  });

  function toggle(groupId: number) {
    if (!collapsed.delete(groupId)) collapsed.add(groupId);
  }

  function toggleAll() {
    const close = anyOpen;
    collapsed.clear();
    if (close) for (const { group } of squads) collapsed.add(group.id);
  }
</script>

{#snippet soldier(unit: UnitPlacement)}
  {@const unitDef = catalog ? unitDefinition(catalog, unit.definitionId) : null}
  {@const live = snapshot?.unitSummary(unit.id) ?? null}
  {@const leads = scenario?.groups.some((g) => g.id === unit.group && g.leader === unit.id)}
  <button
    class:active={selection.includes(unit.id)}
    class="roster-unit"
    disabled={busy || (!editable && !live)}
    onclick={(e) => onSelect(unit.id, modifiers(e))}
    ondblclick={() => onCenter?.({ kind: 'unit', id: unit.id })}
  >
    <span class="unit-icon"><Icon name={leads ? 'leader' : 'soldier'} size={14} /></span>
    <span>
      <strong>{unitDef?.name ?? unit.definitionId} #{unit.id}</strong><small>
        {live
          ? behaviorLabel(live.behavior)
          : !editable
            ? 'Not spotted'
            : leads
              ? 'Squad leader'
              : 'Ready for deployment'}
      </small>
    </span>
    <span class="unit-hp">
      {live
        ? live.hp === null
          ? ''
          : `${formatHp(live.hp)} HP`
        : !editable
          ? '—'
          : unitDef
            ? `${formatWhole(unitDef.maxHp)} HP`
            : '—'}
    </span>
  </button>
{/snippet}

<section class="faction" data-testid={`faction-${faction.id}`}>
  <div class="faction-title">
    <div>
      <i class="dot" style={`background:${factionColorHex(faction.color)}`}></i><strong>
        {faction.name}
      </strong><small>FACTION {String(side + 1).padStart(2, '0')}</small>
    </div>
    <span>
      {#if editable && onEditDoctrine}<button
          class="toggle-all"
          class:active={doctrineOpen}
          data-testid={`faction-doctrine-button-${faction.id}`}
          aria-pressed={doctrineOpen}
          disabled={busy}
          onclick={onEditDoctrine}
        >
          Doctrine
        </button>{/if}
      {#if squads.length > 0}<button
          class="toggle-all"
          data-testid={`roster-toggle-all-${faction.id}`}
          onclick={toggleAll}
        >
          {anyOpen ? 'Collapse all' : 'Expand all'}
        </button>{/if}
      {roster.length} / {catalog?.maxPerFaction ?? '—'}
    </span>
  </div>
  {#each squads as { group, depth, members } (group.id)}
    {@const open = !collapsed.has(group.id)}
    <div class="roster-squad" style={`margin-left:${depth * 10}px`}>
      <div class="squad-row">
        <button
          class="squad-chevron"
          class:closed={!open}
          data-testid={`roster-squad-toggle-${group.id}`}
          aria-expanded={open}
          aria-controls={`roster-squad-rows-${group.id}`}
          aria-label={`${open ? 'Hide' : 'Show'} the soldiers of ${group.name}`}
          disabled={members.length === 0}
          onclick={() => toggle(group.id)}
        >
          <Icon name="chevron" size={12} />
        </button><button
          class="squad-head"
          data-testid={`roster-squad-${group.id}`}
          disabled={busy || members.length === 0}
          onclick={(e) => onSelectSquad(group.id, modifiers(e))}
          ondblclick={() => onCenter?.({ kind: 'squad', groupId: group.id })}
        >
          <strong>{group.name}</strong>{#if snapshot && !editable}{@const status = squadStatus(
              snapshot,
              members.map((u) => u.id),
            )}<small class={`squad-status ${status.tone}`} data-testid={`squad-status-${group.id}`}>
              {status.tone === 'unknown' ? '' : `${status.fit}/${status.total} · `}{status.label}
            </small>{:else}<small>{members.length}</small>{/if}
        </button>
      </div>
      <div id={`roster-squad-rows-${group.id}`}>
        {#if open}{#each members as unit (unit.id)}{@render soldier(unit)}{/each}{/if}
      </div>
    </div>
  {/each}
  {#if unassigned.length > 0}
    <div class="roster-squad unassigned">
      {#if squads.length > 0}<p class="squad-head muted">Unassigned</p>{/if}
      {#each unassigned as unit (unit.id)}{@render soldier(unit)}{/each}
    </div>
  {/if}
  {#if guns.length > 0}
    <div class="roster-squad">
      <p class="squad-head muted">Crewed guns</p>
      {#each guns as gun (gun.id)}
        {@const def = catalog?.emplacedWeapons.find((d) => d.id === gun.definitionId)}
        {@const crew = scenario?.groups.find((g) => g.id === gun.assignedGroup)}
        <button
          class:active={selectedGun === gun.id}
          class="roster-gun"
          data-testid={`roster-gun-${gun.id}`}
          disabled={busy}
          onclick={() => onSelectGun?.(gun.id)}
          ondblclick={() => onCenter?.({ kind: 'gun', id: gun.id })}
        >
          <span class="unit-icon"><Icon name="mg" size={14} /></span>
          <span>
            <strong>{def?.name ?? gun.definitionId}</strong><small>
              {gun.destroyed
                ? `Destroyed${crew ? ` · ${crew.name}` : ''}`
                : crew
                  ? `Crew: ${crew.name}`
                  : 'Crew: any soldier who reaches it'}
            </small>
          </span>
        </button>
      {/each}
    </div>
  {/if}
</section>

<style>
  .squad-row {
    display: flex;
  }
  .squad-row .squad-head {
    flex: 1;
    min-width: 0;
  }
  .squad-chevron {
    flex: none;
    width: 22px;
    padding: 0;
    border: 0;
    background: #e2e3d4;
    color: #394134;
  }
  .squad-chevron :global(svg) {
    transition: transform 0.12s;
  }
  .squad-chevron.closed :global(svg) {
    transform: rotate(-90deg);
  }
  .toggle-all {
    margin-right: 8px;
    padding: 2px 6px;
    font-size: 10px;
  }
  @media (prefers-reduced-motion: reduce) {
    .squad-chevron :global(svg) {
      transition: none;
    }
  }
</style>
