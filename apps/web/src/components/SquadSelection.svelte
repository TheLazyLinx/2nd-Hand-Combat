<script lang="ts">
  /**
   * Deployment panel (Skirmish setup and Map Maker) for a multi-soldier selection: when it is exactly one squad, the squad's
   * name, doctrine (with provenance and presets) and disband/remove actions; otherwise the
   * selection's size with Form squad, Join squad, Remove and Clear. Reports edits through
   * callbacks; Rust resolves effective doctrine and validates every change.
   */
  import { groupEffectiveDoctrine } from '../lib/doctrine';
  import Icon from './Icon.svelte';
  import { copy } from '../lib/editor';
  import {
    NAME_MAX,
    renameEntity,
    resetDoctrineFields,
    setDoctrineField,
    setDoctrineOverrides,
    validName,
  } from '../lib/editor-doctrine';
  import { engagementMax, factionName } from '../lib/factions';
  import { squadOfExactly } from '../lib/squads';
  import type { Catalog, Scenario, ScenarioAnalysis } from '../lib/types';
  import DoctrineEditor from './DoctrineEditor.svelte';

  interface Props {
    catalog: Catalog;
    scenario: Scenario;
    analysis: ScenarioAnalysis | null;
    selection: readonly number[];
    busy: boolean;
    onEdit: (next: Scenario) => void;
    onFormSquad: () => void;
    onJoinSquad: (groupId: number) => void;
    onDisband: (groupId: number) => void;
    onRemove: () => void;
    onClear: () => void;
  }

  let {
    catalog,
    scenario,
    analysis,
    selection,
    busy,
    onEdit,
    onFormSquad,
    onJoinSquad,
    onDisband,
    onRemove,
    onClear,
  }: Props = $props();

  const units = $derived(scenario.units.filter((u) => selection.includes(u.id)));
  const factions = $derived([...new Set(units.map((u) => u.faction))]);
  const squadId = $derived(squadOfExactly(scenario, selection));
  const squad = $derived(scenario.groups.find((g) => g.id === squadId) ?? null);
  const joinable = $derived(
    factions.length === 1 ? scenario.groups.filter((g) => g.faction === factions[0]) : [],
  );
  const resolved = $derived(
    squad ? groupEffectiveDoctrine(analysis, scenario, squad.id, catalog.defaultDoctrine) : null,
  );

  /** `scenario` after `change` to a copy. */
  function edited(change: (s: Scenario) => void): Scenario {
    const next = copy(scenario);
    change(next);
    return next;
  }

  function rename(input: HTMLInputElement) {
    if (!squad) return;
    const name = input.value.trim();
    if (!validName(name)) {
      input.value = squad.name;
      return;
    }
    onEdit(edited((s) => renameEntity(s, 'group', squad.id, name)));
  }
</script>

<section class="selection-card" data-testid="selection-card">
  <div class="editor-title">
    <div>
      <p class="eyebrow">{squad ? 'SQUAD' : 'SELECTION'}</p>
      <h3>
        {squad ? squad.name : `${units.length} soldiers`}
      </h3>
      <p class="editor-subtitle">
        {factions.map((f) => factionName(scenario.factions, f)).join(' · ')}
        {squad ? ` · ${units.length} soldiers` : ''}
      </p>
    </div>
    <button class="text-button" onclick={onClear} aria-label="Clear selection">
      <Icon name="close" size={14} />
    </button>
  </div>
  {#if squad}
    <label class="selection-field">
      Squad name <input
        data-testid="squad-name"
        maxlength={NAME_MAX}
        value={squad.name}
        disabled={busy}
        onchange={(e) => rename(e.currentTarget)}
      />
    </label>
  {/if}
  <div class="selection-actions">
    {#if !squad}
      <button
        data-testid="form-squad"
        disabled={busy || factions.length !== 1}
        title={factions.length !== 1 ? 'Select soldiers of one faction' : 'Shortcut: G'}
        onclick={onFormSquad}
      >
        Form squad <kbd>G</kbd>
      </button>
      {#if joinable.length > 0}
        <select
          aria-label="Join squad"
          data-testid="join-squad"
          disabled={busy}
          value=""
          onchange={(e) => {
            const value = e.currentTarget.value;
            e.currentTarget.value = '';
            if (value) onJoinSquad(Number(value));
          }}
        >
          <option value="">Join squad…</option>
          {#each joinable as g (g.id)}<option value={String(g.id)}>{g.name}</option>{/each}
        </select>
      {/if}
    {:else}
      <button data-testid="disband-squad" disabled={busy} onclick={() => onDisband(squad.id)}>
        Disband
      </button>
    {/if}
    <button class="danger" data-testid="remove-selection" disabled={busy} onclick={onRemove}>
      Remove <kbd>Del</kbd>
    </button>
  </div>
  {#if factions.length > 1}
    <p class="selection-note">A squad must be of one faction; this selection mixes sides.</p>
  {/if}
</section>
{#if squad && resolved}
  <DoctrineEditor
    eyebrow="SQUAD DOCTRINE"
    title={squad.name}
    testId="squad-doctrine-editor"
    idPrefix="squad-"
    effective={resolved.effective}
    overrides={squad.doctrine}
    provenance={resolved.provenance}
    {catalog}
    {busy}
    engagementMax={engagementMax(catalog, analysis, units)}
    onChange={(field, value) =>
      onEdit(edited((s) => setDoctrineField(s, 'group', squad.id, field, value)))}
    onReset={(fields) => onEdit(edited((s) => resetDoctrineFields(s, 'group', squad.id, fields)))}
    onApplyPreset={(overrides) =>
      onEdit(edited((s) => setDoctrineOverrides(s, 'group', squad.id, overrides)))}
  />
{/if}
