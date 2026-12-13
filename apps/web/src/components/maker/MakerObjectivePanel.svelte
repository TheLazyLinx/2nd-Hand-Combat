<script lang="ts">
  /**
   * Map Maker objective zone properties: name, hold time, initial owner, and circle radius or
   * rectangle size, plus delete. Edits go out through callbacks; Rust validates the values.
   * A hold shorter than the engine's capture floor is kept but noted, since play uses the floor.
   */
  import { OBJECTIVE_RULES } from '../../generated/sim-types';
  import type { ObjectiveZoneDefinition, Scenario } from '../../lib/types';

  interface Props {
    scenario: Scenario;
    objective: ObjectiveZoneDefinition;
    onUpdate: (patch: Partial<ObjectiveZoneDefinition>) => void;
    onRemove: () => void;
  }

  let { scenario, objective, onUpdate, onRemove }: Props = $props();
</script>

<div class="controls" data-testid="selected-objective-controls">
  <strong>Objective #{objective.id}</strong>
  <label>
    Name <input
      aria-label="Objective name"
      data-testid="objective-name"
      maxlength="64"
      value={objective.name}
      onchange={(e) => onUpdate({ name: e.currentTarget.value })}
    />
  </label>
  <label>
    Hold (s) <input
      aria-label="Objective hold seconds"
      data-testid="objective-hold-seconds"
      type="number"
      min="1"
      max="600"
      step="1"
      value={objective.holdSeconds}
      onchange={(e) => onUpdate({ holdSeconds: Number(e.currentTarget.value) })}
    />
  </label>
  {#if objective.holdSeconds < OBJECTIVE_RULES.minHoldSeconds}
    <small data-testid="objective-hold-floor">
      Capture takes at least {OBJECTIVE_RULES.minHoldSeconds} s in battle
    </small>
  {/if}
  <label>
    Initial owner <select
      aria-label="Objective initial owner"
      data-testid="objective-owner"
      value={objective.initialOwner === undefined ? '' : String(objective.initialOwner)}
      onchange={(e) => {
        const val = e.currentTarget.value;
        onUpdate({
          initialOwner: val === '' ? undefined : Number(val),
        });
      }}
    >
      <option value="">Neutral</option>
      {#each scenario.factions as side (side.id)}
        <option value={String(side.id)}>{side.name}</option>
      {/each}
    </select>
  </label>
  {#if objective.shape.kind === 'circle'}
    <label>
      Radius (m) <input
        aria-label="Objective radius"
        data-testid="objective-radius"
        type="number"
        min="1"
        max="128"
        step="0.5"
        value={objective.shape.radius}
        onchange={(e) => {
          if (objective.shape.kind === 'circle') {
            onUpdate({
              shape: {
                ...objective.shape,
                radius: Number(e.currentTarget.value),
              },
            });
          }
        }}
      />
    </label>
  {:else}
    <label>
      Width (m) <input
        aria-label="Objective width"
        type="number"
        min="1"
        max={scenario.map.width}
        step="1"
        value={objective.shape.width}
        onchange={(e) => {
          if (objective.shape.kind === 'rect') {
            onUpdate({
              shape: { ...objective.shape, width: Number(e.currentTarget.value) },
            });
          }
        }}
      />
    </label>
    <label>
      Height (m) <input
        aria-label="Objective height"
        type="number"
        min="1"
        max={scenario.map.height}
        step="1"
        value={objective.shape.height}
        onchange={(e) => {
          if (objective.shape.kind === 'rect') {
            onUpdate({
              shape: { ...objective.shape, height: Number(e.currentTarget.value) },
            });
          }
        }}
      />
    </label>
  {/if}
  <button data-testid="delete-objective" onclick={onRemove}>Delete objective</button>
</div>
