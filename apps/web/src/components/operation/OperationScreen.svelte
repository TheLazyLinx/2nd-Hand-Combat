<script lang="ts">
  /**
   * Two linked battles (`Catalog.operations`): the briefing with its plans, the first battle, the
   * break in which the player posts the squads he has left, and the second battle, all on one
   * map-first screen. The squads fight on their own: it gives no orders. `OfficerOperation` is the
   * same operation with the player in command.
   * The battle and its stages live in `operation-battle.svelte.ts`, what the break means in
   * `lib/regroup.ts`; this component owns layout, selection and wiring.
   *
   * Invariant: none of Skirmish's tools to add, remove or equip men are here, so the force that
   * fights the second battle is the one the first left.
   */
  import { onMount, tick } from 'svelte';
  import { livePick } from '../../lib/live-frame';
  import { briefingScenario, squadAt } from '../../lib/regroup';
  import { SEED_ERROR } from '../../lib/seed';
  import type { Viewer } from '../../lib/types';
  import { PICK_RADIUS_M } from '../../lib/unit-selection';
  import { attachBattleKeyboard } from '../battle-keyboard';
  import { pauseWhenHidden } from '../pause-when-hidden';
  import { preferences } from '../preferences.svelte';
  import ResultsModal from '../ResultsModal.svelte';
  import SkirmishActionBar from '../skirmish/SkirmishActionBar.svelte';
  import SkirmishMapFrame from '../skirmish/SkirmishMapFrame.svelte';
  import StageHead from '../StageHead.svelte';
  import { OperationBattle } from './operation-battle.svelte';
  import OperationBar, { INSPECT_BUTTON_ID } from './OperationBar.svelte';
  import OperationDock from './OperationDock.svelte';
  import OperationPlans from './OperationPlans.svelte';
  import OperationStrip from './OperationStrip.svelte';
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
  let viewer = $state.raw<Viewer>({ kind: 'allSeeing' });
  let selection = $state.raw<number[]>([]);
  /** The squad picked in the briefing or the break. */
  let squad = $state<number | null>(null);
  /** Whose doctrine is open in either. */
  let editing = $state<'side' | 'squad' | null>(null);
  /** The squad that was watched and has nobody left. */
  let lostSquad = $state<string | null>(null);

  const battle = new OperationBattle({
    onReady: (catalog) => {
      battle.choose(catalog.operations.find((o) => o.id === operationId) ?? null);
    },
    onMapClick: pick,
    onFrame: (frame) => {
      if (selection.length === 1 && frame.unitSummary(selection[0]) === null) selection = [];
    },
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
  const unready = $derived(phase === 'loading' || phase === 'error' || !setup);
  /** The break is on screen, rather than a battle or the field of one. */
  const posting = $derived(stage === 'break' && !battle.inspecting && report !== null);
  /** The map shows the ground of the second battle. An operation that is over has none to show. */
  const planning = $derived(posting && battle.deployment !== null);
  /** Squads are picked whole, to place them and set their doctrine. */
  const preparing = $derived(stage === 'briefing' || planning);
  const scenario = $derived.by(() => {
    if (!setup) return null;
    if (stage === 'briefing') return briefingScenario(setup, viewer);
    if (planning) return battle.preview;
    return battle.second ?? setup.first;
  });
  const highlighted = $derived(
    new Set(
      preparing
        ? (scenario?.units ?? []).filter((u) => u.group === squad).map((u) => u.id)
        : selection,
    ),
  );
  const ground = $derived.by(() => {
    if (planning && report) return { areas: report.deploymentAreas, pits: report.pits };
    return stage === 'briefing' && setup ? { areas: setup.startAreas, pits: [] } : null;
  });
  /** The player's squads that can be watched now, and in the break will be there to watch on. */
  const watchable = $derived.by(() => {
    if (!setup) return [];
    const own = (battle.second ?? setup.first).groups.filter((g) => g.faction === setup.faction);
    const left = stage === 'break' ? report?.deployment?.groups : null;
    return left ? own.filter((g) => left.some((l) => l.id === g.id)) : own;
  });
  const status = $derived(
    stage === 'briefing' && phase === 'setup'
      ? 'BRIEFING'
      : stage === 'break'
        ? 'REGROUP'
        : phase.toUpperCase(),
  );
  const hint = $derived(
    stage === 'briefing'
      ? 'CLICK A SQUAD TO SET ITS DOCTRINE AND POST'
      : planning
        ? 'CLICK A SQUAD TO FIND ITS CARD · SMALL SQUARES ARE RIFLE PITS'
        : 'AUTONOMOUS COMBAT · CLICK A SOLDIER TO INSPECT',
  );

  $effect(() => {
    const field = battle.battlefield;
    if (!field || !scenario || !catalog) return;
    // Until its first frame comes, a battle has no fog to hide the enemy: the last picture stays.
    if (!preparing && !battle.snapshot) return;
    const layers = { ...preferences.value.layers, showHp };
    const frame = planning ? null : battle.snapshot;
    field.update(scenario, frame, highlighted, phase === 'running', catalog, layers);
    field.setPostingGround(ground);
  });
  // The second map may lie elsewhere, so show all of it whenever the map changes.
  const map = $derived(scenario?.map);
  $effect(() => {
    if (map) battle.battlefield?.fit();
  });
  // A squad with nobody left cannot be watched in the second battle, so his side is shown instead.
  $effect(() => {
    if (viewer.kind !== 'group' || !setup || !report?.deployment) return;
    const { groupId } = viewer;
    if (report.deployment.groups.some((g) => g.id === groupId)) return;
    changeViewer({ kind: 'faction', factionId: setup.faction });
    lostSquad = setup.first.groups.find((g) => g.id === groupId)?.name ?? null;
  });
  $effect(() => battle.inspect(selection.length === 1 ? selection[0] : null));
  $effect(() => preferences.rememberDocks(leftOpen, rightOpen));
  $effect(() => {
    // The break is read in the docks, so it opens them.
    if (stage === 'break') leftOpen = rightOpen = true;
  });

  function pick(x: number, y: number) {
    if (preparing) {
      squad = scenario && setup ? squadAt(scenario.units, setup.faction, x, y) : null;
      if (stage === 'briefing') editing = squad === null ? null : 'squad';
      return;
    }
    const found = livePick(battle.snapshot, x, y, PICK_RADIUS_M);
    selection = found?.kind === 'soldier' ? [found.id] : [];
  }

  function changeViewer(next: Viewer) {
    viewer = next;
    lostSquad = null;
    battle.setViewer(next);
  }

  function changeSeed(seed: number | null) {
    if (!setup || stage !== 'briefing') return;
    battle.error = seed === null ? SEED_ERROR : '';
    if (seed !== null) battle.changeSeed(seed);
  }

  function forgetSelection() {
    selection = [];
    squad = editing = null;
    lostSquad = null;
  }

  function restart() {
    forgetSelection();
    battle.restart();
  }

  async function inspectField(on: boolean) {
    selection = [];
    battle.inspecting = on;
    await tick();
    document.getElementById(INSPECT_BUTTON_ID)?.focus();
  }

  async function goOn() {
    if (await battle.goOn(viewer)) forgetSelection();
  }

  function back() {
    battle.close();
    onBack();
  }

  const activeEdits = $derived(preparing ? battle.edits : null);
  const open = () => void battle.open(() => host);

  onMount(() => {
    const detachKeys = attachBattleKeyboard({
      battlefield: () => battle.battlefield,
      playback: battle,
      edits: () => activeEdits,
      blocked: () => battle.reportOpen,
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
    <div class="brand">2ND HAND <span>COMBAT</span> <em>/ {preset?.name ?? 'OPERATION'}</em></div>
    <div class="top-status" data-testid="battle-status"><i></i>{status}</div>
  </header>
  {#if unready}<div class="loading">
      <p class="eyebrow">FIELD OPERATIONS</p>
      <h2>{phase === 'loading' ? 'Preparing the field…' : 'Unable to prepare the field'}</h2>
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
    <aside class="dock dock-left" aria-label="Situation">
      {#if posting && setup && report}
        <RegroupOutcome {setup} {report} {lostSquad} />
        {#if planning && preset}<OperationPlans
            plans={preset.secondPlans}
            battle="second"
            chosen={battle.secondPlan}
            busy={battle.busy}
            onChoose={(index) => battle.choosePlan(index)}
          />{/if}
      {:else}
        <div class="dock-head">
          <p class="eyebrow">{stage === 'second' ? 'SECOND BATTLE' : 'FIRST BATTLE'}</p>
          <h2>{preset?.name}</h2>
        </div>
        <p class="dock-description" data-testid="operation-briefing">{preset?.description}</p>
        {#if stage === 'briefing' && preset}<OperationPlans
            plans={preset.plans}
            battle="first"
            chosen={battle.plan}
            busy={battle.busy}
            onChoose={(index) => battle.choosePlan(index)}
          />{/if}
      {/if}
    </aside>
    <section class="stage">
      <StageHead bind:leftOpen bind:rightOpen edits={activeEdits}>
        {#if setup}
          <OperationStrip
            factions={setup.first.factions}
            faction={setup.faction}
            squads={watchable}
            {viewer}
            seed={setup.first.seed}
            briefing={stage === 'briefing'}
            busy={battle.busy}
            onFit={() => battle.battlefield?.fit()}
            onZoom={(factor) => battle.battlefield?.zoomBy(factor)}
            onViewer={changeViewer}
            onSeed={changeSeed}
          />
        {/if}
      </StageHead>
      <div class="stage-map">
        <SkirmishMapFrame
          {scenario}
          elapsed={planning ? null : (battle.snapshot?.elapsed ?? null)}
          setup={stage === 'briefing' || planning}
          running={phase === 'running'}
          behindRealTime={battle.behindRealTime}
          playbackSpeed={battle.playbackSpeed}
          defaultTimeLimit={catalog?.defaultTimeLimit ?? 600}
          {hint}
          bind:host
        />
        {#if battle.error}<p class="error" role="alert">{battle.error}</p>{/if}
      </div>
      {#if stage === 'briefing' || stage === 'break'}
        <OperationBar
          {stage}
          busy={battle.busy || (stage === 'break' && !report && !battle.error)}
          canGoOn={battle.deployment !== null}
          inspecting={battle.inspecting}
          onBegin={() => {
            forgetSelection();
            battle.begin(viewer);
          }}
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
    <OperationDock {battle} {scenario} {posting} bind:selection bind:squad bind:editing />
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
      <OperationSummary
        {setup}
        {report}
        result={battle.result}
        frame={viewer.kind === 'faction' && viewer.factionId !== setup.faction
          ? null
          : battle.snapshot}
      />
    </ResultsModal>{/if}
</main>
