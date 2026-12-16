<script lang="ts">
  /**
   * Faction doctrine in Skirmish setup (UI plan U6): the `DoctrineEditor` for one faction's
   * overrides, which every squad and soldier of the faction inherits unless it sets its own. The
   * effective values are resolved locally from the catalog default; Rust resolves the full chain
   * in analysis and in the battle.
   */
  import { resolveFactionDoctrineLocal } from '../../lib/doctrine';
  import {
    applyDoctrinePreset,
    resetDoctrineFields,
    setDoctrineField,
  } from '../../lib/editor-doctrine';
  import { engagementMax } from '../../lib/factions';
  import type { Catalog, FactionDefinition, Scenario, ScenarioAnalysis } from '../../lib/types';
  import DoctrineEditor from '../DoctrineEditor.svelte';

  interface Props {
    catalog: Catalog;
    scenario: Scenario;
    analysis: ScenarioAnalysis | null;
    faction: FactionDefinition;
    busy: boolean;
    /** Edits the setup through `change`, as one undoable edit of this faction's doctrine. */
    onEdit: (change: (draft: Scenario) => void) => void;
    onClose: () => void;
  }

  let { catalog, scenario, analysis, faction, busy, onEdit, onClose }: Props = $props();

  const resolved = $derived(resolveFactionDoctrineLocal(faction, catalog.defaultDoctrine));
  const factionUnits = $derived(scenario.units.filter((u) => u.faction === faction.id));
</script>

<DoctrineEditor
  eyebrow="FACTION DOCTRINE"
  title={faction.name}
  subtitle="Every squad and soldier inherits these unless it sets its own."
  testId="faction-doctrine-editor"
  idPrefix="faction-"
  effective={resolved.effective}
  overrides={faction.doctrine}
  provenance={resolved.provenance}
  {catalog}
  engagementMax={engagementMax(catalog, analysis, factionUnits)}
  {busy}
  {onClose}
  onChange={(field, value) =>
    onEdit((s) => setDoctrineField(s, 'faction', faction.id, field, value))}
  onReset={(fields) => onEdit((s) => resetDoctrineFields(s, 'faction', faction.id, fields))}
  onApplyPreset={(overrides) =>
    onEdit((s) => applyDoctrinePreset(s, 'faction', faction.id, overrides))}
/>
