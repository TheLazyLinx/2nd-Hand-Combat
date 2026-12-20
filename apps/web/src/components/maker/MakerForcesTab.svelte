<script lang="ts">
  /**
   * Map Maker inspector, Forces tab: the factions (colour, name, patrol direction, Doctrine), the
   * group tree, and lists of the soldiers, heavy MGs, patrol points and objectives. Picking an
   * entry selects it, which opens the Selected tab.
   */
  import { factionColorHex, factionName } from '../../lib/factions';
  import { formatDecimal } from '../../lib/format';
  import { gunsOf } from '../../lib/guns';
  import type { Catalog, PatrolDirection, Scenario } from '../../lib/types';
  import MakerGroupsPanel from './MakerGroupsPanel.svelte';

  interface Props {
    catalog: Catalog;
    scenario: Scenario;
    selectedGroupId: number | null;
    selectedFactionId: number | null;
    selectedObjectiveId: number | null;
    onRecolorFaction: (id: number, hex: string) => void;
    onRenameFaction: (id: number, input: HTMLInputElement) => void;
    onPatrolDirection: (id: number, direction: PatrolDirection) => void;
    onSelectFactionDoctrine: (id: number) => void;
    onRemoveFaction: (id: number) => void;
    onAddFaction: () => void;
    onAddGroup: (factionId: number) => void;
    onSelectGroup: (groupId: number) => void;
    onSelectObjective: (id: number) => void;
    onSelectUnit: (unitId: number) => void;
    onSelectGun: (gunId: number) => void;
    onSelectPatrol: (index: number) => void;
  }

  let {
    catalog,
    scenario,
    selectedGroupId,
    selectedFactionId,
    selectedObjectiveId,
    onRecolorFaction,
    onRenameFaction,
    onPatrolDirection,
    onSelectFactionDoctrine,
    onRemoveFaction,
    onAddFaction,
    onAddGroup,
    onSelectGroup,
    onSelectObjective,
    onSelectUnit,
    onSelectGun,
    onSelectPatrol,
  }: Props = $props();

  const gunName = (definitionId: string) =>
    catalog.emplacedWeapons.find((d) => d.id === definitionId)?.name ?? definitionId;
</script>

<section aria-label="Factions">
  <h3 class="dock-eyebrow">Factions</h3>
  {#each scenario.factions as side (side.id)}<div
      class="faction-row"
      data-testid={`editor-faction-${side.id}`}
    >
      <input
        aria-label={`Faction ${side.name} color`}
        type="color"
        value={factionColorHex(side.color)}
        onchange={(e) => onRecolorFaction(side.id, e.currentTarget.value)}
      /><input
        aria-label={`Faction ${side.id} name`}
        maxlength="64"
        value={side.name}
        onchange={(e) => onRenameFaction(side.id, e.currentTarget)}
      /><select
        aria-label={`Faction ${side.name} patrol direction`}
        value={side.patrolDirection}
        onchange={(e) => onPatrolDirection(side.id, e.currentTarget.value as PatrolDirection)}
      >
        <option value="forward">Forward</option><option value="reverse">Reverse</option>
      </select><button
        class:active={selectedFactionId === side.id}
        data-testid={`edit-faction-doctrine-${side.id}`}
        onclick={() => onSelectFactionDoctrine(side.id)}
      >
        Doctrine
      </button><button
        disabled={scenario.factions.length <= 2}
        onclick={() => onRemoveFaction(side.id)}
      >
        Remove
      </button>
    </div>{/each}
  <button onclick={onAddFaction}>Add faction</button>
</section>
<MakerGroupsPanel {scenario} {selectedGroupId} {onAddGroup} {onSelectGroup} />
<section class="entity-lists" aria-label="Placed entities">
  <h3 class="dock-eyebrow">Soldiers ({scenario.units.length})</h3>
  <div class="entity-list">
    {#each scenario.units as unit (unit.id)}<button onclick={() => onSelectUnit(unit.id)}>
        #{unit.id}
        {factionName(scenario.factions, unit.faction)}
      </button>{/each}
  </div>
  <h3 class="dock-eyebrow">Crewed guns ({gunsOf(scenario).length})</h3>
  <div class="entity-list">
    {#each gunsOf(scenario) as gun (gun.id)}<button
        data-testid={`sidebar-gun-${gun.id}`}
        onclick={() => onSelectGun(gun.id)}
      >
        #{gun.id}
        {gunName(gun.definitionId)}
      </button>{/each}
  </div>
  <h3 class="dock-eyebrow">Patrol ({scenario.map.patrol.length})</h3>
  <div class="entity-list">
    {#each scenario.map.patrol as point, index (index)}<button
        onclick={() => onSelectPatrol(index)}
      >
        Point {index + 1}: {formatDecimal(point.x, 1)}, {formatDecimal(point.y, 1)}
      </button>{/each}
  </div>
  <h3 class="dock-eyebrow">Objectives ({(scenario.objectiveZones ?? []).length})</h3>
  <div class="entity-list">
    {#each scenario.objectiveZones ?? [] as zone (zone.id)}<button
        class:active={selectedObjectiveId === zone.id}
        data-testid={`sidebar-objective-${zone.id}`}
        onclick={() => onSelectObjective(zone.id)}
      >
        #{zone.id}
        {zone.name} ({formatDecimal(zone.holdSeconds, 1)}s)
      </button>{/each}
  </div>
</section>
