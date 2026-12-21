<script lang="ts">
  /**
   * Map Maker heavy MG properties (schema v7, ADR 0022): weapon, position, facing, initial state
   * (packed or emplaced), whether its sector is ranged in (schema v8, ADR 0026 §4a; set with the
   * state, true when emplaced, and editable after), ammunition, holding faction and assigned
   * squad, plus delete. Another weapon comes with its own starting
   * ammunition. Edits the draft through `onEdit`; Rust validates bounds, references and values.
   */
  import { orderedGroupsForFaction } from '../../lib/doctrine';
  import { startingAmmo } from '../../lib/editor-entities';
  import { formatDecimal } from '../../lib/format';
  import type { Catalog, EmplacedWeaponPlacement, MountStateKind, Scenario } from '../../lib/types';

  interface Props {
    catalog: Catalog;
    scenario: Scenario;
    mount: EmplacedWeaponPlacement;
    onEdit: (change: (scenario: Scenario) => void) => void;
    onMove: (axis: 'x' | 'y', input: HTMLInputElement) => void;
    onRemove: () => void;
  }

  let { catalog, scenario, mount, onEdit, onMove, onRemove }: Props = $props();

  const definition = $derived(catalog.emplacedWeapons.find((d) => d.id === mount.definitionId));
  const squads = $derived(
    mount.initialFaction === undefined
      ? []
      : orderedGroupsForFaction(scenario.groups, mount.initialFaction),
  );
  const facingDeg = $derived(Math.round(((mount.facingRad * 180) / Math.PI + 360) % 360));

  function update(change: (m: EmplacedWeaponPlacement) => void) {
    const id = mount.id;
    onEdit((s) => {
      const target = (s.emplacedWeapons ?? []).find((m) => m.id === id);
      if (target) change(target);
    });
  }

  function setFaction(value: string) {
    update((m) => {
      if (value === '') delete m.initialFaction;
      else m.initialFaction = Number(value);
      const group = scenario.groups.find((g) => g.id === m.assignedGroup);
      if (group && group.faction !== m.initialFaction) delete m.assignedGroup;
    });
  }
</script>

<div class="controls" data-testid="selected-emplaced-controls">
  <strong>Crewed gun #{mount.id}</strong>
  <label>
    Weapon <select
      aria-label="Emplaced weapon"
      data-testid="emplaced-definition"
      value={mount.definitionId}
      onchange={(e) => {
        const id = e.currentTarget.value;
        update((m) => {
          m.definitionId = id;
          m.ammoRounds = startingAmmo(catalog, id);
        });
      }}
    >
      {#each catalog.emplacedWeapons as def (def.id)}
        <option value={def.id}>{def.name} ({def.mountName})</option>
      {/each}
    </select>
  </label>
  <label>
    X <input
      aria-label="Emplaced X"
      type="number"
      step="0.5"
      value={mount.position.x}
      onchange={(e) => onMove('x', e.currentTarget)}
    />
  </label>
  <label>
    Y <input
      aria-label="Emplaced Y"
      type="number"
      step="0.5"
      value={mount.position.y}
      onchange={(e) => onMove('y', e.currentTarget)}
    />
  </label>
  <label>
    Facing (°) <input
      aria-label="Emplaced facing"
      data-testid="emplaced-facing"
      type="number"
      min="0"
      max="359"
      step="5"
      value={facingDeg}
      onchange={(e) => {
        const rad = (Number(e.currentTarget.value) * Math.PI) / 180;
        update((m) => (m.facingRad = Number(rad.toFixed(3))));
      }}
    />
  </label>
  {#if definition}
    <small>
      Traverse ±{formatDecimal(definition.traverseHalfArcDeg, 1)}° · feed {definition.feedCapacity} rounds
    </small>
  {/if}
  <label>
    Starts <select
      aria-label="Emplaced initial state"
      data-testid="emplaced-state"
      value={mount.initialState}
      onchange={(e) => {
        const state = e.currentTarget.value as MountStateKind;
        update((m) => {
          m.initialState = state;
          m.rangedIn = state === 'emplaced';
        });
      }}
    >
      <option value="packed">Packed (must set up)</option>
      <option value="emplaced">Emplaced (ready to fire)</option>
    </select>
  </label>
  <label class="checkbox-row">
    <input
      type="checkbox"
      aria-label="Emplaced ranged in"
      data-testid="emplaced-ranged-in"
      checked={mount.rangedIn ?? mount.initialState === 'emplaced'}
      onchange={(e) => {
        const ranged = e.currentTarget.checked;
        update((m) => (m.rangedIn = ranged));
      }}
    />
    Ranged in on its sector
  </label>
  {#if definition}
    <small>
      A ranged-in gun's first bursts inside its ±{formatDecimal(definition.traverseHalfArcDeg, 1)}°
      arc land on target; elsewhere the crew must range in.
    </small>
  {/if}
  <label>
    Ammunition <input
      aria-label="Emplaced ammunition"
      data-testid="emplaced-ammo"
      type="number"
      min="0"
      step="50"
      value={mount.ammoRounds}
      onchange={(e) => {
        const rounds = Math.max(0, Math.round(Number(e.currentTarget.value)));
        update((m) => (m.ammoRounds = rounds));
      }}
    />
  </label>
  <label>
    Held by <select
      aria-label="Emplaced faction"
      data-testid="emplaced-faction"
      value={mount.initialFaction === undefined ? '' : String(mount.initialFaction)}
      onchange={(e) => setFaction(e.currentTarget.value)}
    >
      <option value="">Unclaimed</option>
      {#each scenario.factions as side (side.id)}
        <option value={String(side.id)}>{side.name}</option>
      {/each}
    </select>
  </label>
  <label>
    Crew squad <select
      aria-label="Emplaced crew squad"
      data-testid="emplaced-group"
      disabled={mount.initialFaction === undefined}
      value={mount.assignedGroup === undefined ? '' : String(mount.assignedGroup)}
      onchange={(e) => {
        const value = e.currentTarget.value;
        update((m) => {
          if (value === '') delete m.assignedGroup;
          else m.assignedGroup = Number(value);
        });
      }}
    >
      <option value="">Any soldier close by</option>
      {#each squads as { group, depth } (group.id)}
        <option value={String(group.id)}>{'— '.repeat(depth)}{group.name}</option>
      {/each}
    </select>
  </label>
  <button data-testid="delete-emplaced" onclick={onRemove}>Delete gun</button>
</div>
