<script lang="ts">
  /**
   * Officer Mode v1 workspace orchestrator (ADR 0021 Part B):
   * lets the player choose a 1914 / saved scenario, faction, starting commander, and explicit
   * opt-in for All-seeing viewer (off by default), then command from a physical Commander POV
   * with click-to-move, squad/voice orders, delayed reports, and automatic 2IC handover.
   */
  import { onMount, tick } from 'svelte';
  import { Battlefield } from '../lib/battlefield';
  import { BattleClient } from '../lib/client';
  import { CompactSnapshotView, isCompactFrame, type LiveFrame } from '../lib/compact-snapshot';
  import { orderedGroupsForFaction } from '../lib/doctrine';
  import { factionColorHex, unitDefinition } from '../lib/factions';
  import { listScenarios, type SavedScenario } from '../lib/scenario-library';
  import type {
    BattleResult,
    Catalog,
    InventorySnapshot,
    OfficerSnapshot,
    OrderInput,
    PlaybackSpeed,
    RoutePreference,
    Scenario,
    ScenarioAnalysis,
    UnitContactsUpdate,
    Viewer,
    WorkerReply,
  } from '../lib/types';
  import Results from './Results.svelte';
  import OfficerCommandPanel, { type ArmedOrderTool } from './officer/OfficerCommandPanel.svelte';
  import LiveUnitStatus from './skirmish/LiveUnitStatus.svelte';
  import SkirmishActionBar from './skirmish/SkirmishActionBar.svelte';

  interface Props {
    showHp?: boolean;
    onBack: () => void;
  }

  let { showHp = true, onBack }: Props = $props();

  let catalog = $state.raw<Catalog | null>(null);
  let saved = $state.raw<SavedScenario[]>([]);
  let analysis = $state.raw<ScenarioAnalysis | null>(null);
  let scenario = $state.raw<Scenario | null>(null);
  let starting = $state.raw<Scenario | null>(null);
  let snapshot = $state.raw<LiveFrame | null>(null);
  let inspectedInventory = $state.raw<{ unitId: number; inventory: InventorySnapshot } | null>(
    null,
  );
  let inspectedContacts = $state.raw<UnitContactsUpdate | null>(null);
  let result = $state.raw<BattleResult | null>(null);
  let phase = $state<'loading' | 'setup' | 'running' | 'paused' | 'finished' | 'error'>('loading');
  let error = $state('');
  let orderError = $state('');
  let orderNotice = $state('');
  let busy = $state(false);
  let behindRealTime = $state(false);
  let terrainOverlay = $state(true);
  let playbackSpeed = $state<PlaybackSpeed>(1);
  let pauseOnContact = $state(false);
  let autoPausedReason = $state<'contact' | null>(null);

  // Setup choices (ADR 0021 §3, §12: allowAllSeeingViewer defaults false).
  let scenarioKey = $state('');
  let playerFaction = $state(0);
  let commanderUnitId = $state<number | null>(null);
  let allowAllSeeingViewer = $state(false);

  // Live command state.
  let viewerMode = $state<'commander' | 'allSeeing'>('commander');
  let armedTool = $state<ArmedOrderTool>('commanderMove');
  let selectedTarget = $state('nearby');
  let moveRoute = $state<RoutePreference | 'doctrine'>('doctrine');
  let beatenRadius = $state(8);
  let followGroupId = $state<number | null>(null);
  let followDistance = $state(12);
  let selectedUnitId = $state<number | null>(null);

  let host: HTMLElement | undefined;
  let client = $state.raw<BattleClient | null>(null);
  let battlefield = $state.raw<Battlefield | null>(null);
  let generation = 0;
  let analysisRevision = 0;

  const copy = <T,>(value: T): T => structuredClone(value);

  const officer = $derived<OfficerSnapshot | null>(snapshot?.officer ?? null);

  const playerUnits = $derived(
    scenario ? scenario.units.filter((u) => u.faction === playerFaction) : [],
  );

  const selectedUnit = $derived(scenario?.units.find((u) => u.id === selectedUnitId) ?? null);

  const EMPTY_INVENTORY: InventorySnapshot = {
    entries: [],
    leftHand: null,
    rightHand: null,
    weightGrams: 0,
    stowedVolumeMl: 0,
    maxWeightGrams: 0,
    maxStowedVolumeMl: 0,
    loadFactor: 1,
    uses: [],
  };

  const selectedState = $derived.by(() => {
    if (!snapshot || selectedUnitId === null) return null;
    if (!isCompactFrame(snapshot)) {
      return snapshot.units.find((u) => u.id === selectedUnitId) ?? null;
    }
    const inv =
      inspectedInventory?.unitId === selectedUnitId
        ? inspectedInventory.inventory
        : EMPTY_INVENTORY;
    const inspected = inspectedContacts?.unitId === selectedUnitId ? inspectedContacts : null;
    return snapshot.unitSnapshot(
      selectedUnitId,
      inv,
      inspected?.contacts ?? [],
      inspected?.morale ?? null,
      inspected?.weapon ?? null,
      inspected?.vitals ?? null,
    );
  });

  const selectedInventoryPending = $derived(
    !!snapshot &&
      isCompactFrame(snapshot) &&
      selectedUnitId !== null &&
      inspectedInventory?.unitId !== selectedUnitId,
  );

  function defaultCommanderForFaction(s: Scenario, factionId: number): number | null {
    const rootGroup = [...s.groups]
      .filter((g) => g.faction === factionId && g.parent === undefined)
      .sort((a, b) => a.id - b.id)[0];
    if (rootGroup?.leader !== undefined) return rootGroup.leader;
    const officerUnit = s.units.find(
      (u) => u.faction === factionId && u.definitionId.includes('officer'),
    );
    return officerUnit?.id ?? s.units.find((u) => u.faction === factionId)?.id ?? null;
  }

  function applyScenarioSelection(next: Scenario) {
    const fId = next.officerMode?.playerFaction ?? next.factions[0]?.id ?? 0;
    playerFaction = fId;
    commanderUnitId = next.officerMode?.commanderUnitId ?? defaultCommanderForFaction(next, fId);
    allowAllSeeingViewer = false;
    const groups = orderedGroupsForFaction(next.groups, fId);
    selectedTarget = groups.length > 0 ? `group:${groups[0].group.id}` : 'nearby';
    followGroupId = groups.length > 0 ? groups[0].group.id : null;
    scenario = withOfficerConfig(next, fId, commanderUnitId, false);
  }

  function withOfficerConfig(
    base: Scenario,
    factionId: number,
    cmdId: number | null,
    allowAll: boolean,
  ): Scenario {
    return {
      ...base,
      officerMode: {
        playerFaction: factionId,
        ...(cmdId !== null ? { commanderUnitId: cmdId } : {}),
        allowAllSeeingViewer: allowAll,
      },
    };
  }

  function syncOfficerSetup() {
    if (!scenario || phase !== 'setup') return;
    scenario = withOfficerConfig(scenario, playerFaction, commanderUnitId, allowAllSeeingViewer);
  }

  function changePlayerFaction(nextFaction: number) {
    if (!scenario || phase !== 'setup') return;
    playerFaction = nextFaction;
    commanderUnitId = defaultCommanderForFaction(scenario, nextFaction);
    const groups = orderedGroupsForFaction(scenario.groups, nextFaction);
    selectedTarget = groups.length > 0 ? `group:${groups[0].group.id}` : 'nearby';
    followGroupId = groups.length > 0 ? groups[0].group.id : null;
    syncOfficerSetup();
  }

  function changeScenarioKey(key: string) {
    if (!catalog || phase !== 'setup' || busy) return;
    const builtIn = catalog.scenarios.find((s) => `scenario:${s.id}` === key);
    const entry = saved.find((s) => `saved:${s.id}` === key);
    if (builtIn) {
      scenarioKey = key;
      applyScenarioSelection(copy(builtIn.scenario));
    } else if (entry) {
      scenarioKey = key;
      applyScenarioSelection(copy(entry.document.scenario));
    }
  }

  $effect(() => {
    if (scenario && client && phase === 'setup') {
      const rev = ++analysisRevision;
      client
        .analyze(scenario, rev)
        .then((res) => {
          if (rev === analysisRevision) analysis = res;
        })
        .catch((e) => {
          if (rev === analysisRevision) error = e instanceof Error ? e.message : String(e);
        });
    }
  });

  $effect(() => {
    if (battlefield && scenario && catalog) {
      battlefield.update(
        scenario,
        snapshot,
        selectedUnitId,
        showHp,
        phase === 'running',
        catalog,
        terrainOverlay,
        analysis,
      );
    }
  });

  $effect(() => {
    if (client && phase !== 'setup' && phase !== 'loading' && phase !== 'error') {
      client.inspect(selectedUnitId);
    }
  });

  function receive(message: WorkerReply) {
    if (message.type === 'ready') {
      catalog = message.catalog;
      const preferred =
        catalog.scenarios.find((s) => s.id === 'bois-le-comte-1914') ?? catalog.scenarios[0];
      const current = generation;
      listScenarios(catalog)
        .then((items) => {
          if (current === generation) saved = items;
        })
        .catch(() => {});
      if (preferred) {
        scenarioKey = `scenario:${preferred.id}`;
        applyScenarioSelection(copy(preferred.scenario));
      }
      phase = 'setup';
      error = '';
    } else if (message.type === 'snapshot') {
      snapshot = message.snapshot;
      if (message.snapshot.result) {
        result = message.snapshot.result;
        behindRealTime = false;
        phase = 'finished';
      }
    } else if (message.type === 'compactSnapshot') {
      snapshot = new CompactSnapshotView(
        message.tick,
        message.elapsed,
        message.unitCount,
        message.buffer,
        message.result,
        message.impacts,
        message.viewerContacts,
        message.objectives,
        message.officer,
        message.groups,
        message.emplacedWeapons,
      );
      if (message.inspectedInventory) {
        inspectedInventory = {
          unitId: message.inspectedInventory.unitId,
          inventory: message.inspectedInventory.inventory,
        };
      }
      if (message.inspectedContacts) inspectedContacts = message.inspectedContacts;
      if (message.result) {
        result = message.result;
        behindRealTime = false;
        autoPausedReason = null;
        phase = 'finished';
      }
    } else if (message.type === 'unitInventory') {
      inspectedInventory = {
        unitId: message.update.unitId,
        inventory: message.update.inventory,
      };
    } else if (message.type === 'unitContacts') {
      inspectedContacts = message.update;
    } else if (message.type === 'performance') {
      behindRealTime = message.behindRealTime;
    } else if (message.type === 'state') {
      if (message.state !== 'running') behindRealTime = false;
      if (message.state === 'running') {
        autoPausedReason = null;
        phase = 'running';
      } else if (message.state === 'paused') {
        autoPausedReason = message.reason ?? null;
        phase = 'paused';
      } else {
        autoPausedReason = null;
      }
    } else if (message.type === 'result') {
      result = message.result;
      behindRealTime = false;
      autoPausedReason = null;
      phase = 'finished';
    } else if (message.type === 'error') {
      if (phase === 'running' || phase === 'paused') {
        orderError = message.message;
      } else {
        error = message.message;
        phase = 'error';
      }
    }
  }

  async function issueOrder(order: OrderInput) {
    if (!client || (phase !== 'running' && phase !== 'paused')) return;
    orderError = '';
    try {
      const seq = await client.issueOrder(order);
      orderNotice = `Order #${seq} dispatched.`;
    } catch (e) {
      orderError = e instanceof Error ? e.message : String(e);
    }
  }

  function mapClick(x: number, y: number) {
    if (!scenario || (phase !== 'running' && phase !== 'paused')) return;
    if (armedTool === 'inspect') {
      if (isCompactFrame(snapshot)) {
        selectedUnitId = snapshot.findNearest(x, y, 1.2);
      } else if (snapshot) {
        let bestId: number | null = null;
        let bestDist = 1.2;
        for (const u of snapshot.units) {
          if (u.behavior === 'fled') continue;
          const d = Math.hypot(u.position.x - x, u.position.y - y);
          if (d < bestDist) {
            bestDist = d;
            bestId = u.id;
          }
        }
        selectedUnitId = bestId;
      }
      return;
    }

    const pt = { x: Number(x.toFixed(2)), y: Number(y.toFixed(2)) };
    if (armedTool === 'commanderMove') {
      void issueOrder({
        target: { kind: 'commanderSelf' },
        payload: { kind: 'commanderMove', destination: pt },
      });
      return;
    }

    const target = selectedTarget.startsWith('group:')
      ? ({ kind: 'group', groupId: Number(selectedTarget.slice('group:'.length)) } as const)
      : ({
          kind: 'nearbyVoice',
          radiusM: Math.max(5, Math.round(officer?.effectiveVoiceRange ?? 30)),
        } as const);

    if (armedTool === 'moveAdvance') {
      void issueOrder({
        target,
        payload: {
          kind: 'moveAdvance',
          destination: pt,
          ...(moveRoute !== 'doctrine' ? { route: moveRoute } : {}),
        },
      });
    } else if (armedTool === 'holdAtPoint') {
      void issueOrder({ target, payload: { kind: 'hold', position: pt } });
    } else if (armedTool === 'assaultCharge') {
      void issueOrder({ target, payload: { kind: 'assaultCharge', targetPoint: pt } });
    } else if (armedTool === 'fallBackRally') {
      void issueOrder({ target, payload: { kind: 'fallBackRally', destination: pt } });
    } else if (armedTool === 'beatenZone') {
      void issueOrder({
        target,
        payload: { kind: 'fireOnBeatenZone', center: pt, radius: beatenRadius },
      });
    }
    armedTool = 'commanderMove';
  }

  async function start() {
    if (!scenario || !client || busy) return;
    const candidate = copy(
      withOfficerConfig(scenario, playerFaction, commanderUnitId, allowAllSeeingViewer),
    );
    busy = true;
    error = '';
    orderError = '';
    orderNotice = '';
    try {
      const validation = await client.validate(candidate, true);
      if (!validation.valid) {
        error = validation.issues.map((i) => i.message).join(' ');
        return;
      }
      starting = copy(candidate);
      snapshot = null;
      result = null;
      autoPausedReason = null;
      selectedUnitId = null;
      viewerMode = 'commander';
      armedTool = 'commanderMove';
      // WasmBattle::new automatically binds Viewer::Commander to active_commander_id.
      client.start(candidate, { speed: playbackSpeed, pauseOnContact });
      phase = 'running';
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  function reset() {
    if (!client || !starting) return;
    client.reset();
    scenario = copy(starting);
    snapshot = null;
    result = null;
    autoPausedReason = null;
    selectedUnitId = null;
    orderError = '';
    orderNotice = '';
    viewerMode = 'commander';
    phase = 'setup';
  }

  function changeSpeed(next: PlaybackSpeed) {
    playbackSpeed = next;
    if (client && (phase === 'running' || phase === 'paused')) {
      client.setSpeed(next);
    }
  }

  function togglePauseOnContact(enabled: boolean) {
    pauseOnContact = enabled;
    if (client && (phase === 'running' || phase === 'paused')) {
      client.setPauseOnContact(enabled);
    }
  }

  function switchViewer(next: 'commander' | 'allSeeing') {
    if (!client || !officer) return;
    if (next === 'allSeeing' && !officer.allowAllSeeingViewer) return;
    viewerMode = next;
    const viewer: Viewer =
      next === 'allSeeing'
        ? { kind: 'allSeeing' }
        : { kind: 'commander', unitId: officer.activeCommanderId ?? commanderUnitId ?? 0 };
    client.setViewer(viewer);
  }

  async function openMode() {
    closeMode();
    phase = 'loading';
    error = '';
    const current = ++generation;
    await tick();
    if (current !== generation || !host) return;
    try {
      const nextField = new Battlefield(host, mapClick, () => {});
      await nextField.init();
      if (current !== generation) {
        nextField.destroy();
        return;
      }
      battlefield = nextField;
      const nextClient = new BattleClient(receive);
      client = nextClient;
      nextClient.initialize();
    } catch (e) {
      if (current === generation) {
        error = e instanceof Error ? e.message : String(e);
        phase = 'error';
      }
    }
  }

  function closeMode() {
    generation++;
    client?.dispose();
    client = null;
    battlefield?.destroy();
    battlefield = null;
    snapshot = null;
    result = null;
  }

  const mapHint = $derived.by(() => {
    if (phase === 'setup') return 'CONFIGURE COMMANDER AND START OFFICER MODE';
    switch (armedTool) {
      case 'commanderMove':
        return 'CLICK MAP TO MOVE COMMANDER (ZERO DELAY)';
      case 'inspect':
        return 'CLICK A VISIBLE SOLDIER TO INSPECT';
      case 'moveAdvance':
        return 'CLICK MAP FOR SQUAD MOVE / ADVANCE DESTINATION';
      case 'holdAtPoint':
        return 'CLICK MAP FOR HOLD POSITION';
      case 'assaultCharge':
        return 'CLICK MAP FOR ASSAULT / CHARGE TARGET';
      case 'fallBackRally':
        return 'CLICK MAP FOR FALL BACK / RALLY POINT';
      case 'beatenZone':
        return `CLICK MAP FOR BEATEN ZONE CENTRE (${beatenRadius} m)`;
    }
  });

  onMount(() => {
    void openMode();
    return () => closeMode();
  });
</script>

<main class="workspace">
  <header class="topbar">
    <button
      class="back"
      onclick={() => {
        closeMode();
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
      {#if error}<p role="alert">{error}</p>
        <button onclick={openMode}>Retry</button>{/if}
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

      <div class="map-frame">
        <div class="map-top">
          <span data-testid="officer-pov-label">
            {viewerMode === 'allSeeing' ? 'ALL-SEEING VIEWER' : 'COMMANDER POV (FOG OF WAR)'}
          </span>
          {#if behindRealTime && phase === 'running'}
            <span class="lag-badge" role="status" data-testid="behind-realtime">
              {playbackSpeed > 1
                ? `Behind ${playbackSpeed}× target`
                : 'Simulation behind real time'}
            </span>
          {/if}
          <span data-testid="officer-clock">
            {snapshot ? `${snapshot.elapsed.toFixed(1)}s` : '0.0s'}
          </span>
        </div>
        <div
          class="battlefield"
          style={`aspect-ratio: ${scenario?.map.width ?? 128} / ${scenario?.map.height ?? 80}; max-height: 70vh`}
          data-testid="battlefield"
          data-map-width={scenario?.map.width ?? 128}
          data-map-height={scenario?.map.height ?? 80}
          bind:this={host}
        ></div>
        <div class="map-bottom">
          {#each scenario?.factions ?? [] as f (f.id)}
            <span>
              <i class="dot" style={`background:${factionColorHex(f.color)}`}
              ></i>{f.name.toUpperCase()}
            </span>
          {/each}
          <span class="map-hint">{mapHint}</span>
        </div>
      </div>

      <div class="terrain-controls">
        <button onclick={() => battlefield?.fit()}>Fit map</button>
        <button onclick={() => battlefield?.zoomBy(1.25)}>Zoom in</button>
        <button onclick={() => battlefield?.zoomBy(0.8)}>Zoom out</button>
        {#if phase !== 'setup' && officer?.allowAllSeeingViewer}
          <label>
            Viewer
            <select
              data-testid="officer-viewer-select"
              value={viewerMode}
              onchange={(e) => switchViewer(e.currentTarget.value as 'commander' | 'allSeeing')}
            >
              <option value="commander">Commander POV</option>
              <option value="allSeeing">All-seeing</option>
            </select>
          </label>
        {:else if phase !== 'setup'}
          <span data-testid="officer-viewer-locked">Viewer locked to Commander POV</span>
        {/if}
        <label>
          <input type="checkbox" bind:checked={terrainOverlay} /> Terrain overlay
        </label>
      </div>

      {#if orderNotice}<p class="order-notice" data-testid="officer-order-notice">
          {orderNotice}
        </p>{/if}
      {#if orderError}<p class="error" role="alert" data-testid="officer-order-error">
          {orderError}
        </p>{/if}
      {#if error}<p class="error" role="alert">{error}</p>{/if}

      <SkirmishActionBar
        {phase}
        {busy}
        canStart={!!analysis?.canStart && scenario !== null}
        hasStarting={!!starting}
        speed={playbackSpeed}
        {pauseOnContact}
        {autoPausedReason}
        onStart={start}
        onPause={() => {
          autoPausedReason = null;
          client?.pause();
          phase = 'paused';
        }}
        onResume={() => {
          autoPausedReason = null;
          client?.resume();
          phase = 'running';
        }}
        onEndBattle={() => client?.stop()}
        onReset={reset}
        onChangeSpeed={changeSpeed}
        onTogglePauseOnContact={togglePauseOnContact}
      />

      {#if result}<Results {result} factions={scenario?.factions ?? []} />{/if}
    </section>

    <aside class="sidebar">
      {#if phase === 'setup' && catalog && scenario}
        <div class="sidebar-head">
          <p class="eyebrow">COMMAND BRIEFING</p>
          <h2>Officer Mode</h2>
          <p>
            Command from a single physical officer on the map with real voice and messenger delays.
          </p>
        </div>
        <section class="editor" data-testid="officer-setup">
          <label>
            Scenario
            <select
              data-testid="officer-scenario-select"
              value={scenarioKey}
              onchange={(e) => changeScenarioKey(e.currentTarget.value)}
            >
              {#if catalog.scenarios.length}
                <optgroup label="Built-in scenarios">
                  {#each catalog.scenarios as preset (preset.id)}
                    <option value={`scenario:${preset.id}`}>{preset.name}</option>
                  {/each}
                </optgroup>
              {/if}
              {#if saved.length}
                <optgroup label="My scenarios">
                  {#each saved as entry (entry.id)}
                    <option value={`saved:${entry.id}`}>{entry.document.name}</option>
                  {/each}
                </optgroup>
              {/if}
            </select>
          </label>

          <label>
            Command faction
            <select
              data-testid="officer-faction-select"
              value={String(playerFaction)}
              onchange={(e) => changePlayerFaction(Number(e.currentTarget.value))}
            >
              {#each scenario.factions as f (f.id)}
                <option value={String(f.id)}>{f.name}</option>
              {/each}
            </select>
          </label>

          <label>
            Starting commander
            <select
              data-testid="officer-commander-select"
              value={commanderUnitId === null ? '' : String(commanderUnitId)}
              onchange={(e) => {
                commanderUnitId = e.currentTarget.value ? Number(e.currentTarget.value) : null;
                syncOfficerSetup();
              }}
            >
              <option value="">Auto (root command)</option>
              {#each playerUnits as u (u.id)}
                <option value={String(u.id)}>
                  #{u.id}
                  {unitDefinition(catalog, u.definitionId).name}
                </option>
              {/each}
            </select>
          </label>

          <label class="opt-check">
            <input
              type="checkbox"
              data-testid="officer-allow-all-seeing"
              checked={allowAllSeeingViewer}
              onchange={(e) => {
                allowAllSeeingViewer = e.currentTarget.checked;
                syncOfficerSetup();
              }}
            />
            Allow All-seeing viewer (off by default)
          </label>
        </section>
      {:else if catalog && scenario}
        <OfficerCommandPanel
          {catalog}
          {scenario}
          {officer}
          tick={snapshot?.tick ?? 0}
          disabled={phase === 'finished' || !officer?.activeCommanderId}
          {armedTool}
          {selectedTarget}
          {moveRoute}
          {beatenRadius}
          {followGroupId}
          {followDistance}
          onSelectTool={(tool) => (armedTool = tool)}
          onSelectTarget={(t) => (selectedTarget = t)}
          onMoveRouteChange={(r) => (moveRoute = r)}
          onBeatenRadiusChange={(r) => (beatenRadius = r)}
          onFollowGroupChange={(g) => (followGroupId = g)}
          onFollowDistanceChange={(d) => (followDistance = d)}
          onIssueOrder={(order) => void issueOrder(order)}
        />
        {#if selectedUnit && selectedState}
          <LiveUnitStatus
            {catalog}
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
  .opt-check {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 14px;
    justify-content: flex-start;
  }
</style>
