<script lang="ts">
  /**
   * Map Maker's right dock: four WAI-ARIA tabs (Selected, Forces, Scenario, Library; ArrowLeft,
   * ArrowRight, Home and End move between them) over the validation strip pinned at its foot.
   * Selecting anything, on the map or from a list, opens Selected; clearing that selection goes
   * back to the tab it came from. Every panel stays mounted (the inactive ones hidden), so
   * half-typed fields and the resize preview survive a tab change. Wires the panels to the
   * session's edits; the panels themselves only present.
   */
  import { untrack } from 'svelte';
  import { patchObjective, setOfficerMode } from '../../lib/editor-doctrine';
  import { nextFactionDefinition, parseColorHex } from '../../lib/factions';
  import type { ArmedOrderTool, PlanSlot } from '../../lib/order-plan';
  import { tabKeyTarget } from '../../lib/tab-keys';
  import type {
    Catalog,
    PatrolDirection,
    Point,
    Scenario,
    ScenarioDocument,
  } from '../../lib/types';
  import SquadSelection from '../SquadSelection.svelte';
  import * as edits from './maker-edits';
  import type { MakerLibrary } from './maker-library.svelte';
  import type { MakerSession } from './maker-session.svelte';
  import { formSquad, joinSquad, removeSelection } from './maker-squads';
  import MakerForcesTab from './MakerForcesTab.svelte';
  import MakerLibraryTab from './MakerLibraryTab.svelte';
  import MakerScenarioTab from './MakerScenarioTab.svelte';
  import MakerSelectionPanel from './MakerSelectionPanel.svelte';
  import MakerValidationStrip from './MakerValidationStrip.svelte';

  type Tab = 'selected' | 'forces' | 'scenario' | 'library';

  interface Props {
    m: MakerSession;
    library: MakerLibrary;
    catalog: Catalog;
    scenario: Scenario;
    doc: ScenarioDocument;
    planRecording: PlanSlot | null;
    planTool: ArmedOrderTool;
    onLocate: (point: Point) => void;
  }

  let {
    m,
    library,
    catalog,
    scenario,
    doc,
    planRecording = $bindable(),
    planTool = $bindable(),
    onLocate,
  }: Props = $props();

  const TABS: readonly { id: Tab; label: string }[] = [
    { id: 'selected', label: 'Selected' },
    { id: 'forces', label: 'Forces' },
    { id: 'scenario', label: 'Scenario' },
    { id: 'library', label: 'Library' },
  ];

  let tab = $state<Tab>('scenario');
  /** The tab a selection opened Selected from, to go back to once it is cleared. */
  let returnTo: Tab | null = null;
  const tabButtons: Partial<Record<Tab, HTMLButtonElement>> = {};

  /** What is selected, as a key that changes whenever the selection does; `null` for nothing. */
  const selectionKey = $derived.by(() => {
    if (m.multiUnits.length > 0) return `units:${m.multiUnits.join(',')}`;
    const sel = m.session?.selection;
    return sel ? `${sel.kind}:${sel.index}` : null;
  });
  let lastKey: string | null | undefined = undefined;
  $effect(() => {
    const key = selectionKey;
    if (key === lastKey) return;
    lastKey = key;
    untrack(() => {
      if (key !== null && tab !== 'selected') {
        returnTo = tab;
        tab = 'selected';
      } else if (key === null && tab === 'selected' && returnTo) {
        tab = returnTo;
        returnTo = null;
      }
    });
  });

  function choose(next: Tab) {
    tab = next;
    returnTo = null;
  }

  function onTabKey(event: KeyboardEvent, index: number) {
    const next = tabKeyTarget(event.key, index, TABS.length);
    if (next === null) return;
    event.preventDefault();
    choose(TABS[next].id);
    tabButtons[TABS[next].id]?.focus();
  }
</script>

<div class="dock-tabs" role="tablist" aria-label="Map Maker inspector">
  {#each TABS as item, i (item.id)}
    <button
      bind:this={tabButtons[item.id]}
      role="tab"
      id={`maker-tab-${item.id}`}
      aria-selected={tab === item.id}
      aria-controls={`maker-panel-${item.id}`}
      tabindex={tab === item.id ? 0 : -1}
      class:active={tab === item.id}
      data-testid={`maker-tab-${item.id}`}
      onclick={() => choose(item.id)}
      onkeydown={(e) => onTabKey(e, i)}
    >
      {item.label}
    </button>
  {/each}
</div>
<div class="maker-tab-panels">
  <div
    class="maker-tab-panel"
    role="tabpanel"
    id="maker-panel-selected"
    aria-labelledby="maker-tab-selected"
    hidden={tab !== 'selected'}
  >
    {#if selectionKey === null}<p class="dock-empty">
        Nothing selected. Pick a soldier, gun, objective, obstacle or patrol point with the Select
        tool, or an entry on the Forces tab.
      </p>{/if}
    {#if m.multiUnits.length > 1}
      <SquadSelection
        {catalog}
        {scenario}
        analysis={m.analysis}
        selection={m.multiUnits}
        busy={false}
        onEdit={(next) => m.edit((d) => (d.scenario = next))}
        onFormSquad={() => formSquad(m)}
        onJoinSquad={(groupId) => joinSquad(m, groupId)}
        onDisband={(groupId) => edits.removeGroup(m, groupId)}
        onRemove={() => removeSelection(m)}
        onClear={() => m.select(null)}
      />
    {/if}
    <MakerSelectionPanel
      {catalog}
      {scenario}
      selectedUnit={m.selectedUnit}
      selectedGroup={m.selectedGroup}
      selectedFaction={m.selectedFaction}
      selectedObstacle={m.selectedObstacle}
      selectedPatrol={m.selectedPatrol}
      selectedPatrolIndex={m.selectedPatrolIndex}
      selectedObjective={m.selectedObjective}
      selectedEmplaced={m.selectedEmplaced}
      {planRecording}
      {planTool}
      analysis={m.analysis}
      onMoveSelected={(axis, input) => edits.moveSelected(m, axis, input)}
      onChangeFaction={(value) => edits.changeUnitFaction(m, value)}
      onRenameGroup={(id, input) => edits.rename(m, 'group', id, input)}
      onDeleteGroup={(id) => edits.removeGroup(m, id)}
      onUpdateObjective={(id, patch) => m.editScenario((s) => patchObjective(s, id, patch))}
      onClearSelection={() => m.select(null)}
      onRemoveSelected={() => edits.removeSelected(m)}
      onSizeObstacle={(axis, input) => edits.sizeObstacle(m, axis, input)}
      onObstacleHeight={(input) => edits.setObstacleHeight(m, input)}
      onReorderPatrol={(direction) => edits.reorderPatrol(m, direction)}
      onPlanRecording={(slot) => (planRecording = slot)}
      onPlanTool={(tool) => (planTool = tool)}
      onEdit={(change) => m.editScenario(change)}
    />
  </div>
  <div
    class="maker-tab-panel"
    role="tabpanel"
    id="maker-panel-forces"
    aria-labelledby="maker-tab-forces"
    hidden={tab !== 'forces'}
  >
    <MakerForcesTab
      {catalog}
      {scenario}
      selectedGroupId={m.selectedGroup?.id ?? null}
      selectedFactionId={m.selectedFaction?.id ?? null}
      selectedObjectiveId={m.selectedObjective?.id ?? null}
      onRecolorFaction={(id, hex) =>
        m.editScenario((s) => {
          const target = s.factions.find((f) => f.id === id);
          if (target) target.color = parseColorHex(hex);
        })}
      onRenameFaction={(id, input) => edits.rename(m, 'faction', id, input)}
      onPatrolDirection={(id, direction: PatrolDirection) =>
        m.editScenario((s) => {
          const target = s.factions.find((f) => f.id === id);
          if (target) target.patrolDirection = direction;
        })}
      onSelectFactionDoctrine={(id) => m.select({ kind: 'faction', index: id })}
      onRemoveFaction={(id) => edits.removeFaction(m, id)}
      onAddFaction={() =>
        m.editScenario((s) => {
          s.factions.push(nextFactionDefinition(s.factions));
        })}
      onAddGroup={(factionId) => edits.createGroup(m, factionId)}
      onSelectGroup={(groupId) => m.select({ kind: 'group', index: groupId })}
      onSelectObjective={(id) => m.select({ kind: 'objective', index: id }, 'select')}
      onSelectUnit={(id) => m.select({ kind: 'unit', index: id }, 'select')}
      onSelectGun={(id) => m.select({ kind: 'emplaced', index: id }, 'select')}
      onSelectPatrol={(index) => m.select({ kind: 'patrol', index }, 'select')}
    />
  </div>
  <div
    class="maker-tab-panel"
    role="tabpanel"
    id="maker-panel-scenario"
    aria-labelledby="maker-tab-scenario"
    hidden={tab !== 'scenario'}
  >
    <MakerScenarioTab
      {catalog}
      {doc}
      {scenario}
      bind:width={m.width}
      bind:height={m.height}
      bind:resizePreview={m.resizePreview}
      onNameChange={(value) => m.edit((d) => (d.name = value))}
      onDescriptionChange={(value) => m.edit((d) => (d.description = value))}
      onNumberChange={(field, input) => edits.changeNumber(m, field, input)}
      onToggleNoTimeLimit={(unlimited) => edits.toggleNoTimeLimit(m, unlimited)}
      onBattlefield={(field) =>
        m.editScenario((s) => {
          s.map.battlefield = field;
        })}
      onUpdateOfficerMode={(cfg) => m.editScenario((s) => setOfficerMode(s, cfg))}
      onApplyResize={() => edits.applyResize(m)}
    />
  </div>
  <div
    class="maker-tab-panel"
    role="tabpanel"
    id="maker-panel-library"
    aria-labelledby="maker-tab-library"
    hidden={tab !== 'library'}
  >
    <MakerLibraryTab
      {catalog}
      saved={library.saved}
      unsupported={library.unsupported}
      onNewBlank={(width, height) => library.newBlank(width, height)}
      onCopyBuiltIn={(mapId) => library.copyBuiltIn(mapId)}
      onImport={(event) => library.imported(event)}
      onOpenSaved={(item) => library.guard(() => void library.openSaved(item))}
      onRequestRename={(item) => library.requestRename(item)}
      onDuplicate={(item) => library.duplicate(item)}
      onRequestDelete={(id) => (library.deleteId = id)}
    />
  </div>
</div>
<MakerValidationStrip
  {scenario}
  analysis={m.analysis}
  checking={m.pending || !m.analysisCurrent}
  {onLocate}
/>
