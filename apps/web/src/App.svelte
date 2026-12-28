<script lang="ts">
  /**
   * Top-level application shell: screen navigation, the retained MapMaker session, and the
   * scenario a screen opens on. Home and Options are their own components; player preferences
   * live in the preference store (`components/preferences.svelte.ts`). Closing the tab asks first while
   * the MapMaker session has unsaved changes, on whatever screen the player is.
   */
  import HomeScreen, { FEATURED_SCENARIO_ID } from './components/HomeScreen.svelte';
  import MapMaker from './components/MapMaker.svelte';
  import OfficerMode from './components/OfficerMode.svelte';
  import OptionsScreen from './components/OptionsScreen.svelte';
  import { preferences } from './components/preferences.svelte';
  import OfficerOperation from './components/operation/OfficerOperation.svelte';
  import OperationScreen from './components/operation/OperationScreen.svelte';
  import Skirmish from './components/Skirmish.svelte';
  import { createSession, isUnsaved, type EditorSession } from './lib/editor';
  import type { ScenarioDocument } from './lib/types';

  let screen = $state<
    'home' | 'options' | 'maker' | 'skirmish' | 'officer' | 'operation' | 'officerOperation'
  >('home');
  let editorSession = $state.raw<EditorSession | null>(null);
  let initialDocument = $state.raw<ScenarioDocument | null>(null);
  /** A built-in scenario (`scenario:<id>`) Skirmish opens on, from the featured card. */
  let initialPreset = $state<string | null>(null);
  /** The linked battles (`Catalog.operations`) either operation screen opens on. */
  let operationId = $state('');
  const prefs = $derived(preferences.value);

  function beforeUnload(event: BeforeUnloadEvent) {
    if (!editorSession || !isUnsaved(editorSession)) return;
    event.preventDefault();
    event.returnValue = '';
  }

  function openSkirmish(preset: string | null) {
    initialDocument = null;
    initialPreset = preset;
    screen = 'skirmish';
  }
</script>

<svelte:window onbeforeunload={beforeUnload} />
<svelte:head>
  <title>2nd Hand Combat</title><meta
    name="description"
    content="A small tactical sandbox of autonomous infantry."
  />
</svelte:head>
{#if screen === 'home'}
  <HomeScreen
    onSkirmish={() => openSkirmish(null)}
    onMaker={() => (screen = 'maker')}
    onOfficer={() => (screen = 'officer')}
    onOptions={() => (screen = 'options')}
    onFeatured={(mode) => {
      // Officer Mode opens on the featured scenario by default.
      if (mode === 'officer') screen = 'officer';
      else openSkirmish(`scenario:${FEATURED_SCENARIO_ID}`);
    }}
  />
{:else if screen === 'options'}
  <OptionsScreen onBack={() => (screen = 'home')} />
{:else if screen === 'maker'}
  <MapMaker
    session={editorSession}
    onSession={(session) => (editorSession = session)}
    onTest={(document) => {
      initialDocument = structuredClone(document);
      initialPreset = null;
      screen = 'skirmish';
    }}
    onBack={() => {
      editorSession = null;
      screen = 'home';
    }}
  />
{:else if screen === 'officer'}
  <OfficerMode
    showHp={prefs.showHp}
    exactEnemyHp={prefs.exactEnemyHp}
    onOpenOperation={(id) => {
      operationId = id;
      screen = 'officerOperation';
    }}
    onBack={() => (screen = 'home')}
  />
{:else if screen === 'officerOperation'}
  <OfficerOperation
    {operationId}
    showHp={prefs.showHp}
    exactEnemyHp={prefs.exactEnemyHp}
    onBack={() => (screen = 'home')}
  />
{:else if screen === 'operation'}
  <OperationScreen
    {operationId}
    showHp={prefs.showHp}
    exactEnemyHp={prefs.exactEnemyHp}
    onBack={() => (screen = 'home')}
  />
{:else}
  <Skirmish
    showHp={prefs.showHp}
    exactEnemyHp={prefs.exactEnemyHp}
    {initialDocument}
    {initialPreset}
    returnToMaker={editorSession !== null && initialDocument !== null}
    onOpenInMaker={(document) => {
      editorSession = createSession(document);
      initialDocument = null;
      screen = 'maker';
    }}
    onOpenOperation={initialDocument
      ? undefined
      : (id) => {
          operationId = id;
          screen = 'operation';
        }}
    onBack={() => {
      screen = editorSession !== null && initialDocument !== null ? 'maker' : 'home';
      initialDocument = null;
    }}
  />
{/if}
