<script lang="ts">
  /**
   * Map Maker screen (map-first): tools dock left, the map fills the centre, the selection,
   * validation and scenario panels dock right. Owns the toolbar settings, the Battlefield canvas
   * and Worker lifecycle, placement ghosts and keyboard shortcuts, and wires the panels to three
   * controllers in `components/maker/`: `MakerSession` (document, undo/redo, analysis,
   * selection), `MakerLibrary` (IndexedDB library, import/export, unsaved guard) and
   * `MakerGestures` (canvas painting and placement); `maker-overlay.ts` draws the document and
   * editor overlay. Selection-aware edits live in `maker-edits.ts`; pure scenario mutations in
   * `lib/editor-*.ts`, `lib/squads.ts` and `lib/unit-selection.ts`.
   */
  import { onMount } from 'svelte';
  import '../maker.css';
  import { Battlefield } from '../lib/battlefield';
  import { BattleClient } from '../lib/client';
  import { copy, type EditorSession } from '../lib/editor';
  import { patchObjective, setOfficerMode } from '../lib/editor-doctrine';
  import { analysisCell, nextFactionDefinition, parseColorHex } from '../lib/factions';
  import type { ArmedOrderTool, PlanSlot } from '../lib/order-plan';
  import type { Formation, PatrolDirection, Point, ScenarioDocument, Surface } from '../lib/types';
  import SquadSelection from './SquadSelection.svelte';
  import * as edits from './maker/maker-edits';
  import { MakerGestures } from './maker/maker-gestures';
  import { MakerLibrary } from './maker/maker-library.svelte';
  import { drawMakerDocument } from './maker/maker-overlay';
  import { MakerSession } from './maker/maker-session.svelte';
  import { makerShortcuts } from './maker/maker-shortcuts';
  import { attachBattleKeyboard } from './battle-keyboard';
  import { formSquad, joinSquad, placementGhost, removeSelection } from './maker/maker-squads';
  import MakerDialogs from './maker/MakerDialogs.svelte';
  import MakerHeader from './maker/MakerHeader.svelte';
  import MakerSelectionPanel from './maker/MakerSelectionPanel.svelte';
  import MakerSidebar from './maker/MakerSidebar.svelte';
  import MakerToolbar from './maker/MakerToolbar.svelte';

  interface Props {
    session: EditorSession | null;
    onSession: (session: EditorSession) => void;
    onTest: (document: ScenarioDocument) => void;
    onBack: () => void;
  }

  let { session: initialSession, onSession, onTest, onBack }: Props = $props();

  let battlefield = $state.raw<Battlefield | null>(null);
  let host: HTMLElement;
  let surface = $state<Surface>('open');
  let amount = $state(0.5);
  let setValue = $state(0);
  let obstacleHeight = $state(0.9);
  let faction = $state(0);
  let unitDefinitionId = $state('');
  let objectiveShape = $state<'circle' | 'rect'>('circle');
  let objectiveRadius = $state(8);
  let emplacedDefinitionId = $state('');
  let squadTemplateId = $state('');
  let squadFormation = $state<Formation | null>(null);
  /** The pointer's map position, for the soldier and squad placement ghosts. */
  let pointer = $state.raw<Point | null>(null);
  // Standing-plan recording for the selected group (schema v7, ADR 0024 §3).
  let planRecording = $state<PlanSlot | null>(null);
  let planTool = $state<ArmedOrderTool>('moveAdvance');
  let brushRadius = $state(0);
  let terrainOverlay = $state(true);
  let inspectX = $state(0);
  let inspectY = $state(0);
  let x = $state(0);
  let y = $state(0);
  let newWidth = $state(128);
  let newHeight = $state(80);

  const m = new MakerSession({
    settings: () => ({
      surface,
      amount,
      setValue,
      obstacleHeight,
      faction,
      unitDefinitionId,
      squadTemplateId,
      brushRadius,
      terrainOverlay,
    }),
    onSession: (s) => onSession(s),
    onReady: (catalog) => {
      if (!catalog.units.some((u) => u.id === unitDefinitionId)) {
        unitDefinitionId = catalog.units[0]?.id ?? '';
      }
      if (!catalog.squadTemplates.some((t) => t.id === squadTemplateId)) {
        squadTemplateId = catalog.squadTemplates[0]?.id ?? '';
      }
      void library.refresh();
    },
    onLoaded: () => battlefield?.fit(),
  });
  const library = new MakerLibrary(m);
  const gestures = new MakerGestures(m, () => ({
    surface,
    amount,
    setValue,
    brushRadius,
    obstacleHeight,
    faction,
    unitDefinitionId,
    objectiveShape,
    objectiveRadius,
    emplacedDefinitionId,
    squadTemplateId,
    squadFormation,
    planRecording,
    planTool,
  }));

  const inspected = $derived(analysisCell(m.scenario, m.analysis, inspectX, inspectY));

  $effect(() => {
    if (!m.selectedGroup) planRecording = null;
  });

  $effect(() => {
    const s = m.scenario;
    if (s && !s.factions.some((f) => f.id === faction)) faction = s.factions[0]?.id ?? 0;
  });

  $effect(() => {
    if (battlefield) drawMakerDocument(battlefield, m, gestures, { terrainOverlay, brushRadius });
  });

  // The selection box and the ghost of what the soldier or squad tool would place.
  $effect(() => {
    const { scenario, catalog, session } = m;
    if (!battlefield) return;
    battlefield.setSelectionBox(m.selectionBox);
    battlefield.setGhost(
      scenario && catalog
        ? placementGhost(scenario, catalog, session?.tool, pointer, {
            faction,
            squadTemplateId,
            formation: squadFormation,
          })
        : null,
    );
  });

  function restoreSettings(saved: EditorSession['settings']) {
    if (!saved) return;
    ({ surface, amount, setValue, obstacleHeight, faction, brushRadius, terrainOverlay } = saved);
    if (saved.unitDefinitionId) unitDefinitionId = saved.unitDefinitionId;
    if (saved.squadTemplateId) squadTemplateId = saved.squadTemplateId;
  }

  onMount(() => {
    let active = true;
    if (initialSession) {
      m.session = initialSession;
      restoreSettings(initialSession.settings);
    }
    const beforeUnload = (event: BeforeUnloadEvent) => {
      if (!m.dirty) return;
      event.preventDefault();
      event.returnValue = '';
    };
    const detachKeys = attachBattleKeyboard({
      battlefield: () => battlefield,
      onAction: makerShortcuts(m),
    });
    window.addEventListener('beforeunload', beforeUnload);
    void (async () => {
      try {
        battlefield = new Battlefield(host, {
          onClick: () => {},
          onHover: (cx, cy) => {
            inspectX = cx;
            inspectY = cy;
          },
          onPointer: (p) => (pointer = p),
        });
        await battlefield.init();
        if (!active) return;
        m.client = new BattleClient((message) => m.receive(message));
        m.client.initialize();
      } catch (e) {
        if (active) m.error = e instanceof Error ? e.message : String(e);
      }
    })();
    return () => {
      detachKeys();
      window.removeEventListener('beforeunload', beforeUnload);
      active = false;
      m.dispose();
      battlefield?.destroy();
    };
  });
</script>

<main class="maker">
  <MakerHeader
    dirty={m.dirty}
    canUndo={!!m.session?.undo.length}
    canRedo={!!m.session?.redo.length}
    canExport={!!m.analysis?.structuralValid && m.analysisCurrent}
    canTest={!!m.analysis?.canStart && m.analysisCurrent}
    onBack={() => library.guard(onBack)}
    onUndo={() => m.travel('undo')}
    onRedo={() => m.travel('redo')}
    onSave={(asNew) => void library.save(asNew)}
    onExport={() => library.exportDocument()}
    onTest={() => {
      if (!m.doc) return;
      m.publish();
      onTest(copy(m.doc));
    }}
  />
  {#if m.error}<p role="alert" class="error">{m.error}</p>{/if}{#if m.analysisError}<p
      role="alert"
      class="error"
    >
      {m.analysisError}
    </p>{/if}
  <div class="layout">
    <div class="maker-dock maker-tools-dock" role="region" aria-label="Tool settings">
      {#if m.catalog && m.session && m.scenario && m.doc}
        <MakerToolbar
          catalog={m.catalog}
          scenario={m.scenario}
          tool={m.session.tool}
          bind:brushRadius
          bind:surface
          bind:amount
          bind:setValue
          bind:obstacleHeight
          bind:faction
          bind:unitDefinitionId
          bind:objectiveShape
          bind:objectiveRadius
          bind:emplacedDefinitionId
          bind:squadTemplateId
          bind:squadFormation
          bind:x
          bind:y
          bind:terrainOverlay
          bind:inspectX
          bind:inspectY
          {inspected}
          onChangeTool={(tool) => m.select(null, tool)}
          onCoordinateAction={() => gestures.applyAt(Number(x), Number(y))}
        />
      {/if}
    </div>
    <section class="map-area">
      {#if m.catalog && m.session && m.scenario && m.doc}
        <div class="map-tools">
          <button onclick={() => battlefield?.fit()}>Fit map</button><button
            onclick={() => battlefield?.zoomBy(1.25)}
          >
            Zoom in
          </button><button onclick={() => battlefield?.zoomBy(0.8)}>Zoom out</button><span>
            {m.scenario.map.width} × {m.scenario.map.height}
          </span>
        </div>
      {/if}
      <div class="map" bind:this={host} aria-label="Map editor"></div>
    </section>
    <div class="maker-dock maker-inspector">
      {#if m.catalog && m.session && m.scenario && m.doc}
        {#if m.multiUnits.length > 1}
          <SquadSelection
            catalog={m.catalog}
            scenario={m.scenario}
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
          catalog={m.catalog}
          scenario={m.scenario}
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
          checking={m.pending || !m.analysisCurrent}
          onMoveSelected={(axis, value) => edits.moveSelected(m, axis, value)}
          onChangeFaction={(value) => edits.changeUnitFaction(m, value)}
          onRenameGroup={(id, input) => edits.rename(m, 'group', id, input)}
          onDeleteGroup={(id) => edits.removeGroup(m, id)}
          onUpdateObjective={(id, patch) => m.editScenario((s) => patchObjective(s, id, patch))}
          onClearSelection={() => m.select(null)}
          onRemoveSelected={() => edits.removeSelected(m)}
          onSizeObstacle={(axis, value) => edits.sizeObstacle(m, axis, value)}
          onObstacleHeight={(value) => edits.setObstacleHeight(m, value)}
          onReorderPatrol={(direction) => edits.reorderPatrol(m, direction)}
          onPlanRecording={(slot) => (planRecording = slot)}
          onPlanTool={(tool) => (planTool = tool)}
          onEdit={(change) => m.editScenario(change)}
        />
      {/if}
      {#if m.catalog && m.session && m.scenario && m.doc}
        <MakerSidebar
          catalog={m.catalog}
          doc={m.doc}
          scenario={m.scenario}
          saved={library.saved}
          unsupported={library.unsupported}
          selectedGroupId={m.selectedGroup?.id ?? null}
          selectedFactionId={m.selectedFaction?.id ?? null}
          selectedObjectiveId={m.selectedObjective?.id ?? null}
          bind:width={m.width}
          bind:height={m.height}
          bind:newWidth
          bind:newHeight
          bind:resizePreview={m.resizePreview}
          onNameChange={(value) => m.edit((d) => (d.name = value))}
          onDescriptionChange={(value) => m.edit((d) => (d.description = value))}
          onNumberChange={(field, input) => edits.changeNumber(m, field, input)}
          onToggleNoTimeLimit={(unlimited) => edits.toggleNoTimeLimit(m, unlimited)}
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
          onUpdateOfficerMode={(cfg) => m.editScenario((s) => setOfficerMode(s, cfg))}
          onApplyResize={() => edits.applyResize(m)}
          onSelectUnit={(id) => m.select({ kind: 'unit', index: id }, 'select')}
          onSelectPatrol={(index) => m.select({ kind: 'patrol', index }, 'select')}
          onNewBlank={() => library.newBlank(newWidth, newHeight)}
          onCopyBuiltIn={(mapId) => library.copyBuiltIn(mapId)}
          onImport={(event) => library.imported(event)}
          onOpenSaved={(item) => library.guard(() => void library.openSaved(item))}
          onRequestRename={(item) => library.requestRename(item)}
          onDuplicate={(item) => library.duplicate(item)}
          onRequestDelete={(id) => (library.deleteId = id)}
        />
      {:else}<p>Preparing MapMaker...</p>{/if}
    </div>
  </div>
  <MakerDialogs
    showRename={library.renameId !== null}
    bind:renameValue={library.renameValue}
    showDelete={library.deleteId !== null}
    showUnsavedGuard={library.guardAction !== null}
    onConfirmRename={() => library.confirmRename()}
    onCancelRename={() => (library.renameId = null)}
    onConfirmDelete={() => library.confirmDelete()}
    onCancelDelete={() => (library.deleteId = null)}
    onSaveAndContinue={() => library.saveAndContinue()}
    onDiscardAndContinue={() => library.continueGuarded()}
    onCancelGuard={() => (library.guardAction = null)}
  />
</main>
