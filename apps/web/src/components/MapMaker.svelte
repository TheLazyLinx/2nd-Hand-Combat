<script lang="ts">
  /**
   * Map Maker screen: owns the toolbar settings, the Battlefield canvas and Worker lifecycle, and
   * wires the panels to three controllers in `components/maker/`: `MakerSession` (document,
   * undo/redo, analysis, selection), `MakerLibrary` (IndexedDB library, import/export, unsaved
   * guard) and `MakerGestures` (canvas painting and placement). Selection-aware edits live in
   * `maker-edits.ts`; pure scenario mutations in `lib/editor-*.ts`.
   */
  import { onMount } from 'svelte';
  import '../maker.css';
  import { Battlefield } from '../lib/battlefield';
  import { BattleClient } from '../lib/client';
  import { copy, type EditorSession } from '../lib/editor';
  import { patchObjective, setOfficerMode } from '../lib/editor-doctrine';
  import { nextFactionDefinition, parseColorHex } from '../lib/factions';
  import {
    draftRouteStops,
    EMPTY_PLAN,
    type ArmedOrderTool,
    type PlanSlot,
  } from '../lib/order-plan';
  import type { PatrolDirection, ScenarioDocument, Surface } from '../lib/types';
  import * as edits from './maker/maker-edits';
  import { MakerGestures } from './maker/maker-gestures';
  import { MakerLibrary } from './maker/maker-library.svelte';
  import { MakerSession } from './maker/maker-session.svelte';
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
      brushRadius,
      terrainOverlay,
    }),
    onSession: (s) => onSession(s),
    onReady: (catalog) => {
      if (!catalog.units.some((u) => u.id === unitDefinitionId)) {
        unitDefinitionId = catalog.units[0]?.id ?? '';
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
    planRecording,
    planTool,
  }));

  const inspected = $derived.by(() => {
    const s = m.scenario;
    if (!s || !m.analysis || !Number.isInteger(inspectX) || !Number.isInteger(inspectY))
      return null;
    if (inspectX < 0 || inspectY < 0 || inspectX >= s.map.width || inspectY >= s.map.height)
      return null;
    return m.analysis.cells[inspectY * s.map.width + inspectX];
  });

  $effect(() => {
    if (!m.selectedGroup) planRecording = null;
  });

  $effect(() => {
    const s = m.scenario;
    if (s && !s.factions.some((f) => f.id === faction)) faction = s.factions[0]?.id ?? 0;
  });

  $effect(() => {
    const { scenario, catalog, session, analysis, width, height } = m;
    if (!battlefield || !scenario || !catalog || !session) return;
    battlefield.update(
      scenario,
      null,
      m.selectedUnit?.id ?? null,
      false,
      false,
      catalog,
      terrainOverlay,
      analysis,
    );
    const sel = session.selection;
    const sizeOk = Number.isInteger(width) && Number.isInteger(height) && width > 0 && height > 0;
    battlefield.setEditor({
      onStart: (p) => gestures.begin(p),
      onMove: (p) => gestures.move(p),
      onEnd: (p) => gestures.end(p),
      camera: session.camera ?? undefined,
      onCameraChange: (camera) => {
        if (!m.session) return;
        m.session.camera = camera;
        m.publish();
      },
      issues: analysis?.issues ?? [],
      steepEdges: analysis?.steepEdges ?? [],
      brushRadius,
      brushAtVertices: session.tool !== 'surface',
      resizePreview: m.resizePreview && sizeOk ? { width, height } : undefined,
      selection:
        sel && sel.kind !== 'group' && sel.kind !== 'faction'
          ? { kind: sel.kind, index: sel.index }
          : null,
      emplacedDefinitions: catalog.emplacedWeapons,
      planStops: m.selectedGroup ? draftRouteStops(m.selectedGroup.standingPlan ?? EMPTY_PLAN) : [],
    });
  });

  function restoreSettings(saved: EditorSession['settings']) {
    if (!saved) return;
    ({ surface, amount, setValue, obstacleHeight, faction, brushRadius, terrainOverlay } = saved);
    if (saved.unitDefinitionId) unitDefinitionId = saved.unitDefinitionId;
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
    const keydown = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement;
      if (target.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName))
        return;
      if (!event.ctrlKey && !event.metaKey) return;
      const key = event.key.toLowerCase();
      if (key !== 'z' && key !== 'y') return;
      event.preventDefault();
      m.travel(key === 'y' || event.shiftKey ? 'redo' : 'undo');
    };
    window.addEventListener('keydown', keydown);
    window.addEventListener('beforeunload', beforeUnload);
    void (async () => {
      try {
        battlefield = new Battlefield(
          host,
          () => {},
          (cx, cy) => {
            inspectX = cx;
            inspectY = cy;
          },
        );
        await battlefield.init();
        if (!active) return;
        m.client = new BattleClient((message) => m.receive(message));
        m.client.initialize();
      } catch (e) {
        if (active) m.error = e instanceof Error ? e.message : String(e);
      }
    })();
    return () => {
      window.removeEventListener('keydown', keydown);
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
          bind:x
          bind:y
          bind:terrainOverlay
          bind:inspectX
          bind:inspectY
          {inspected}
          onChangeTool={(tool) => m.select(null, tool)}
          onCoordinateAction={() => gestures.applyAt(Number(x), Number(y))}
        />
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
    </section>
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
