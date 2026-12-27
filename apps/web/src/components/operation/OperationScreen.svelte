<script lang="ts">
  /**
   * Two linked battles (`Catalog.operations`): the briefing, the first battle, the break in which
   * the player posts the squads he has left, and the second battle, all on one map-first screen.
   * The battle and its stages live in `operation-battle.svelte.ts`, what the break means in
   * `lib/regroup.ts`; this component owns layout, selection and wiring.
   *
   * Invariant: none of Skirmish's tools to add, remove or equip men are here, so the force that
   * fights the second battle is the one the first left.
   */
  import { onMount, tick } from 'svelte';
  import { livePick } from '../../lib/live-frame';
  import { briefingScenario } from '../../lib/regroup';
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
  import OperationForces from './OperationForces.svelte';
  import OperationStrip from './OperationStrip.svelte';
  import OperationSummary from './OperationSummary.svelte';
  import RegroupOutcome from './RegroupOutcome.svelte';
  import RegroupSquads from './RegroupSquads.svelte';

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
  /** The squad picked in the break. */
  let squad = $state<number | null>(null);

  const battle = new OperationBattle({
    onReady: (catalog) => {
      battle.setup = catalog.operations.find((o) => o.id === operationId)?.setup ?? null;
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
  const preset = $derived(catalog?.operations.find((o) => o.id === operationId) ?? null);
  const unready = $derived(phase === 'loading' || phase === 'error' || !setup);
  /** The break is on screen, rather than a battle or the field of one. */
  const posting = $derived(stage === 'break' && !battle.inspecting && report !== null);
  /** The map shows the ground of the second battle. An operation that is over has none to show. */
  const planning = $derived(posting && battle.deployment !== null);
  const scenario = $derived.by(() => {
    if (!setup) return null;
    if (stage === 'briefing') return briefingScenario(setup, viewer);
    if (planning) return battle.preview;
    return battle.second ?? setup.first;
  });
  const highlighted = $derived(
    new Set(
      planning
        ? (scenario?.units ?? []).filter((u) => u.group === squad).map((u) => u.id)
        : selection,
    ),
  );
  const ground = $derived(
    planning && report ? { areas: report.deploymentAreas, pits: report.pits } : null,
  );
  const status = $derived(
    stage === 'briefing' && phase === 'setup'
      ? 'BRIEFING'
      : stage === 'break'
        ? 'REGROUP'
        : phase.toUpperCase(),
  );
  const hint = $derived(
    stage === 'briefing'
      ? 'THE GROUND OF THE FIRST BATTLE'
      : planning
        ? 'CLICK A SQUAD TO FIND ITS CARD · CROSSED PITS FACE AWAY FROM THE ENEMY'
        : 'AUTONOMOUS COMBAT · CLICK A SOLDIER TO INSPECT',
  );

  $effect(() => {
    const field = battle.battlefield;
    if (!field || !scenario || !catalog) return;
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
  $effect(() => battle.inspect(selection.length === 1 ? selection[0] : null));
  $effect(() => preferences.rememberDocks(leftOpen, rightOpen));
  $effect(() => {
    // The break is read in the docks, so it opens them.
    if (stage === 'break') leftOpen = rightOpen = true;
  });

  function pick(x: number, y: number) {
    if (planning) {
      const men = scenario?.units ?? [];
      const far = (u: (typeof men)[number]) => Math.hypot(u.position.x - x, u.position.y - y);
      const near = men.filter((u) => far(u) <= PICK_RADIUS_M).sort((a, b) => far(a) - far(b));
      squad = near[0]?.group ?? null;
      return;
    }
    const found = livePick(battle.snapshot, x, y, PICK_RADIUS_M);
    selection = found?.kind === 'soldier' ? [found.id] : [];
  }

  function changeViewer(next: Viewer) {
    viewer = next;
    battle.setViewer(next);
  }

  function changeSeed(seed: number | null) {
    if (!setup || stage !== 'briefing') return;
    battle.error = seed === null ? SEED_ERROR : '';
    if (seed !== null) battle.setup = { ...setup, first: { ...setup.first, seed } };
  }

  function forgetSelection() {
    selection = [];
    squad = null;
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

  const open = () => void battle.open(() => host);

  onMount(() => {
    const detachKeys = attachBattleKeyboard({
      battlefield: () => battle.battlefield,
      playback: battle,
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
        <RegroupOutcome {setup} {report} />
      {:else}
        <div class="dock-head">
          <p class="eyebrow">{stage === 'second' ? 'SECOND BATTLE' : 'FIRST BATTLE'}</p>
          <h2>{preset?.name}</h2>
        </div>
        <p class="dock-description" data-testid="operation-briefing">{preset?.description}</p>
      {/if}
    </aside>
    <section class="stage">
      <StageHead bind:leftOpen bind:rightOpen>
        {#if setup}
          <OperationStrip
            factions={setup.first.factions}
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
          onBegin={() => battle.begin(viewer)}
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
    <aside
      class="dock dock-right sidebar"
      class:split-dock={!posting}
      aria-label={posting ? 'Squads' : 'Force roster'}
    >
      {#if posting && catalog && setup && report}
        <RegroupSquads
          {catalog}
          {setup}
          {report}
          deployment={battle.deployment}
          posts={battle.posts}
          selected={squad}
          busy={battle.busy}
          canPost={(groupId, area) => battle.canPost(groupId, area)}
          onPost={(groupId, area) => {
            squad = groupId;
            battle.post(groupId, area);
          }}
          onSelect={(groupId) => (squad = squad === groupId ? null : groupId)}
        />
      {:else if scenario && setup}
        <OperationForces
          {battle}
          {scenario}
          faction={setup.faction}
          {selection}
          onSelect={(ids) => (selection = ids)}
        />
      {/if}
    </aside>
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
