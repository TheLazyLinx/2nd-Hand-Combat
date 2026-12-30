<script lang="ts">
  /** Officer Mode briefing, battle and dock layout. Only local choices can be undone. */
  import { onMount } from 'svelte';
  import { acceptsPlacement } from './accept-placement';
  import { attachBattleKeyboard } from './battle-keyboard';
  import { LiveBattle } from './live-battle.svelte';
  import { pauseWhenHidden } from './pause-when-hidden';
  import {
    defaultCommanderForFaction,
    officerMapHint,
    withCommanderExperience,
    withOfficerConfig,
  } from '../lib/officer-setup';
  import { SEED_ERROR } from '../lib/seed';
  import { withSquadsMoved } from '../lib/squad-placement';
  import { startBlocker } from '../lib/start-blocker';
  import type { Catalog, OfficerExperience, Scenario, Viewer } from '../lib/types';
  import { preferences } from './preferences.svelte';
  import StageHead from './StageHead.svelte';
  import HandoverBanner from './officer/HandoverBanner.svelte';
  import OfficerBriefing from './officer/OfficerBriefing.svelte';
  import OfficerMapFrame from './officer/OfficerMapFrame.svelte';
  import OfficerOrdersDock from './officer/OfficerOrdersDock.svelte';
  import OfficerReportsDock from './officer/OfficerReportsDock.svelte';
  import { OfficerGestures } from './officer/officer-gestures.svelte';
  import { OfficerMapView } from './officer/officer-map-view.svelte';
  import { OfficerOrders } from './officer/officer-orders.svelte';
  import { officerShortcuts, officerShortcutSections } from './officer/officer-shortcuts';
  import OrderMessages from './officer/OrderMessages.svelte';
  import SquadGroups from './officer/SquadGroups.svelte';
  import ResultsModal from './ResultsModal.svelte';
  import ShortcutSheet from './skirmish/ShortcutSheet.svelte';
  import SkirmishActionBar from './skirmish/SkirmishActionBar.svelte';

  interface Props {
    showHp?: boolean;
    /** Show a visible enemy's exact HP under fog of war. */
    exactEnemyHp?: boolean;
    /** Opens the linked battles `Catalog.operations` lists under this ID. */
    onOpenOperation: (id: string) => void;
    onBack: () => void;
  }

  let { showHp = true, exactEnemyHp = true, onOpenOperation, onBack }: Props = $props();

  // Briefing choices; `scenario` carries them in its `officerMode` block.
  let scenario = $state.raw<Scenario | null>(null);
  let scenarioKey = $state('');
  let playerFaction = $state(0);
  let commanderUnitId = $state<number | null>(null);
  let allowAllSeeingViewer = $state(false);
  let commanderExperience = $state<OfficerExperience | null>(null);
  let viewerMode = $state<'commander' | 'allSeeing'>('commander');
  // Start from the saved preferences; docks the player changes are remembered.
  let leftOpen = $state(preferences.value.docks.left);
  let rightOpen = $state(preferences.value.docks.right);
  let host = $state<HTMLElement>();

  const battle = new LiveBattle({
    onReady: chooseDefaultScenario,
    // While he can do anything there, `OfficerGestures` has the left button.
    onMapClick: (x, y) => orders.inspectAt(x, y),
    onSecondaryClick: (point, modifiers) => orders.rightClick(point, modifiers),
    onHover: (x, y) => view.hover(x, y),
    onPointer: (point) => (view.pointer = point),
    refusalsAsOrderErrors: true,
    exactEnemyHp: () => exactEnemyHp,
  });
  battle.changeSpeed(preferences.value.defaultSpeed);
  battle.togglePauseOnContact(preferences.value.pauseOnContact);
  const orders = new OfficerOrders(battle, () => scenario);
  const view: OfficerMapView = new OfficerMapView(battle, () => scenario);

  const placement = $derived({ faction: playerFaction, move: moveSquads });
  new OfficerGestures(
    battle,
    orders,
    () => scenario,
    () => (phase === 'setup' ? placement : null),
  );

  const officer = $derived(battle.officer);
  const phase = $derived(battle.phase);
  const mapHint = $derived(
    officerMapHint(
      phase === 'setup',
      orders.armedTool,
      orders.beatenRadius,
      orders.planRecording !== null,
      orders.selectedTarget === 'none',
    ),
  );
  const ordersDisabled = $derived(phase === 'finished' || !officer?.activeCommanderId);

  function chooseDefaultScenario(catalog: Catalog) {
    const preferred =
      catalog.scenarios.find((s) => s.id === 'bois-le-comte-1914') ?? catalog.scenarios[0];
    if (!preferred) return;
    scenarioKey = `scenario:${preferred.id}`;
    applyScenarioSelection(structuredClone(preferred.scenario));
  }

  function applyScenarioSelection(next: Scenario) {
    const fId = next.officerMode?.playerFaction ?? next.factions[0]?.id ?? 0;
    playerFaction = fId;
    commanderUnitId = next.officerMode?.commanderUnitId ?? defaultCommanderForFaction(next, fId);
    allowAllSeeingViewer = next.officerMode?.allowAllSeeingViewer ?? false;
    commanderExperience = null;
    orders.chooseDefaults(next, fId);
    scenario = withOfficerConfig(next, fId, commanderUnitId, allowAllSeeingViewer);
  }

  function remember(label: string) {
    battle.edits.save(
      label,
      () => ({ scenario, commanderUnitId, commanderExperience, allowAllSeeingViewer }),
      (saved) => {
        ({ scenario, commanderUnitId, commanderExperience, allowAllSeeingViewer } = saved);
        battle.error = '';
      },
    );
  }

  function syncOfficerSetup() {
    if (!scenario || phase !== 'setup') return;
    scenario = withOfficerConfig(scenario, playerFaction, commanderUnitId, allowAllSeeingViewer);
  }

  function changePlayerFaction(nextFaction: number) {
    if (!scenario || phase !== 'setup') return;
    playerFaction = nextFaction;
    commanderUnitId = defaultCommanderForFaction(scenario, nextFaction);
    orders.chooseDefaults(scenario, nextFaction);
    syncOfficerSetup();
  }

  /** Drags squads to where they start. Nobody moves if Rust finds no room for one of them. */
  async function moveSquads(groupIds: readonly number[], dx: number, dy: number) {
    if (!scenario) return;
    const accepted = await acceptsPlacement(battle, withSquadsMoved(scenario, groupIds, dx, dy));
    if (accepted) {
      remember('squad placement');
      scenario = withSquadsMoved(scenario, groupIds, dx, dy);
    }
  }

  function changeSeed(seed: number | null) {
    battle.error = seed === null ? SEED_ERROR : '';
    if (scenario && seed !== null && scenario.seed !== seed && phase === 'setup') {
      remember('seed change');
      scenario = { ...scenario, seed };
    }
  }

  function changeScenarioKey(key: string) {
    const catalog = battle.catalog;
    if (!catalog || phase !== 'setup' || battle.busy) return;
    const [kind, id] = key.split(':');
    if (kind === 'operation') return onOpenOperation(id);
    const builtIn = catalog.scenarios.find((s) => `scenario:${s.id}` === key);
    const entry = battle.saved.find((s) => `saved:${s.id}` === key);
    const next = builtIn?.scenario ?? entry?.document.scenario;
    if (!next) return;
    scenarioKey = key;
    applyScenarioSelection(structuredClone(next));
  }

  $effect(() => {
    if (scenario && battle.client && phase === 'setup') battle.analyze(scenario);
  });

  $effect(() => {
    const { battlefield, catalog } = battle;
    if (!battlefield || !view.drawn || !catalog) return;
    battlefield.update(
      view.drawn,
      battle.snapshot,
      orders.highlighted,
      phase === 'running',
      catalog,
      { ...preferences.value.layers, showHp },
      battle.analysis,
    );
  });

  $effect(() => {
    battle.battlefield?.setPlanPreview(orders.routes);
  });

  $effect(() => battle.inspect(orders.selectedUnitId));
  $effect(() => preferences.rememberDocks(leftOpen, rightOpen));

  async function start() {
    if (!scenario) return;
    const configured = withOfficerConfig(
      scenario,
      playerFaction,
      commanderUnitId,
      allowAllSeeingViewer,
    );
    const candidate = structuredClone(
      withCommanderExperience(configured, playerFaction, commanderUnitId, commanderExperience),
    );
    if (!(await battle.start(candidate))) return;
    viewerMode = 'commander';
    orders.resetForBattle();
  }

  /** Back to the briefing with every choice as it was, not as `start` worked it into the scenario. */
  function reset() {
    if (!battle.reset()) return;
    viewerMode = 'commander';
    orders.resetForBattle();
  }

  function switchViewer(next: 'commander' | 'allSeeing') {
    if (!officer || (next === 'allSeeing' && !officer.allowAllSeeingViewer)) return;
    viewerMode = next;
    const viewer: Viewer =
      next === 'allSeeing'
        ? { kind: 'allSeeing' }
        : { kind: 'commander', unitId: officer.activeCommanderId ?? commanderUnitId ?? 0 };
    battle.setViewer(viewer);
  }

  const activeEdits = $derived(phase === 'setup' || battle.live ? battle.edits : null);
  const open = () => void battle.open(() => host);

  onMount(() => {
    // Camera and playback keys, then the order tools, Esc and "?".
    const detachKeys = attachBattleKeyboard({
      battlefield: () => battle.battlefield,
      playback: battle,
      edits: () => activeEdits,
      onAction: officerShortcuts({
        orders,
        canOrder: () => battle.live && !ordersDisabled,
        canPlace: () => phase === 'setup',
        sheetOpen: () => view.sheetOpen,
        setSheetOpen: (open) => (view.sheetOpen = open),
      }),
      blocked: () => view.sheetOpen || battle.reportOpen,
    });
    const detachVisibility = pauseWhenHidden(battle);
    open();
    return () => {
      detachVisibility();
      detachKeys();
      battle.close();
    };
  });
</script>

<main class="workspace shell">
  <header class="topbar">
    <button
      class="back"
      onclick={() => {
        battle.close();
        onBack();
      }}
    >
      &larr; Main menu
    </button>
    <div class="brand">2ND HAND <span>COMBAT / OFFICER MODE</span></div>
    <div class="top-status" data-testid="officer-battle-status">
      <i></i>{phase === 'setup' ? 'BRIEFING' : phase.toUpperCase()}
    </div>
  </header>

  {#if phase === 'loading' || phase === 'error'}
    <div class="loading">
      <p class="eyebrow">FIELD COMMAND</p>
      <h2>
        {phase === 'loading'
          ? 'Preparing command post…'
          : battle.snapshot
            ? 'The battle stopped unexpectedly'
            : 'Unable to start Officer Mode'}
      </h2>
      {#if battle.error}<p role="alert">{battle.error}</p>
        <button onclick={open}>Retry</button>{/if}
      <button class="text-button" onclick={onBack}>Back to menu</button>
    </div>
  {/if}

  <div
    class:hidden={phase === 'loading' || phase === 'error'}
    class="shell-body"
    class:left-closed={!leftOpen}
    class:right-closed={!rightOpen}
  >
    <aside class="dock dock-left sidebar" aria-label="Orders">
      {#if phase === 'setup' && battle.catalog && scenario}
        <OfficerBriefing
          catalog={battle.catalog}
          saved={battle.saved}
          {scenario}
          {scenarioKey}
          {playerFaction}
          {commanderUnitId}
          {allowAllSeeingViewer}
          {commanderExperience}
          onScenarioKey={changeScenarioKey}
          onSeed={changeSeed}
          onFaction={changePlayerFaction}
          onCommander={(id) => {
            remember('commander choice');
            commanderUnitId = id;
            syncOfficerSetup();
          }}
          onCommanderExperience={(exp) => {
            remember('commander experience');
            commanderExperience = exp;
          }}
          onAllowAllSeeing={(allow) => {
            remember('viewer setting');
            allowAllSeeingViewer = allow;
            syncOfficerSetup();
          }}
        />
        <SquadGroups {orders} {scenario} />
      {:else if battle.catalog && scenario}
        <OfficerOrdersDock {battle} {orders} {view} {scenario} disabled={ordersDisabled} />
      {/if}
    </aside>

    <section class="stage">
      <StageHead bind:leftOpen bind:rightOpen edits={activeEdits}>
        <span class="stage-title">
          {scenario?.map.width} × {scenario?.map.height} m · SEED {scenario?.seed}
        </span>
      </StageHead>
      <HandoverBanner {battle} {scenario} />

      <OfficerMapFrame
        {scenario}
        elapsed={battle.snapshot?.elapsed ?? null}
        briefing={phase === 'setup'}
        running={phase === 'running'}
        behindRealTime={battle.behindRealTime}
        playbackSpeed={battle.playbackSpeed}
        viewerMode={view.briefingAllSeeing ? 'allSeeing' : viewerMode}
        allowAllSeeing={!!officer?.allowAllSeeingViewer}
        hint={mapHint}
        terrainReadout={view.terrainReadout}
        hoverCard={view.card}
        onShortcuts={() => (view.sheetOpen = true)}
        bind:host
        onFit={() => battle.battlefield?.fit()}
        onZoom={(f) => battle.battlefield?.zoomBy(f)}
        onSwitchViewer={switchViewer}
      />

      <OrderMessages {battle} />

      <SkirmishActionBar
        {phase}
        busy={battle.busy}
        canStart={!!battle.analysis?.canStart && scenario !== null}
        blockingIssue={startBlocker(battle.analysis)}
        hasStarting={!!battle.starting}
        speed={battle.playbackSpeed}
        pauseOnContact={battle.pauseOnContact}
        autoPausedReason={battle.autoPausedReason}
        onStart={start}
        onPause={() => battle.pause()}
        onResume={() => battle.resume()}
        onEndBattle={() => battle.endBattle()}
        onReset={reset}
        onChangeSpeed={(speed) => battle.changeSpeed(speed)}
        onTogglePauseOnContact={(enabled) => battle.togglePauseOnContact(enabled)}
        onOpenReport={() => (battle.reportOpen = true)}
        reportOpen={battle.reportOpen}
      />
    </section>

    <OfficerReportsDock {battle} {orders} {scenario} disabled={ordersDisabled} />
  </div>
  {#if battle.result && battle.reportOpen}<ResultsModal
      result={battle.result}
      seed={battle.starting?.seed}
      factions={scenario?.factions ?? []}
      zones={scenario?.objectiveZones}
      zoneState={battle.snapshot?.objectives}
      lastKnown={!battle.viewerIsAllSeeing}
      onClose={() => (battle.reportOpen = false)}
      onReset={reset}
    />{/if}
  {#if view.sheetOpen}<ShortcutSheet
      {battle}
      sections={officerShortcutSections}
      onClose={() => (view.sheetOpen = false)}
    />{/if}
</main>
