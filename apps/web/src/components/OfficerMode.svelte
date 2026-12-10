<script lang="ts">
  /**
   * Officer Mode workspace (ADR 0021 Part B, ADR 0024): the command briefing (scenario, faction,
   * starting commander and experience, All-seeing opt-in) and the battle screen. The battle
   * lifecycle lives in the shared `LiveBattle` (`live-battle.svelte.ts`) and order drafting in
   * `officer/officer-orders.svelte.ts`; this component owns the briefing choices and the layout.
   */
  import { onMount } from 'svelte';
  import { LiveBattle } from './live-battle.svelte';
  import { inventoryPending, liveUnitState } from '../lib/live-frame';
  import {
    defaultCommanderForFaction,
    defaultSquadChoice,
    officerMapHint,
    withCommanderExperience,
    withOfficerConfig,
  } from '../lib/officer-setup';
  import { draftRouteStops, planCaps } from '../lib/order-plan';
  import type { Catalog, OfficerExperience, Scenario, Viewer } from '../lib/types';
  import Results from './Results.svelte';
  import OfficerBriefing from './officer/OfficerBriefing.svelte';
  import OfficerCommandPanel from './officer/OfficerCommandPanel.svelte';
  import OfficerEventLog from './officer/OfficerEventLog.svelte';
  import OfficerMapFrame from './officer/OfficerMapFrame.svelte';
  import OfficerPlanBuilder from './officer/OfficerPlanBuilder.svelte';
  import { OfficerOrders } from './officer/officer-orders.svelte';
  import LiveUnitStatus from './skirmish/LiveUnitStatus.svelte';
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
  let terrainOverlay = $state(true);
  let host = $state<HTMLElement>();

  const battle = new LiveBattle({
    onReady: chooseDefaultScenario,
    onMapClick: (x, y) => orders.mapClick(x, y),
    liveErrorsAsOrderErrors: true,
    exactEnemyHp: () => exactEnemyHp,
  });
  const orders = new OfficerOrders(battle);

  const officer = $derived(battle.officer);
  const phase = $derived(battle.phase);
  const selectedUnit = $derived(
    scenario?.units.find((u) => u.id === orders.selectedUnitId) ?? null,
  );
  const selectedState = $derived(
    liveUnitState(
      battle.snapshot,
      orders.selectedUnitId,
      battle.inspectedInventory,
      battle.inspectedContacts,
    ),
  );
  const selectedInventoryPending = $derived(
    inventoryPending(battle.snapshot, orders.selectedUnitId, battle.inspectedInventory),
  );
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
    allowAllSeeingViewer = false;
    commanderExperience = null;
    ({ target: orders.selectedTarget, followGroupId: orders.followGroupId } = defaultSquadChoice(
      next,
      fId,
    ));
    scenario = withOfficerConfig(next, fId, commanderUnitId, false);
  }

  function syncOfficerSetup() {
    if (!scenario || phase !== 'setup') return;
    scenario = withOfficerConfig(scenario, playerFaction, commanderUnitId, allowAllSeeingViewer);
  }

  function changePlayerFaction(nextFaction: number) {
    if (!scenario || phase !== 'setup') return;
    playerFaction = nextFaction;
    commanderUnitId = defaultCommanderForFaction(scenario, nextFaction);
    ({ target: orders.selectedTarget, followGroupId: orders.followGroupId } = defaultSquadChoice(
      scenario,
      nextFaction,
    ));
    syncOfficerSetup();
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
    if (!battlefield || !scenario || !catalog) return;
    battlefield.update(
      scenario,
      battle.snapshot,
      orders.selectedUnitId,
      showHp,
      phase === 'running',
      catalog,
      terrainOverlay,
      battle.analysis,
    );
  });

  $effect(() => {
    battle.battlefield?.setPlanPreview(draftRouteStops(orders.planDraft));
  });

  $effect(() => battle.inspect(orders.selectedUnitId));

  /** What Rust's plan check depends on besides the draft: the live commander and his capacity. */
  const planCheckKey = $derived(
    officer
      ? `${officer.activeCommanderId}:${officer.maxQueueSteps}:${officer.maxContingencies}`
      : '',
  );
  $effect(() => {
    void planCheckKey;
    void orders.planDraft;
    void orders.planGroupId;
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

  function reset() {
    const restored = battle.reset();
    if (!restored) return;
    scenario = restored;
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
    open();
    return () => battle.close();
  });
</script>

<main class="workspace">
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
      <h2>{phase === 'loading' ? 'Preparing command post…' : 'Unable to start Officer Mode'}</h2>
      {#if battle.error}<p role="alert">{battle.error}</p>
        <button onclick={open}>Retry</button>{/if}
      <button class="text-button" onclick={onBack}>Back to menu</button>
    </div>
  {/if}

  <div class:hidden={phase === 'loading' || phase === 'error'} class="battle-layout">
    <section class="field-column">
      <div class="field-heading">
        <div>
          <p class="eyebrow">OPERATION / OFFICER MODE (COMMANDER POV)</p>
          <h1>Field Command<span class="period">.</span></h1>
        </div>
        <div class="field-meta">
          {scenario?.map.width} × {scenario?.map.height} <span> / </span> SEED {scenario?.seed}
        </div>
      </div>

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
        {viewerMode}
        allowAllSeeing={!!officer?.allowAllSeeingViewer}
        hint={mapHint}
        bind:host
        bind:terrainOverlay
        onFit={() => battle.battlefield?.fit()}
        onZoom={(f) => battle.battlefield?.zoomBy(f)}
        onSwitchViewer={switchViewer}
      />

      {#if battle.orderNotice}<p class="order-notice" data-testid="officer-order-notice">
          {battle.orderNotice}
        </p>{/if}
      {#if battle.orderError}<p class="error" role="alert" data-testid="officer-order-error">
          {battle.orderError}
        </p>{/if}
      {#if battle.error}<p class="error" role="alert">{battle.error}</p>{/if}

      <SkirmishActionBar
        {phase}
        busy={battle.busy}
        canStart={!!battle.analysis?.canStart && scenario !== null}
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
      />

      {#if battle.result}<Results result={battle.result} factions={scenario?.factions ?? []} />{/if}
    </section>

    <aside class="sidebar">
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
          moveRoute={orders.moveRoute}
          beatenRadius={orders.beatenRadius}
          followGroupId={orders.followGroupId}
          followDistance={orders.followDistance}
          onSelectTool={(tool) => (orders.armedTool = tool)}
          onSelectTarget={(t) => orders.selectTarget(t)}
          onMoveRouteChange={(r) => (orders.moveRoute = r)}
          onBeatenRadiusChange={(r) => (orders.beatenRadius = r)}
          onFollowGroupChange={(g) => (orders.followGroupId = g)}
          onFollowDistanceChange={(d) => (orders.followDistance = d)}
          onIssueOrder={(order) => void battle.issueOrder(order)}
        />
        <OfficerPlanBuilder
          {scenario}
          caps={planCaps(officer)}
          capsNote={officer
            ? `${officer.commanderExperience} commander: up to ${planCaps(officer).steps} step(s) and ${planCaps(officer).branches} contingency plan(s).`
            : null}
          recordHint="arm Move, Hold, Charge, Rally or Beaten Zone and click the map for each step."
          groupId={orders.planGroupId}
          disabled={ordersDisabled}
          draft={orders.planDraft}
          recording={orders.planRecording}
          onDraftChange={(d) => (orders.planDraft = d)}
          onRecordingChange={(slot) => (orders.planRecording = slot)}
          issues={orders.planRefusal ? [orders.planRefusal] : []}
          checking={orders.planChecking}
          onSend={() => void orders.sendPlan()}
        />
        <OfficerEventLog catalog={battle.catalog} {scenario} {officer} />
        {#if selectedUnit && selectedState}
          <LiveUnitStatus
            catalog={battle.catalog}
            unit={selectedUnit}
            state={selectedState}
            inventoryPending={selectedInventoryPending}
          />
        {/if}
      {/if}
    </aside>
  </div>
</main>

<style>
  .handover-banner {
    background: #6b3b24;
    color: #f6e3ad;
    border: 1px solid #c56d42;
    padding: 8px 12px;
    font-size: 12px;
    font-weight: 700;
    margin-bottom: 10px;
  }
  .order-notice {
    margin-top: 8px;
    font-size: 12px;
    color: #36573a;
    font-weight: 600;
  }
</style>
