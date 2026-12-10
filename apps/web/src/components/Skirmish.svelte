<script lang="ts">
  /**
   * Skirmish workspace: map / built-in / saved scenario choice, soldier deployment and per-soldier
   * doctrine, time limit and fog-of-war viewer, then the autonomous battle with live inspection.
   * The battle lifecycle lives in the shared `LiveBattle` (`live-battle.svelte.ts`) and the setup
   * state in `skirmish/skirmish-setup.svelte.ts`; this component owns the layout and wiring.
   */
  import { onMount } from 'svelte';
  import { frameUnitSummary } from '../lib/compact-snapshot';
  import { presetDocument } from '../lib/editor';
  import { factionName, unitDefinition } from '../lib/factions';
  import { inventoryPending, liveUnitState } from '../lib/live-frame';
  import type { ScenarioDocument } from '../lib/types';
  import FactionPanel from './FactionPanel.svelte';
  import { LiveBattle } from './live-battle.svelte';
  import Results from './Results.svelte';
  import UnitPicker from './UnitPicker.svelte';
  import LiveUnitStatus from './skirmish/LiveUnitStatus.svelte';
  import SkirmishActionBar from './skirmish/SkirmishActionBar.svelte';
  import SkirmishMapFrame from './skirmish/SkirmishMapFrame.svelte';
  import SkirmishSetupBar from './skirmish/SkirmishSetupBar.svelte';
  import SkirmishUnitEditor from './skirmish/SkirmishUnitEditor.svelte';
  import { SkirmishSetup } from './skirmish/skirmish-setup.svelte';

  interface Props {
    showHp?: boolean;
    /** Show a visible enemy's exact HP under fog of war. */
    exactEnemyHp?: boolean;
    initialDocument?: ScenarioDocument | null;
    onBack: () => void;
    returnToMaker?: boolean;
    /** Opens a document as a new unsaved Map Maker draft. */
    onOpenInMaker?: (document: ScenarioDocument) => void;
  }

  let {
    showHp = true,
    exactEnemyHp = true,
    initialDocument = null,
    onBack,
    returnToMaker = false,
    onOpenInMaker,
  }: Props = $props();

  let modalFaction = $state<number | null>(null);
  let deployX = $state(0);
  let deployY = $state(0);
  let terrainOverlay = $state(true);
  let host = $state<HTMLElement>();

  const battle = new LiveBattle({
    onReady: (catalog) => setup.fromCatalog(catalog, initialDocument),
    onMapClick: (x, y) => void setup.mapClick(x, y),
    onHover: (x, y) => {
      setup.inspectX = x;
      setup.inspectY = y;
    },
    onFrame: (frame) => {
      if (setup.selected !== null && frameUnitSummary(frame, setup.selected) === null)
        setup.selected = null;
    },
    pauseWhenHidden: true,
    exactEnemyHp: () => exactEnemyHp,
  });
  const setup = new SkirmishSetup(battle);

  const phase = $derived(battle.phase);
  const catalog = $derived(battle.catalog);
  const analysis = $derived(battle.analysis);
  const scenario = $derived(setup.scenario);
  const selectedUnit = $derived(setup.selectedUnit);
  const setupBlockingIssue = $derived.by(() => {
    if (!analysis || analysis.canStart) return '';
    const errors = analysis.issues.filter((issue) => issue.severity === 'error');
    if (errors.some((i) => i.code === 'emptyFaction' || i.code === 'tooFewFactions')) return '';
    return errors[0]?.message ?? '';
  });
  const inspected = $derived.by(() => {
    const { inspectX: x, inspectY: y } = setup;
    if (!scenario || !analysis || !Number.isInteger(x) || !Number.isInteger(y)) return null;
    const { width, height } = scenario.map;
    if (x < 0 || y < 0 || x >= width || y >= height) return null;
    return analysis.cells[y * width + x];
  });
  const selectedInventoryPending = $derived(
    inventoryPending(battle.snapshot, setup.selected, battle.inspectedInventory),
  );
  const selectedState = $derived(
    liveUnitState(
      battle.snapshot,
      setup.selected,
      battle.inspectedInventory,
      battle.inspectedContacts,
    ),
  );
  const mapHint = $derived.by(() => {
    const placing = setup.placement;
    if (placing && catalog) {
      const side = factionName(scenario?.factions ?? [], placing.faction).toUpperCase();
      const type = unitDefinition(catalog, placing.definitionId).name.toUpperCase();
      return `CLICK THE MAP TO PLACE ${side} ${type} · ESC TO CANCEL`;
    }
    return phase === 'setup' ? 'SELECT A SOLDIER TO EDIT DOCTRINE' : 'AUTONOMOUS COMBAT';
  });

  $effect(() => {
    if (scenario && battle.client) battle.analyze(scenario);
  });

  $effect(() => {
    const field = battle.battlefield;
    if (!field || !scenario || !catalog) return;
    field.update(
      scenario,
      battle.snapshot,
      setup.selected,
      showHp,
      phase === 'running',
      catalog,
      terrainOverlay,
      analysis,
    );
  });

  $effect(() => battle.inspect(setup.selected));

  function closeAll() {
    battle.close();
    setup.clear();
    modalFaction = null;
  }

  function back() {
    closeAll();
    onBack();
  }

  /** Hands the selected built-in scenario, with any doctrine edits, to Map Maker as a draft. */
  function openInMaker() {
    const builtIn = catalog?.scenarios.find((p) => `scenario:${p.id}` === setup.mapId);
    if (!builtIn || !scenario || !onOpenInMaker || phase !== 'setup' || battle.busy) return;
    onOpenInMaker(presetDocument(builtIn, scenario));
  }

  const open = () => void battle.open(() => host);

  onMount(() => {
    const visibility = () => {
      if (document.hidden) battle.pause();
    };
    const keydown = (event: KeyboardEvent) => {
      if (event.key !== 'Escape') return;
      modalFaction = null;
      setup.placement = null;
    };
    document.addEventListener('visibilitychange', visibility);
    window.addEventListener('keydown', keydown);
    open();
    return () => {
      document.removeEventListener('visibilitychange', visibility);
      window.removeEventListener('keydown', keydown);
      closeAll();
    };
  });
</script>

<main class="workspace">
  <header class="topbar">
    <button class="back" onclick={back}>
      &larr; {returnToMaker ? 'Return to MapMaker' : 'Main menu'}
    </button>
    <div class="brand">2ND HAND <span>COMBAT</span></div>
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
  <div class:hidden={phase === 'loading' || phase === 'error'} class="battle-layout">
    <section class="field-column">
      <div class="field-heading">
        <div>
          <p class="eyebrow">OPERATION / SKIRMISH</p>
          <h1>Battlefield<span class="period">.</span></h1>
        </div>
        <div class="field-meta">
          {scenario?.map.width} × {scenario?.map.height} <span> / </span> SEED {scenario?.seed}
        </div>
      </div>
      <SkirmishMapFrame
        {scenario}
        elapsed={battle.snapshot?.elapsed ?? null}
        setup={phase === 'setup'}
        running={phase === 'running'}
        behindRealTime={battle.behindRealTime}
        playbackSpeed={battle.playbackSpeed}
        defaultTimeLimit={catalog?.defaultTimeLimit ?? 600}
        hint={mapHint}
        bind:host
      />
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
          {terrainOverlay}
          inspectX={setup.inspectX}
          inspectY={setup.inspectY}
          {inspected}
          placementActive={setup.placement !== null}
          {deployX}
          {deployY}
          onFit={() => battle.battlefield?.fit()}
          onZoom={(factor) => battle.battlefield?.zoomBy(factor)}
          onChangeMap={(id) => setup.changeMap(id)}
          onOpenInMaker={onOpenInMaker && !returnToMaker ? openInMaker : undefined}
          onViewerChange={(next) => setup.changeViewer(next)}
          onTimeLimitInput={(input) => setup.changeTimeLimitMinutes(input)}
          onToggleNoTimeLimit={(unlimited) => setup.toggleNoTimeLimit(unlimited)}
          onOverlayChange={(enabled) => (terrainOverlay = enabled)}
          onInspectChange={(x, y) => {
            setup.inspectX = x;
            setup.inspectY = y;
          }}
          onDeployChange={(x, y) => {
            deployX = x;
            deployY = y;
          }}
          onPlaceAt={(x, y) => void setup.mapClick(x, y)}
        />
      {/if}
      {#if battle.error}<p class="error" role="alert">{battle.error}</p>{/if}
      <SkirmishActionBar
        {phase}
        busy={battle.busy}
        canStart={!!analysis?.canStart}
        blockingIssue={setupBlockingIssue}
        hasStarting={!!battle.starting}
        speed={battle.playbackSpeed}
        pauseOnContact={battle.pauseOnContact}
        autoPausedReason={battle.autoPausedReason}
        onStart={() => setup.start()}
        onPause={() => battle.pause()}
        onResume={() => battle.resume()}
        onEndBattle={() => battle.endBattle()}
        onReset={() => setup.reset()}
        onChangeSpeed={(speed) => battle.changeSpeed(speed)}
        onTogglePauseOnContact={(enabled) => battle.togglePauseOnContact(enabled)}
      />
      {#if battle.result}<Results result={battle.result} factions={scenario?.factions ?? []} />{/if}
    </section>
    <aside class="sidebar">
      <div class="sidebar-head">
        <p class="eyebrow">FORCE ROSTER</p>
        <h2>Deploy units</h2>
        <p>Build each side, then adjust individual doctrine.</p>
      </div>
      {#each scenario?.factions ?? [] as faction, side (faction.id)}
        <FactionPanel
          {faction}
          {side}
          {scenario}
          snapshot={battle.snapshot}
          {catalog}
          selected={setup.selected}
          editable={phase === 'setup'}
          busy={battle.busy}
          onSelect={(id) => setup.select(id)}
          onAdd={() => {
            modalFaction = faction.id;
            setup.placement = null;
          }}
        />
      {/each}
      {#if catalog && scenario && selectedUnit && phase === 'setup'}
        <SkirmishUnitEditor
          {catalog}
          {scenario}
          {analysis}
          unit={selectedUnit}
          busy={battle.busy}
          onDoctrine={(doctrine) => setup.editUnit(selectedUnit.id, { doctrine })}
          onClose={() => (setup.selected = null)}
          onRemove={() => setup.removeSelected()}
        />
      {:else if catalog && selectedUnit && selectedState}
        <LiveUnitStatus
          {catalog}
          unit={selectedUnit}
          state={selectedState}
          inventoryPending={selectedInventoryPending}
        />
      {/if}
    </aside>
  </div>
</main>
{#if modalFaction !== null && catalog}
  <UnitPicker
    name={factionName(scenario?.factions ?? [], modalFaction)}
    units={catalog.units}
    onClose={() => (modalFaction = null)}
    onChoose={(definitionId) => {
      setup.placement = { faction: modalFaction!, definitionId };
      modalFaction = null;
      setup.selected = null;
      battle.error = '';
    }}
  />
{/if}
