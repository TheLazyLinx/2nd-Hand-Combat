<script lang="ts">
  /**
   * Map Maker soldier training and starting state (schema v7): weapon proficiencies (unit-type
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

  const skills = [
    { id: 'heavyMg', label: 'Heavy MG', testId: 'unit-mg-training' },
    { id: 'fieldArtillery', label: 'Field artillery', testId: 'unit-artillery-training' },
  ] as const;
  const defaults = $derived(unitDefinition(catalog, unit.definitionId).defaultProficiencies);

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
  {#each skills as skill (skill.id)}
    {@const trained = defaults.includes(skill.id)}
    {@const current = (unit.proficiencies ?? defaults).includes(skill.id)}
    <label>
      {skill.label}
      <select
        aria-label={skill.label + ' training'}
        data-testid={skill.testId}
        value={current === trained ? '' : current ? 'trained' : 'untrained'}
        onchange={(e) => {
          const value = e.currentTarget.value;
          update((u) => {
            const next = (u.proficiencies ?? defaults).filter((id) => id !== skill.id);
            if (value === 'trained' || (value === '' && trained)) next.push(skill.id);
            if (next.length === defaults.length && defaults.every((id) => next.includes(id)))
              delete u.proficiencies;
            else u.proficiencies = next;
          });
        }}
      >
        <option value="">Unit default ({trained ? 'trained' : 'untrained'})</option>
        <option value="trained">Trained</option>
        <option value="untrained">Untrained</option>
      </select>
    </label>
  {/each}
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
