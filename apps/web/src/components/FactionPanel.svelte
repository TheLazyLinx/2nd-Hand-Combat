<script lang="ts">
  /**
   * Per-faction roster: soldiers grouped under their squads (unassigned soldiers last), each with
   * live behavior/HP status. A soldier click selects him, Shift/Ctrl-click adds or removes him; a
   * squad header selects the whole squad; during a battle it shows the squad's fit soldiers and
   * state (Steady, Shaken, Pinned, Broken). The faction's heavy MGs follow (in setup its
   * placements, in battle the guns the frame shows it holding), each naming its crew squad; a
   * click selects the gun. Presentation only.
   */
  import type { PointerModifiers } from '../lib/battlefield';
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
  const guns: { id: number; definitionId: string; assignedGroup?: number | null }[] = $derived(
    !onSelectGun
      ? []
      : snapshot
        ? snapshot.emplacedWeapons.filter((m) => m.faction === faction.id)
        : (scenario ? gunsOf(scenario) : []).filter((m) => m.initialFaction === faction.id),
  );
  const modifiers = (e: MouseEvent): PointerModifiers => ({
    additive: e.shiftKey || e.ctrlKey || e.metaKey,
  });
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
      {roster.length} / {catalog?.maxPerFaction ?? '—'}
    </span>
  </div>
  {#each squads as { group, depth, members } (group.id)}
    <div class="roster-squad" style={`margin-left:${depth * 10}px`}>
      <button
        class="squad-head"
        data-testid={`roster-squad-${group.id}`}
        disabled={busy || members.length === 0}
        onclick={(e) => onSelectSquad(group.id, modifiers(e))}
      >
        <strong>{group.name}</strong>{#if snapshot && !editable}{@const status = squadStatus(
            snapshot,
            members.map((u) => u.id),
          )}<small class={`squad-status ${status.tone}`} data-testid={`squad-status-${group.id}`}>
            {status.tone === 'unknown' ? '' : `${status.fit}/${status.total} · `}{status.label}
          </small>{:else}<small>{members.length}</small>{/if}
      </button>
      {#each members as unit (unit.id)}{@render soldier(unit)}{/each}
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
      <p class="squad-head muted">Heavy MGs</p>
      {#each guns as gun (gun.id)}
        {@const def = catalog?.emplacedWeapons.find((d) => d.id === gun.definitionId)}
        {@const crew = scenario?.groups.find((g) => g.id === gun.assignedGroup)}
        <button
          class:active={selectedGun === gun.id}
          class="roster-gun"
          data-testid={`roster-gun-${gun.id}`}
          disabled={busy}
          onclick={() => onSelectGun?.(gun.id)}
        >
          <span class="unit-icon"><Icon name="mg" size={14} /></span>
          <span>
            <strong>{def?.name ?? gun.definitionId}</strong><small>
              {crew ? `Crew: ${crew.name}` : 'Crew: any soldier who reaches it'}
            </small>
          </span>
        </button>
      {/each}
    </div>
  {/if}
</section>
