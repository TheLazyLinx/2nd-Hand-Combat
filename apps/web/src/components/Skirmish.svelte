<script lang="ts">
  /**
   * Skirmish workspace (map-first): the deploy palette and terrain panel dock on the left, the
   * mission strip, tactical map and battle controls fill the centre, and the roster with the
   * selection's editor docks on the right. The battle lifecycle lives in the shared `LiveBattle`
   * (`live-battle.svelte.ts`), setup state in `skirmish/skirmish-setup.svelte.ts`, and deployment
   * gestures in `skirmish/skirmish-deploy.svelte.ts`, keyboard shortcuts in
   * `skirmish/skirmish-shortcuts.ts` (through `battle-keyboard.ts`, with camera and playback
   * keys); this component owns layout, the hover card and wiring.
   */
  import { onMount } from 'svelte';
  import { presetDocument } from '../lib/editor';
  import { analysisCell, cellReadout, factionName, unitDefinition } from '../lib/factions';
  import { squadDoctrineMarks } from '../lib/doctrine-marks';
  import { gunsOf } from '../lib/guns';
  import { hoverCard } from '../lib/hover-card';
  import { startBlocker } from '../lib/start-blocker';
  import type { ScenarioDocument } from '../lib/types';
  import { attachBattleKeyboard } from './battle-keyboard';
  import { LiveBattle } from './live-battle.svelte';
  import { pauseWhenHidden } from './pause-when-hidden';
  import { preferences } from './preferences.svelte';
  import StageHead from './StageHead.svelte';
  import DeployPalette from './skirmish/DeployPalette.svelte';
  import ShortcutSheet from './skirmish/ShortcutSheet.svelte';
  import ResultsModal from './ResultsModal.svelte';
  import SkirmishActionBar from './skirmish/SkirmishActionBar.svelte';
  import SkirmishMapFrame from './skirmish/SkirmishMapFrame.svelte';
  import SkirmishRosterDock from './skirmish/SkirmishRosterDock.svelte';
  import SkirmishSetupBar from './skirmish/SkirmishSetupBar.svelte';
  import TerrainPanel from './skirmish/TerrainPanel.svelte';
  import { SkirmishDeploy, type Deployable } from './skirmish/skirmish-deploy.svelte';
  import { SkirmishSetup } from './skirmish/skirmish-setup.svelte';
  import { skirmishShortcuts } from './skirmish/skirmish-shortcuts';

  interface Props {
    showHp?: boolean;
    /** Show a visible enemy's exact HP under fog of war. */
    exactEnemyHp?: boolean;
    initialDocument?: ScenarioDocument | null;
    /** A built-in scenario (`scenario:<id>`) to open on instead of the first map. */
    initialPreset?: string | null;
    onBack: () => void;
    returnToMaker?: boolean;
    /** Opens a document as a new unsaved Map Maker draft. */
    onOpenInMaker?: (document: ScenarioDocument) => void;
    /** Opens a pair of linked battles, which have a screen of their own. */
    onOpenOperation?: (id: string) => void;
  }

  let {
    showHp = true,
    exactEnemyHp = true,
    initialDocument = null,
    initialPreset = null,
    onBack,
    returnToMaker = false,
    onOpenInMaker,
    onOpenOperation,
  }: Props = $props();

  // Start from the saved preferences; docks the player changes are remembered.
  let leftOpen = $state(preferences.value.docks.left);
  let rightOpen = $state(preferences.value.docks.right);
  let host = $state<HTMLElement>();
  /** A palette entry being dragged toward the map. */
  let dragging = $state.raw<Deployable | null>(null);
  let shortcutsOpen = $state(false);

  const battle = new LiveBattle({
    onReady: (catalog) => setup.fromCatalog(catalog, initialDocument, initialPreset),
    onMapClick: (x, y) => setup.liveClick(x, y),
    onHover: (x, y) => {
      setup.inspectX = x;
      setup.inspectY = y;
    },
    onPointer: (point) => (deploy.pointer = point),
    onSecondaryClick: () => {
      if (battle.phase === 'setup') deploy.cancel();
    },
    onFrame: (frame) => {
      if (setup.selected !== null && frame.unitSummary(setup.selected) === null)
        setup.selected = null;
    },
    exactEnemyHp: () => exactEnemyHp,
  });
  battle.changeSpeed(preferences.value.defaultSpeed);
  battle.togglePauseOnContact(preferences.value.pauseOnContact);
  const setup = new SkirmishSetup(battle);
  const deploy = new SkirmishDeploy(setup, battle);

  const phase = $derived(battle.phase);
  const catalog = $derived(battle.catalog);
  const analysis = $derived(battle.analysis);
  const scenario = $derived(setup.scenario);
  const inspected = $derived(
    analysisCell(scenario, analysis, setup.inspectX, setup.inspectY, battle.snapshot?.terrainDelta),
  );
  const terrainReadout = $derived(
    cellReadout(catalog ?? null, inspected, setup.inspectX, setup.inspectY),
  );
  /** The selected squad's doctrine rings and summary, in setup. */
  const doctrineMarks = $derived(
    scenario && catalog && phase === 'setup'
      ? squadDoctrineMarks(scenario, analysis, catalog, setup.selection)
      : null,
  );
  /** The soldier or gun under the pointer, unless a placement or box selection is under way. */
  const hovered = $derived(
    scenario && catalog && deploy.pointer && !deploy.armed && !deploy.box
      ? hoverCard(scenario, catalog, phase === 'setup' ? null : battle.snapshot, deploy.pointer)
      : null,
  );
  const mapHint = $derived.by(() => {
    const armed = deploy.armed;
    if (armed && catalog) {
      const side = factionName(scenario?.factions ?? [], deploy.faction).toUpperCase();
      const what =
        armed.kind === 'squad'
          ? (catalog.squadTemplates.find((t) => t.id === armed.id)?.name ?? armed.id)
          : armed.kind === 'gun'
            ? (catalog.emplacedWeapons.find((d) => d.id === armed.id)?.name ?? armed.id)
            : unitDefinition(catalog, armed.id).name;
      return `PLACING ${side} ${what.toUpperCase()} · SHIFT KEEPS PLACING · R TURNS · ESC CANCELS`;
    }
    if (phase !== 'setup') return 'AUTONOMOUS COMBAT · CLICK A SOLDIER OR GUN TO INSPECT';
    if (doctrineMarks) return doctrineMarks.summary.toUpperCase();
    if (setup.selectedGun !== null) return 'DRAG THE GUN TO MOVE IT · R TURNS IT · DEL REMOVES IT';
    return 'CLICK OR BOX-SELECT · SHIFT/CTRL ADDS · DRAG TO MOVE · G FORMS A SQUAD';
  });

  $effect(() => {
    if (scenario && battle.client) battle.analyze(scenario);
  });

  $effect(() => {
    const s = scenario;
    if (s && !s.factions.some((f) => f.id === deploy.faction)) {
      deploy.faction = s.factions[0]?.id ?? 0;
    }
  });

  $effect(() => {
    const field = battle.battlefield;
    if (!field || !scenario || !catalog) return;
    field.update(
      scenario,
      battle.snapshot,
      setup.selectedSet,
      phase === 'running',
      catalog,
      { ...preferences.value.layers, showHp },
      analysis,
    );
  });

  // Setup takes map drags as deployment gestures; a live battle takes plain clicks.
  $effect(() => {
    const field = battle.battlefield;
    if (!field) return;
    field.setGestures(
      phase === 'setup'
        ? {
            onStart: (p, m) => deploy.gestureStart(p, m),
            onMove: (p) => deploy.gestureMove(p),
            onEnd: (p, m) => void deploy.gestureEnd(p, m),
            onCancel: () => deploy.gestureCancel(),
          }
        : null,
    );
  });

  $effect(() => {
    const field = battle.battlefield;
    if (!field) return;
    field.setGhost(phase === 'setup' ? deploy.ghost : null);
    field.setSelectionBox(phase === 'setup' ? deploy.box : null);
    field.setGunFocus(phase === 'setup' ? deploy.gunFocus : null);
    field.setDoctrineMarks(phase === 'setup' ? doctrineMarks : null);
  });

  $effect(() => {
    if (phase !== 'setup') deploy.arm(null);
  });

  $effect(() => battle.inspect(setup.selected));
  $effect(() => preferences.rememberDocks(leftOpen, rightOpen));

  function closeAll() {
    battle.close();
    setup.clear();
    deploy.arm(null);
  }

  function back() {
    closeAll();
    onBack();
  }

  function chooseMap(id: string) {
    const [kind, operation] = id.split(':');
    if (kind === 'operation' && !setup.canLeave()) return;
    deploy.arm(null);
    if (kind === 'operation') onOpenOperation?.(operation);
    else void setup.changeMap(id);
  }

  /** Hands the selected built-in scenario, with any doctrine edits, to Map Maker as a draft. */
  function openInMaker() {
    const builtIn = catalog?.scenarios.find((p) => `scenario:${p.id}` === setup.mapId);
    if (!builtIn || !scenario || !onOpenInMaker || phase !== 'setup' || battle.busy) return;
    onOpenInMaker(presetDocument(builtIn, scenario));
  }

  function dropOnMap(clientX: number, clientY: number) {
    const what = dragging;
    dragging = null;
    const point = battle.battlefield?.worldAt(clientX, clientY);
    if (what && point) void deploy.placeAt(point, false, what);
    deploy.arm(null);
  }

  const open = () => void battle.open(() => host);

  onMount(() => {
    const detachKeys = attachBattleKeyboard({
      battlefield: () => battle.battlefield,
      playback: battle,
      onAction: skirmishShortcuts({
        setup,
        deploy,
        inSetup: () => phase === 'setup',
        sheetOpen: () => shortcutsOpen,
        setSheetOpen: (open) => (shortcutsOpen = open),
      }),
      blocked: () => shortcutsOpen || battle.reportOpen,
    });
    const detachVisibility = pauseWhenHidden(battle);
    open();
    return () => {
      detachVisibility();
      detachKeys();
      closeAll();
    };
  });
</script>

<main class="workspace shell">
  <header class="topbar">
    <button class="back" onclick={back}>
      &larr; {returnToMaker ? 'Return to MapMaker' : 'Main menu'}
    </button>
    <div class="brand">2ND HAND <span>COMBAT</span> <em>/ SKIRMISH</em></div>
    <div class="top-status" data-testid="battle-status">
      <i></i>{phase === 'setup' ? 'SETUP' : phase.toUpperCase()}
    </div>
  </header>
  {#if phase === 'loading' || phase === 'error'}<div class="loading">
      <p class="eyebrow">FIELD OPERATIONS</p>
      <h2>{phase === 'loading' ? 'Preparing the field…' : 'Unable to prepare the field'}</h2>
      {#if battle.error}<p role="alert">{battle.error}</p>
        <button onclick={open}>Retry</button>{/if}<button class="text-button" onclick={back}>
        Back to menu
      </button>
    </div>{/if}
  <div
    class:hidden={phase === 'loading' || phase === 'error'}
    class="shell-body"
    class:left-closed={!leftOpen}
    class:right-closed={!rightOpen}
  >
    <aside class="dock dock-left" aria-label="Deployment and terrain">
      {#if setup.description}<p class="dock-description">{setup.description}</p>{/if}
      {#if catalog && scenario}
        {#if phase === 'setup'}
          <DeployPalette
            {catalog}
            {scenario}
            faction={deploy.faction}
            armed={deploy.armed}
            busy={battle.busy}
            onFaction={(f) => (deploy.faction = f)}
            onArm={(what) => deploy.arm(what)}
            formation={deploy.formation}
            formations={deploy.formations}
            onFormation={(f) => (deploy.formation = f)}
            onDragStart={(what) => {
              dragging = what;
              deploy.arm(what);
            }}
            onDragEnd={() => {
              if (dragging) deploy.arm(null);
              dragging = null;
            }}
            onPlaceAt={(x, y) => void deploy.placeAt({ x, y }, false)}
          />
        {/if}
        <TerrainPanel
          {catalog}
          {scenario}
          inspectX={setup.inspectX}
          inspectY={setup.inspectY}
          {inspected}
          onInspectChange={(x, y) => {
            setup.inspectX = x;
            setup.inspectY = y;
          }}
        />
      {/if}
    </aside>
    <section class="stage">
      <StageHead bind:leftOpen bind:rightOpen>
        {#if catalog && scenario}
          <SkirmishSetupBar
            {catalog}
            {scenario}
            saved={battle.saved}
            mapId={setup.mapId}
            description={setup.description}
            {phase}
            busy={battle.busy}
            viewer={setup.viewer}
            onFit={() => battle.battlefield?.fit()}
            onZoom={(factor) => battle.battlefield?.zoomBy(factor)}
            offerOperations={!!onOpenOperation}
            onChangeMap={chooseMap}
            onOpenInMaker={onOpenInMaker && !returnToMaker ? openInMaker : undefined}
            onViewerChange={(next) => setup.changeViewer(next)}
            onTimeLimitInput={(input) => setup.changeTimeLimitMinutes(input)}
            onToggleNoTimeLimit={(unlimited) => setup.toggleNoTimeLimit(unlimited)}
            onSeed={(seed) => setup.changeSeed(seed)}
          />
        {/if}
      </StageHead>
      <div class="stage-map">
        <SkirmishMapFrame
          {scenario}
          elapsed={battle.snapshot?.elapsed ?? null}
          setup={phase === 'setup'}
          running={phase === 'running'}
          behindRealTime={battle.behindRealTime}
          playbackSpeed={battle.playbackSpeed}
          defaultTimeLimit={catalog?.defaultTimeLimit ?? 600}
          hint={mapHint}
          {terrainReadout}
          onDragOver={phase === 'setup'
            ? (cx, cy) => (deploy.pointer = battle.battlefield?.worldAt(cx, cy) ?? null)
            : undefined}
          onDrop={phase === 'setup' ? dropOnMap : undefined}
          hoverCard={hovered}
          onShortcuts={() => (shortcutsOpen = true)}
          bind:host
        />
        {#if battle.error}<p class="error" role="alert">{battle.error}</p>{/if}
      </div>
      <SkirmishActionBar
        {phase}
        busy={battle.busy}
        canStart={!!analysis?.canStart}
        blockingIssue={startBlocker(analysis)}
        hasStarting={!!battle.starting}
        speed={battle.playbackSpeed}
        pauseOnContact={battle.pauseOnContact}
        autoPausedReason={battle.autoPausedReason}
        onStart={() => setup.start()}
        onPause={() => battle.pause()}
        onResume={() => battle.resume()}
        onEndBattle={() => battle.endBattle()}
        onReset={() => setup.reset()}
        canClear={!!scenario && (scenario.units.length > 0 || gunsOf(scenario).length > 0)}
        onClear={() => setup.clearForces()}
        canUndo={setup.history.canUndo}
        canRedo={setup.history.canRedo}
        onUndo={() => setup.travel('undo')}
        onRedo={() => setup.travel('redo')}
        onChangeSpeed={(speed) => battle.changeSpeed(speed)}
        onTogglePauseOnContact={(enabled) => battle.togglePauseOnContact(enabled)}
        onOpenReport={() => (battle.reportOpen = true)}
        reportOpen={battle.reportOpen}
      />
    </section>
    <SkirmishRosterDock {battle} {setup} {deploy} />
  </div>
  {#if shortcutsOpen}<ShortcutSheet {battle} onClose={() => (shortcutsOpen = false)} />{/if}
  {#if battle.result && battle.reportOpen}<ResultsModal
      result={battle.result}
      seed={battle.starting?.seed}
      factions={scenario?.factions ?? []}
      zones={scenario?.objectiveZones}
      zoneState={battle.snapshot?.objectives}
      lastKnown={!battle.viewerIsAllSeeing}
      onClose={() => (battle.reportOpen = false)}
      onReset={() => setup.reset()}
    />{/if}
</main>
