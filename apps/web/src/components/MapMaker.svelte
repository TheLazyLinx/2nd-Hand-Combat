<script lang="ts">
  /**
   * Map Maker screen, on the battle screens' shell (`styles/shell.css`): a slim top bar, then the
   * tool palette and the active tool's settings docked left, the map stage in the centre, and the
   * tabbed inspector with the pinned validation strip docked right; both docks collapse. Owns the
   * Battlefield canvas and Worker lifecycle, the placement ghost and hover card, the dock and
   * shortcut-sheet state and the keyboard shortcuts, and wires the panels to the controllers in
   * `components/maker/`: `MakerSession` (document, undo/redo, analysis, selection), `MakerLibrary`
   * (IndexedDB library, import/export, unsaved guard), `MakerGestures` (canvas painting and
   * placement) and `MakerTools` (tool settings); `maker-overlay.ts` draws the document and editor
   * overlay. Selection-aware edits live in `maker-edits.ts`; pure scenario mutations in
   * `lib/editor-*.ts`, `lib/squads.ts` and `lib/unit-selection.ts`.
   */
  import { onMount } from 'svelte';
  import '../maker.css';
  import '../maker-panels.css';
  import { Battlefield } from '../lib/battlefield';
  import { BattleClient } from '../lib/client';
  import { copy, type EditorSession } from '../lib/editor';
  import { analysisCell } from '../lib/factions';
  import { formatFixed } from '../lib/format';
  import { hoverCard } from '../lib/hover-card';
  import type { ArmedOrderTool, PlanSlot } from '../lib/order-plan';
  import type { Point, ScenarioDocument } from '../lib/types';
  import { attachBattleKeyboard } from './battle-keyboard';
  import { placementGhost, placementHint } from './maker/maker-ghost';
  import { MakerGestures } from './maker/maker-gestures';
  import { MakerLibrary } from './maker/maker-library.svelte';
  import { drawMakerDocument } from './maker/maker-overlay';
  import { MakerSession } from './maker/maker-session.svelte';
  import { makerShortcutSections, makerShortcuts } from './maker/maker-shortcuts';
  import { MakerTools } from './maker/maker-tools.svelte';
  import MakerDialogs from './maker/MakerDialogs.svelte';
  import MakerHeader from './maker/MakerHeader.svelte';
  import MakerMapFrame from './maker/MakerMapFrame.svelte';
  import MakerRightDock from './maker/MakerRightDock.svelte';
  import MakerToolbar from './maker/MakerToolbar.svelte';
  import MakerToolSettings from './maker/MakerToolSettings.svelte';
  import { preferences } from './preferences.svelte';
  import ShortcutSheet from './skirmish/ShortcutSheet.svelte';

  interface Props {
    session: EditorSession | null;
    onSession: (session: EditorSession) => void;
    onTest: (document: ScenarioDocument) => void;
    onBack: () => void;
  }

  let { session: initialSession, onSession, onTest, onBack }: Props = $props();

  let battlefield = $state.raw<Battlefield | null>(null);
  let host = $state<HTMLElement>();
  /** The pointer's map position, for the placement ghost and the hover card. */
  let pointer = $state.raw<Point | null>(null);
  // Standing-plan recording for the selected group (schema v7, ADR 0024 §3).
  let planRecording = $state<PlanSlot | null>(null);
  let planTool = $state<ArmedOrderTool>('moveAdvance');
  let leftOpen = $state(preferences.value.docks.left);
  let rightOpen = $state(preferences.value.docks.right);
  let shortcutsOpen = $state(false);

  const tools = new MakerTools();
  const m = new MakerSession({
    settings: () => tools.saved,
    onSession: (s) => onSession(s),
    onReady: (catalog) => {
      tools.fitCatalog(catalog);
      void library.refresh();
    },
    onLoaded: () => battlefield?.fit(),
  });
  const library = new MakerLibrary(m);
  const gestures = new MakerGestures(m, () => tools.gestureTools(planRecording, planTool));

  const tool = $derived(m.session?.tool);
  const inspected = $derived(analysisCell(m.scenario, m.analysis, tools.inspectX, tools.inspectY));
  const readout = $derived.by(() => {
    if (!inspected || !m.catalog) return '';
    const surface = m.catalog.surfaces.find((s) => s.id === inspected.surface)?.name;
    return [
      `Cell ${tools.inspectX}, ${tools.inspectY}`,
      surface,
      `${formatFixed(inspected.elevation, 1)} m`,
      `movement ×${formatFixed(inspected.movementMultiplier, 2)}`,
      inspected.traversable ? 'traversable' : 'blocked',
    ].join(' · ');
  });
  /** Placing tools preview what a click puts down, unless a standing plan is being recorded. */
  const placing = $derived(planRecording === null);
  const hovered = $derived(
    tool === 'select' && pointer && m.scenario && m.catalog
      ? hoverCard(m.scenario, m.catalog, null, pointer)
      : null,
  );
  const hint = $derived(
    placing && m.catalog ? placementHint(m.catalog, tool, tools.placement) : null,
  );

  $effect(() => preferences.rememberDocks(leftOpen, rightOpen));

  $effect(() => {
    if (!m.selectedGroup) planRecording = null;
  });

  $effect(() => {
    const s = m.scenario;
    if (s && !s.factions.some((f) => f.id === tools.faction))
      tools.faction = s.factions[0]?.id ?? 0;
  });

  $effect(() => {
    if (battlefield) {
      drawMakerDocument(battlefield, m, gestures, {
        terrainOverlay: tools.terrainOverlay,
        brushRadius: tools.brushRadius,
      });
    }
  });

  // The selection box and the ghost of what the armed placing tool would put down.
  $effect(() => {
    const { scenario, catalog } = m;
    if (!battlefield) return;
    battlefield.setSelectionBox(m.selectionBox);
    battlefield.setGhost(
      scenario && catalog && placing
        ? placementGhost(scenario, catalog, tool, pointer, tools.placement)
        : null,
    );
  });

  onMount(() => {
    let active = true;
    if (initialSession) {
      m.session = initialSession;
      tools.restore(initialSession.settings);
    }
    const detachKeys = attachBattleKeyboard({
      battlefield: () => battlefield,
      onAction: makerShortcuts(
        m,
        {
          open: () => shortcutsOpen,
          setOpen: (open) => (shortcutsOpen = open),
        },
        library,
      ),
      blocked: () => shortcutsOpen,
    });
    void (async () => {
      try {
        if (!host) throw new Error('The map editor did not mount.');
        battlefield = new Battlefield(host, {
          onClick: () => {},
          onHover: (cx, cy) => {
            tools.inspectX = cx;
            tools.inspectY = cy;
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
      active = false;
      m.dispose();
      battlefield?.destroy();
    };
  });
  const isSlider = (event: Event) =>
    event.target instanceof HTMLInputElement && event.target.type === 'range';
</script>

<!-- A slider reports every movement (`input`), then `change` when it is let go; some browsers leave
     `change` out if it ends where it began, so the next press ends the drag as well. -->
<svelte:window onpointerdowncapture={() => m.endDrag()} onkeydowncapture={() => m.endDrag()} />
<main
  class="workspace shell maker"
  oninputcapture={(event) => {
    if (isSlider(event)) m.beginDrag();
  }}
  onchange={() => m.endDrag()}
>
  <MakerHeader
    name={m.doc?.name ?? ''}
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
  <div class="shell-body" class:left-closed={!leftOpen} class:right-closed={!rightOpen}>
    <aside class="dock dock-left maker-tools-dock" aria-label="Map Maker tools">
      {#if m.catalog && m.scenario && tool}
        <MakerToolbar {tool} onChangeTool={(next) => m.select(null, next)} />
        <MakerToolSettings
          catalog={m.catalog}
          scenario={m.scenario}
          {tool}
          {tools}
          onCoordinateAction={() => gestures.applyAt(Number(tools.x), Number(tools.y))}
        />
      {/if}
    </aside>
    <section class="stage">
      <MakerMapFrame
        bind:leftOpen
        bind:rightOpen
        bind:host
        width={m.scenario?.map.width ?? 0}
        height={m.scenario?.map.height ?? 0}
        {readout}
        hoverCard={hovered}
        placementHint={hint}
        onFit={() => battlefield?.fit()}
        onZoom={(factor) => battlefield?.zoomBy(factor)}
        onShortcuts={() => (shortcutsOpen = true)}
      />
      {#if m.error}<p role="alert" class="error">{m.error}</p>{/if}{#if m.analysisError}<p
          role="alert"
          class="error"
        >
          {m.analysisError}
        </p>{/if}
    </section>
    <aside class="dock dock-right maker-inspector" aria-label="Inspector">
      {#if m.catalog && m.session && m.scenario && m.doc}
        <MakerRightDock
          {m}
          {library}
          catalog={m.catalog}
          scenario={m.scenario}
          doc={m.doc}
          bind:planRecording
          bind:planTool
          onLocate={(point) => battlefield?.centerOn(point)}
        />
      {:else}<p class="dock-empty">Preparing MapMaker...</p>{/if}
    </aside>
  </div>
  <MakerDialogs
    showRename={library.renameId !== null}
    bind:renameValue={library.renameValue}
    showDelete={library.deleteId !== null}
    showUnsavedGuard={library.guardAction !== null}
    onConfirmRename={() => library.confirmRename()}
    onConfirmDelete={() => library.confirmDelete()}
    onSaveAndContinue={() => library.saveAndContinue()}
    onDiscardAndContinue={() => library.continueGuarded()}
    onCancel={() => library.cancelDialog()}
  />
  {#if shortcutsOpen}<ShortcutSheet
      sections={makerShortcutSections}
      onClose={() => (shortcutsOpen = false)}
    />{/if}
</main>
