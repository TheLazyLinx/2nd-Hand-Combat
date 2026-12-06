<script lang="ts">
  /**
   * Map Maker soldier training and starting state (schema v7): heavy MG proficiency (unit-type
   * default, trained or untrained), starting condition, non-battle illness, and officer
   * experience. Blank choices omit the field so the soldier keeps the catalog default. Edits the
   * draft through `onEdit`; Rust validates the values.
   */
  import { unitDefinition } from '../../lib/factions';
  import type {
    Catalog,
    NonBattleCondition,
    OfficerExperience,
    Scenario,
    UnitPlacement,
  } from '../../lib/types';

  interface Props {
    catalog: Catalog;
    unit: UnitPlacement;
    onEdit: (change: (scenario: Scenario) => void) => void;
  }

  let { catalog, unit, onEdit }: Props = $props();

  const typeTrained = $derived(
    unitDefinition(catalog, unit.definitionId).defaultProficiencies.includes('heavyMg'),
  );
  const mgTraining = $derived(
    unit.proficiencies === undefined
      ? ''
      : unit.proficiencies.includes('heavyMg')
        ? 'trained'
        : 'untrained',
  );

  const ILLNESSES: readonly { id: NonBattleCondition; label: string }[] = [
    { id: 'exhausted', label: 'Exhausted' },
    { id: 'dysentery', label: 'Dysentery' },
    { id: 'chronicStress', label: 'Chronic combat stress' },
  ];
  const EXPERIENCE: readonly { id: OfficerExperience; label: string }[] = [
    { id: 'green', label: 'Green' },
    { id: 'regular', label: 'Regular' },
    { id: 'veteran', label: 'Veteran' },
    { id: 'master', label: 'Master' },
  ];

  function update(change: (u: UnitPlacement) => void) {
    const id = unit.id;
    onEdit((s) => {
      const target = s.units.find((u) => u.id === id);
      if (target) change(target);
    });
  }
</script>

<div class="controls" data-testid="unit-condition-controls">
  <strong>Training & condition</strong>
  <label>
    Heavy MG <select
      aria-label="Heavy MG training"
      data-testid="unit-mg-training"
      value={mgTraining}
      onchange={(e) => {
        const v = e.currentTarget.value;
        update((u) => {
          if (v === '') delete u.proficiencies;
          else u.proficiencies = v === 'trained' ? ['heavyMg'] : [];
        });
      }}
    >
      <option value="">Unit default ({typeTrained ? 'trained' : 'untrained'})</option>
      <option value="trained">Trained</option>
      <option value="untrained">Untrained</option>
    </select>
  </label>
  <label>
    Starting condition <input
      aria-label="Starting condition"
      data-testid="unit-starting-condition"
      type="number"
      min="1"
      max="100"
      step="1"
      placeholder="100"
      value={unit.startingCondition ?? ''}
      onchange={(e) => {
        const raw = e.currentTarget.value;
        update((u) => {
          if (raw === '') delete u.startingCondition;
          else u.startingCondition = Number(raw);
        });
      }}
    />
  </label>
  <label>
    Illness <select
      aria-label="Illness"
      data-testid="unit-illness"
      value={unit.nonBattleCondition ?? ''}
      onchange={(e) => {
        const v = e.currentTarget.value as NonBattleCondition | '';
        update((u) => {
          if (v === '') delete u.nonBattleCondition;
          else u.nonBattleCondition = v;
        });
      }}
    >
      <option value="">None</option>
      {#each ILLNESSES as ill (ill.id)}
        <option value={ill.id}>{ill.label}</option>
      {/each}
    </select>
  </label>
  <label>
    Officer experience <select
      aria-label="Officer experience"
      data-testid="unit-officer-experience"
      value={unit.officerExperience ?? ''}
      onchange={(e) => {
        const v = e.currentTarget.value as OfficerExperience | '';
        update((u) => {
          if (v === '') delete u.officerExperience;
          else u.officerExperience = v;
        });
      }}
    >
      <option value="">Default (Regular)</option>
      {#each EXPERIENCE as exp (exp.id)}
        <option value={exp.id}>{exp.label}</option>
      {/each}
    </select>
  </label>
</div>
