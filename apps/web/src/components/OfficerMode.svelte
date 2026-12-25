<script lang="ts">
  /**
   * Officer Mode workspace (ADR 0021 Part B, ADR 0024): the command briefing (scenario, faction,
   * starting commander and experience, All-seeing opt-in) and the battle screen. The battle
   * lifecycle lives in the shared `LiveBattle` (`live-battle.svelte.ts`) and order drafting in
   * `officer/officer-orders.svelte.ts`; this component owns the briefing choices and the
   * map-first layout: orders (or the briefing) dock left, with the squad strip, the map
   * fills the centre with its hover card and terrain readout (`officer/officer-map-view.svelte.ts`),
   * and `OfficerReportsDock` (Plan, Events and Inspect tabs) docks right. Keys: camera and playback
   * and the order tools, Esc and "?" (`officer/officer-shortcuts.ts`).
   */
  import { onMount } from 'svelte';
  import { attachBattleKeyboard } from './battle-keyboard';
  import { LiveBattle } from './live-battle.svelte';
  import { pauseWhenHidden } from './pause-when-hidden';
  import {
    defaultCommanderForFaction,
    officerMapHint,
    withCommanderExperience,
    withOfficerConfig,
  } from '../lib/officer-setup';
  import { draftRouteStops } from '../lib/order-plan';
  import { SEED_ERROR } from '../lib/seed';
  import { startBlocker } from '../lib/start-blocker';
  import type { Catalog, OfficerExperience, Scenario, Viewer } from '../lib/types';
  import { preferences } from './preferences.svelte';
  import StageHead from './StageHead.svelte';
  import OfficerBriefing from './officer/OfficerBriefing.svelte';
  import OfficerCommandPanel from './officer/OfficerCommandPanel.svelte';
  import OfficerMapFrame from './officer/OfficerMapFrame.svelte';
  import OfficerReportsDock from './officer/OfficerReportsDock.svelte';
  import { OfficerMapView } from './officer/officer-map-view.svelte';
  import { OfficerOrders } from './officer/officer-orders.svelte';
  import { officerShortcuts, officerShortcutSections } from './officer/officer-shortcuts';
  import OrderMessages from './officer/OrderMessages.svelte';
  import ResultsModal from './ResultsModal.svelte';
  import ShortcutSheet from './skirmish/ShortcutSheet.svelte';
  import SkirmishActionBar from './skirmish/SkirmishActionBar.svelte';

  interface Props {
    showHp?: boolean;
    /** Show a visible enemy's exact HP under fog of war. */
    exactEnemyHp?: boolean;
    onBack: () => void;
  }

  let { showHp = true, exactEnemyHp = true, onBack }: Props = $props();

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
    onMapClick: (x, y, modifiers) => orders.mapClick(x, y, modifiers),
    onHover: (x, y) => view.hover(x, y),
    onPointer: (point) => (view.pointer = point),
    refusalsAsOrderErrors: true,
    exactEnemyHp: () => exactEnemyHp,
  });
  battle.changeSpeed(preferences.value.defaultSpeed);
  battle.togglePauseOnContact(preferences.value.pauseOnContact);
  const orders = new OfficerOrders(battle, () => scenario);
  const view: OfficerMapView = new OfficerMapView(battle, () => scenario);
  /** Names of the squads Shift-clicked besides the recipient. */
  const alsoOrdering = $derived(
    orders.extraGroups.map((id) => scenario?.groups.find((g) => g.id === id)?.name ?? `#${id}`),
  );

  const officer = $derived(battle.officer);
  const phase = $derived(battle.phase);
  const mapHint = $derived(
    officerMapHint(
      phase === 'setup',
      orders.armedTool,
      orders.beatenRadius,
      orders.planRecording !== null,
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

  function changeSeed(seed: number | null) {
    battle.error = seed === null ? SEED_ERROR : '';
    if (scenario && seed !== null && phase === 'setup') scenario = { ...scenario, seed };
  }

  function changeScenarioKey(key: string) {
    const catalog = battle.catalog;
    if (!catalog || phase !== 'setup' || battle.busy) return;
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
    battle.battlefield?.setPlanPreview(draftRouteStops(orders.planDraft));
  });

  $effect(() => battle.inspect(orders.selectedUnitId));
  $effect(() => preferences.rememberDocks(leftOpen, rightOpen));

  /** What Rust's plan check depends on besides the draft: the live commander and his capacity. */
  const planCheckKey = $derived(
    officer
      ? `${officer.activeCommanderId}:${officer.maxQueueSteps}:${officer.maxContingencies}`
      : '',
  );
  $effect(() => {
    void planCheckKey;
    void orders.planDraft;
    void orders.targetGroups;
    if (battle.live) void orders.checkPlan();
  });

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

  const open = () => void battle.open(() => host);

  onMount(() => {
    // Camera and playback keys, then the order tools, Esc and "?".
    const detachKeys = attachBattleKeyboard({
      battlefield: () => battle.battlefield,
      playback: battle,
      onAction: officerShortcuts({
        orders,
        canOrder: () => battle.live && !ordersDisabled,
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
            commanderUnitId = id;
            syncOfficerSetup();
          }}
          onCommanderExperience={(exp) => (commanderExperience = exp)}
          onAllowAllSeeing={(allow) => {
            allowAllSeeingViewer = allow;
            syncOfficerSetup();
          }}
        />
      {:else if battle.catalog && scenario}
        <OfficerCommandPanel
          catalog={battle.catalog}
          {scenario}
          {officer}
          tick={battle.snapshot?.tick ?? 0}
          disabled={ordersDisabled}
          armedTool={orders.armedTool}
          selectedTarget={orders.selectedTarget}
          {alsoOrdering}
          stripRows={view.stripRows}
          extraGroups={orders.extraGroups}
          onToggleSquad={(id) => orders.toggleSquad(id)}
          onCenterSquad={(id) => view.centerOnSquad(id)}
          moveRoute={orders.moveRoute}
          beatenRadius={orders.beatenRadius}
          followGroupId={orders.followGroupId}
          followDistance={orders.followDistance}
          onSelectTool={(tool) => (orders.armedTool = tool)}
          onSelectTarget={(t) => orders.selectTarget(t)}
          onClearExtras={() => (orders.extraGroups = [])}
          onMoveRouteChange={(r) => (orders.moveRoute = r)}
          onBeatenRadiusChange={(r) => (orders.beatenRadius = r)}
          onFollowGroupChange={(g) => (orders.followGroupId = g)}
          onFollowDistanceChange={(d) => (orders.followDistance = d)}
          onIssueOrder={(order) => void orders.issue(order)}
        />
      {/if}
    </aside>

    <section class="stage">
      <StageHead bind:leftOpen bind:rightOpen>
        <span class="stage-title">
          {scenario?.map.width} × {scenario?.map.height} m · SEED {scenario?.seed}
        </span>
      </StageHead>
      {#if officer?.lastHandover}
        <div class="handover-banner" role="status" data-testid="officer-handover-banner">
          Command passed: #{officer.lastHandover.previousCommanderId} &rarr; #{officer.lastHandover
            .newCommanderId}
        </div>
      {/if}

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
      sections={officerShortcutSections}
      onClose={() => (view.sheetOpen = false)}
    />{/if}
</main>
