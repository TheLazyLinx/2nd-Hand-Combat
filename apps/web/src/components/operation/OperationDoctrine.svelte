<script lang="ts">
  /**
   * The doctrine of the player's side, or of one of his squads, for the next battle of an operation.
   * `scenario` is that battle as it stands. It can change doctrine only, not the men or their squads.
   */
  import { groupEffectiveDoctrine, resolveFactionDoctrineLocal } from '../../lib/doctrine';
  import {
    resetDoctrineFields,
    setDoctrineField,
    setDoctrineOverrides,
  } from '../../lib/editor-doctrine';
  import type { Catalog, Scenario } from '../../lib/types';
  import DoctrineEditor from '../DoctrineEditor.svelte';

  interface Props {
    catalog: Catalog;
    scenario: Scenario;
    faction: number;
    /** The squad, or `null` for the whole side. */
    squad: number | null;
    busy: boolean;
    onEdit: (change: (draft: Scenario) => void) => void;
    onClose: () => void;
  }

  let { catalog, scenario, faction, squad, busy, onEdit, onClose }: Props = $props();

  const side = $derived(scenario.factions.find((f) => f.id === faction));
  const group = $derived(scenario.groups.find((g) => g.id === squad));
  const edited = $derived(squad === null ? side : group);
  const level = $derived(squad === null ? 'faction' : 'group');
  const resolved = $derived(
    squad === null
      ? side && resolveFactionDoctrineLocal(side, catalog.defaultDoctrine)
      : groupEffectiveDoctrine(null, scenario, squad, catalog.defaultDoctrine),
  );
</script>

{#if edited && resolved}
  <DoctrineEditor
    eyebrow={squad === null ? 'YOUR DOCTRINE' : 'SQUAD DOCTRINE'}
    title={edited.name}
    subtitle={squad === null
      ? 'Every squad follows this unless it has its own.'
      : 'Its men follow this unless they have their own.'}
    testId="operation-doctrine"
    idPrefix="operation-"
    effective={resolved.effective}
    overrides={edited.doctrine}
    provenance={resolved.provenance}
    {catalog}
    {busy}
    {onClose}
    onChange={(field, value) => onEdit((s) => setDoctrineField(s, level, edited.id, field, value))}
    onReset={(fields) => onEdit((s) => resetDoctrineFields(s, level, edited.id, fields))}
    onApplyPreset={(overrides) =>
      onEdit((s) => setDoctrineOverrides(s, level, edited.id, overrides))}
  />
{/if}
