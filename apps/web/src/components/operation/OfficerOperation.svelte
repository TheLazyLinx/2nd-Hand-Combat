<script lang="ts">
  /**
   * Two linked battles (`Catalog.operations`) with the player in command: the briefing with the
   * choices about his officer, the first battle under his orders, the break in which he posts the
   * squads he has left, and the second battle under whoever commands by then. He can drag his squads
   * about before each, on the ground marked out for them (`officer/officer-gestures.svelte.ts`). The
   * stages live in `operation-battle.svelte.ts`, order drafting in `officer/officer-orders.svelte.ts`,
   * and the break is the one `OperationScreen` shows; this component owns layout and wiring.
   *
   * Invariants:
   * - His men have no plan of their own in either battle: they hold until he orders them.
   * - Orders, selections and drafts end with the battle they were made in.
   * - He sees what his officer knows, or everything if he allowed that in the briefing.
   */
  import { onMount, tick, untrack } from 'svelte';
  import { officerMapHint } from '../../lib/officer-setup';
  import type { CommandChoices } from '../../lib/operation-setup';
  import { SEED_ERROR } from '../../lib/seed';
  import type { Scenario } from '../../lib/types';
  import { attachBattleKeyboard } from '../battle-keyboard';
  import HandoverBanner from '../officer/HandoverBanner.svelte';
  import { OfficerGestures } from '../officer/officer-gestures.svelte';
  import { OfficerMapView } from '../officer/officer-map-view.svelte';
  import { OfficerOrders } from '../officer/officer-orders.svelte';
  import { officerShortcuts, officerShortcutSections } from '../officer/officer-shortcuts';
  import OfficerCommander from '../officer/OfficerCommander.svelte';
  import OfficerMapFrame from '../officer/OfficerMapFrame.svelte';
  import OfficerOrdersDock from '../officer/OfficerOrdersDock.svelte';
  import OfficerReportsDock from '../officer/OfficerReportsDock.svelte';
  import OrderMessages from '../officer/OrderMessages.svelte';
  import SquadGroups from '../officer/SquadGroups.svelte';
  import { pauseWhenHidden } from '../pause-when-hidden';
  import { preferences } from '../preferences.svelte';
  import ResultsModal from '../ResultsModal.svelte';
  import ShortcutSheet from '../skirmish/ShortcutSheet.svelte';
  import SkirmishActionBar from '../skirmish/SkirmishActionBar.svelte';
  import StageHead from '../StageHead.svelte';
  import { OperationBattle } from './operation-battle.svelte';
  import OperationBar, { INSPECT_BUTTON_ID } from './OperationBar.svelte';
  import OperationDock from './OperationDock.svelte';
  import OperationSummary from './OperationSummary.svelte';
  import RegroupOutcome from './RegroupOutcome.svelte';

  interface Props {
    operationId: string;
    showHp?: boolean;
    exactEnemyHp?: boolean;
    onBack: () => void;
  }

  let { operationId, showHp = true, exactEnemyHp = true, onBack }: Props = $props();

  let leftOpen = $state(preferences.value.docks.left);
  let rightOpen = $state(preferences.value.docks.right);
  let host = $state<HTMLElement>();
  let choices = $state.raw<CommandChoices>({
    commander: null,
    experience: null,
    allowAllSeeing: false,
    seed: 0,
  });
  let viewerMode = $state<'commander' | 'allSeeing'>('commander');
  /** Whose doctrine is open in the break. */
  let editing = $state<'side' | 'squad' | null>(null);

  const battle = new OperationBattle({
    onReady: (catalog) => {
      const preset = catalog.operations.find((o) => o.id === operationId) ?? null;
      battle.choose(preset);
      if (!preset) return;
      const allowAllSeeing = preset.setup.first.officerMode?.allowAllSeeingViewer ?? false;
      choose({ ...choices, allowAllSeeing, seed: preset.setup.first.seed });
      forgetOrders();
    },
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

  const phase = $derived(battle.phase);
  const catalog = $derived(battle.catalog);
  const setup = $derived(battle.setup);
  const stage = $derived(battle.stage);
  const report = $derived(battle.report);
  const preset = $derived(battle.preset);
  const officer = $derived(battle.officer);
  const unready = $derived(phase === 'loading' || phase === 'error' || !setup);
  /** The break is on screen, rather than the field of the battle before it. */
  const posting = $derived(stage === 'break' && !battle.inspecting && report !== null);
  /** The map shows the ground of the second battle. An operation that is over has none to show. */
  const planning = $derived(posting && battle.deployment !== null);
  const scenario: Scenario | null = $derived(
    planning ? battle.preview : (battle.second ?? setup?.first ?? null),
  );
  const orders = new OfficerOrders(battle, () => scenario);
  const view: OfficerMapView = new OfficerMapView(battle, () => scenario);
  const placement = $derived({
    faction: setup?.faction ?? 0,
    move: (groupIds: readonly number[], dx: number, dy: number) =>
      battle.moveSquads(groupIds, dx, dy),
  });
  const placing = $derived(planning || (stage === 'briefing' && phase === 'setup'));
  new OfficerGestures(
    battle,
    orders,
    () => scenario,
    () => (placing ? placement : null),
  );
  const ordersDisabled = $derived(phase === 'finished' || !officer?.activeCommanderId);
  const status = $derived(
    stage === 'break' ? 'REGROUP' : phase === 'setup' ? 'BRIEFING' : phase.toUpperCase(),
  );
  const hint = $derived(
    planning
      ? 'CLICK A SQUAD TO FIND ITS CARD, DRAG IT TO PLACE IT · SMALL SQUARES ARE RIFLE PITS'
      : officerMapHint(
          stage === 'briefing',
          orders.armedTool,
          orders.beatenRadius,
          orders.planRecording !== null,
        ),
  );

  $effect(() => {
    const field = battle.battlefield;
    if (!field || !view.drawn || !catalog) return;
    const layers = { ...preferences.value.layers, showHp };
    const frame = planning ? null : battle.snapshot;
    const running = phase === 'running';
    field.update(view.drawn, frame, orders.highlighted, running, catalog, layers, battle.analysis);
  });
  $effect(() => {
    const areas = planning ? report?.deploymentAreas : placing ? setup?.startAreas : [];
    const pits = planning ? (report?.pits ?? []) : [];
    battle.battlefield?.setPostingGround(areas?.length ? { areas, pits } : null);
  });
  $effect(() => {
    battle.battlefield?.setPlanPreview(battle.live ? orders.routes : []);
  });
  // The second map may lie elsewhere, so show all of it whenever the map changes.
  const map = $derived(scenario?.map);
  $effect(() => {
    if (!map) return;
    battle.battlefield?.fit();
    // For the terrain readout. Posting a squad changes the scenario but not its ground.
    if (battle.client) untrack(() => scenario && battle.analyze(scenario));
  });
  $effect(() => battle.inspect(orders.selectedUnitId));
  $effect(() => preferences.rememberDocks(leftOpen, rightOpen));
  $effect(() => {
    // The break is read in the docks, so it opens them.
    if (stage !== 'break') return;
    leftOpen = rightOpen = true;
    untrack(() => orders.selectTarget('nearby'));
  });

  function choose(next: CommandChoices) {
    choices = next;
    battle.command(next);
  }

  function changeSeed(seed: number | null) {
    battle.error = seed === null ? SEED_ERROR : '';
    if (seed !== null) choose({ ...choices, seed });
  }

  /** Nothing drafted, selected or watched in one battle is left for the next. */
  function forgetOrders() {
    viewerMode = 'commander';
    editing = null;
    const next = battle.second ?? battle.setup?.first;
    const groups = orders.squadGroups;
    if (next && battle.setup) orders.chooseDefaults(next, battle.setup.faction);
    orders.squadGroups = groups;
    orders.resetForBattle();
  }

  const pickCard = (id: number | null) =>
    orders.selectTarget(id === null ? 'nearby' : `group:${id}`);

  function begin() {
    battle.begin();
    forgetOrders();
  }

  async function goOn() {
    if (await battle.goOn()) forgetOrders();
  }

  function restart() {
    battle.restart();
    forgetOrders();
  }

  async function inspectField(on: boolean) {
    battle.inspecting = on;
    await tick();
    document.getElementById(INSPECT_BUTTON_ID)?.focus();
  }

  function switchViewer(next: 'commander' | 'allSeeing') {
    if (!officer || (next === 'allSeeing' && !officer.allowAllSeeingViewer)) return;
    viewerMode = next;
    battle.setViewer(
      next === 'allSeeing'
        ? { kind: 'allSeeing' }
        : { kind: 'commander', unitId: officer.activeCommanderId ?? 0 },
    );
  }

  function back() {
    battle.close();
    onBack();
  }

  const open = () => void battle.open(() => host);

  onMount(() => {
    const detachKeys = attachBattleKeyboard({
      battlefield: () => battle.battlefield,
      playback: battle,
      onAction: officerShortcuts({
        orders,
        canOrder: () => battle.live && !ordersDisabled,
        canPlace: () => placing,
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
    <button class="back" onclick={back}>&larr; Main menu</button>
    <div class="brand">
      2ND HAND <span>COMBAT / OFFICER MODE</span> <em>/ {preset?.name ?? 'OPERATION'}</em>
    </div>
    <div class="top-status" data-testid="officer-battle-status"><i></i>{status}</div>
  </header>
  {#if unready}<div class="loading">
      <p class="eyebrow">FIELD COMMAND</p>
      <h2>{phase === 'loading' ? 'Preparing command post…' : 'Unable to prepare the field'}</h2>
      {#if battle.error}<p role="alert">{battle.error}</p>
        <button onclick={open}>Retry</button>{/if}<button class="text-button" onclick={back}>
        Back to menu
      </button>
    </div>{/if}
  <div
    class:hidden={unready}
    class="shell-body"
    class:left-closed={!leftOpen}
    class:right-closed={!rightOpen}
  >
    <aside class="dock dock-left sidebar" aria-label={posting ? 'Situation' : 'Orders'}>
      {#if posting && setup && report}
        <RegroupOutcome {setup} {report} lostSquad={null} />
      {:else if stage === 'briefing' && catalog && preset && setup}
        <div class="sidebar-head">
          <p class="eyebrow">FIRST OF TWO BATTLES</p>
          <h2>{preset.name}</h2>
          <p class="brief" data-testid="operation-briefing">{preset.description}</p>
          <p>Your men wait for your orders. Nobody moves until you send word.</p>
        </div>
        <section class="editor" data-testid="officer-setup">
          <OfficerCommander
            {catalog}
            scenario={setup.first}
            playerFaction={setup.faction}
            commanderUnitId={choices.commander}
            allowAllSeeingViewer={choices.allowAllSeeing}
            commanderExperience={choices.experience}
            onSeed={changeSeed}
            onCommander={(commander) => choose({ ...choices, commander })}
            onAllowAllSeeing={(allowAllSeeing) => choose({ ...choices, allowAllSeeing })}
            onCommanderExperience={(experience) => choose({ ...choices, experience })}
          />
        </section>
        <SquadGroups {orders} scenario={setup.first} />
      {:else if scenario}
        <OfficerOrdersDock {battle} {orders} {view} {scenario} disabled={ordersDisabled} />
      {/if}
    </aside>

    <section class="stage">
      <StageHead bind:leftOpen bind:rightOpen>
        <span class="stage-title">
          {scenario?.map.width} × {scenario?.map.height} m · SEED {setup?.first.seed}
        </span>
      </StageHead>
      {#if battle.live}<HandoverBanner {battle} {scenario} />{/if}
      <OfficerMapFrame
        {scenario}
        elapsed={planning ? null : (battle.snapshot?.elapsed ?? null)}
        briefing={stage === 'briefing' || planning}
        running={phase === 'running'}
        behindRealTime={battle.behindRealTime}
        playbackSpeed={battle.playbackSpeed}
        viewerMode={view.briefingAllSeeing ? 'allSeeing' : planning ? 'commander' : viewerMode}
        allowAllSeeing={!!officer?.allowAllSeeingViewer}
        {hint}
        terrainReadout={view.terrainReadout}
        hoverCard={view.card}
        onShortcuts={() => (view.sheetOpen = true)}
        bind:host
        onFit={() => battle.battlefield?.fit()}
        onZoom={(factor) => battle.battlefield?.zoomBy(factor)}
        onSwitchViewer={switchViewer}
      />
      <OrderMessages {battle} />
      {#if stage === 'briefing' || stage === 'break'}
        <OperationBar
          {stage}
          busy={battle.busy || (stage === 'break' && !report && !battle.error)}
          canGoOn={battle.deployment !== null}
          inspecting={battle.inspecting}
          onBegin={begin}
          onInspect={(on) => void inspectField(on)}
          onRestart={restart}
          onGoOn={() => void goOn()}
        />
      {:else}
        <SkirmishActionBar
          {phase}
          busy={battle.busy}
          canStart={false}
          hasStarting={!!battle.starting}
          speed={battle.playbackSpeed}
          pauseOnContact={battle.pauseOnContact}
          autoPausedReason={battle.autoPausedReason}
          onStart={() => undefined}
          onPause={() => battle.pause()}
          onResume={() => battle.resume()}
          onEndBattle={() => battle.endBattle()}
          onReset={restart}
          onChangeSpeed={(speed) => battle.changeSpeed(speed)}
          onTogglePauseOnContact={(enabled) => battle.togglePauseOnContact(enabled)}
          onOpenReport={() => (battle.reportOpen = true)}
          reportOpen={battle.reportOpen}
        />
      {/if}
    </section>

    {#if posting}
      <OperationDock
        {battle}
        {scenario}
        {posting}
        selection={[]}
        bind:squad={() => orders.planGroupId, pickCard}
        bind:editing
      />
    {:else}
      <!-- Each battle has a log of its own, with nothing read. -->
      {#key battle.second}
        <OfficerReportsDock {battle} {orders} {scenario} disabled={ordersDisabled} />
      {/key}
    {/if}
  </div>
  {#if setup && report && battle.result && battle.reportOpen}<ResultsModal
      result={battle.result}
      factions={setup.first.factions}
      zones={setup.second.objectiveZones}
      zoneState={battle.snapshot?.objectives}
      lastKnown={!battle.viewerIsAllSeeing}
      resetLabel="Restart from the briefing"
      onClose={() => (battle.reportOpen = false)}
      onReset={restart}
    >
      <OperationSummary {setup} {report} result={battle.result} frame={battle.snapshot} />
    </ResultsModal>{/if}
  {#if view.sheetOpen}<ShortcutSheet
      sections={officerShortcutSections}
      onClose={() => (view.sheetOpen = false)}
    />{/if}
</main>

<style>
  .brief {
    margin: 0 0 8px;
    font-size: 12px;
    line-height: 1.5;
  }
</style>
