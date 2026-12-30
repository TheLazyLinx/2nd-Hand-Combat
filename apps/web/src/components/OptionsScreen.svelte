<script lang="ts">
  /**
   * Options screen: fullscreen, and every saved preference (health
   * display, the speed and pause-on-contact a battle starts with, the keyboard pan speed, the map
   * layers, the battle screens' docks), with a reset to defaults. Edits go straight to the
   * preference store, which saves them.
   */
  import { onMount } from 'svelte';
  import { PAN_SPEED_RANGE, type MapLayers } from '../lib/preferences';
  import { PLAYBACK_SPEEDS, type PlaybackSpeed } from '../lib/types';
  import { preferences } from './preferences.svelte';

  interface Props {
    onBack: () => void;
  }

  let { onBack }: Props = $props();

  let fullscreen = $state(false);
  let error = $state('');
  const prefs = $derived(preferences.value);
  const MARKS: { key: keyof MapLayers; label: string }[] = [
    { key: 'showSquadCues', label: 'Squad cues' },
    { key: 'showMgArcs', label: 'MG arcs' },
    { key: 'showContacts', label: 'Contacts' },
  ];

  async function toggleFullscreen() {
    error = '';
    try {
      if (document.fullscreenElement) await document.exitFullscreen();
      else await document.documentElement.requestFullscreen();
    } catch (e) {
      error = `Fullscreen unavailable: ${e instanceof Error ? e.message : String(e)}`;
    }
  }

  onMount(() => {
    const change = () => {
      fullscreen = !!document.fullscreenElement;
    };
    change();
    document.addEventListener('fullscreenchange', change);
    return () => document.removeEventListener('fullscreenchange', change);
  });
</script>

<main class="options-page">
  <header class="topbar">
    <button class="back" onclick={onBack}>&larr; Back</button><span> FIELD MANUAL / OPTIONS </span>
  </header>
  <section class="options-card">
    <p class="eyebrow">Preferences / 01</p>
    <h1>Options<span class="period">.</span></h1>
    <p>Make the battlefield your own. Changes are saved in this browser.</p>
    <div class="option-row">
      <div><strong>Fullscreen</strong><small>{fullscreen ? 'On' : 'Off'}</small></div>
      <button onclick={toggleFullscreen}>
        {fullscreen ? 'Exit fullscreen' : 'Enter fullscreen'}
      </button>
    </div>
    <div class="option-row">
      <div>
        <strong>Health indicators</strong><small>Show health above soldiers during battle</small>
      </div>
      <label class="check">
        <input
          type="checkbox"
          checked={prefs.showHp}
          onchange={(e) => preferences.update({ showHp: e.currentTarget.checked })}
        /> Show
      </label>
    </div>
    <div class="option-row">
      <div>
        <strong>Exact enemy health</strong><small>
          Show the health of enemies you can see. Off hides it under fog of war; the All-seeing view
          always shows it.
        </small>
      </div>
      <label class="check">
        <input
          type="checkbox"
          aria-label="Exact enemy health"
          checked={prefs.exactEnemyHp}
          onchange={(e) => preferences.update({ exactEnemyHp: e.currentTarget.checked })}
        /> Show
      </label>
    </div>
    <div class="option-row">
      <div>
        <strong>Battle speed</strong><small>The playback speed a battle starts at</small>
      </div>
      <select
        aria-label="Default playback speed"
        data-testid="pref-default-speed"
        value={String(prefs.defaultSpeed)}
        onchange={(e) =>
          preferences.update({ defaultSpeed: Number(e.currentTarget.value) as PlaybackSpeed })}
      >
        {#each PLAYBACK_SPEEDS as s (s)}<option value={String(s)}>{s}&times;</option>{/each}
      </select>
    </div>
    <div class="option-row">
      <div>
        <strong>Pause on contact</strong><small>Battles start set to pause at first contact</small>
      </div>
      <label class="check">
        <input
          type="checkbox"
          aria-label="Pause on first contact"
          checked={prefs.pauseOnContact}
          onchange={(e) => preferences.update({ pauseOnContact: e.currentTarget.checked })}
        /> On
      </label>
    </div>
    <div class="option-row">
      <div>
        <strong>Terrain grid</strong><small>Grid and contours on battle maps when they open</small>
      </div>
      <label class="check">
        <input
          type="checkbox"
          aria-label="Terrain grid on battle maps"
          checked={prefs.layers.terrainOverlay}
          onchange={(e) =>
            preferences.update({
              layers: { ...prefs.layers, terrainOverlay: e.currentTarget.checked },
            })}
        /> On
      </label>
    </div>
    <div class="option-row">
      <div>
        <strong>Map marks</strong><small>Also under Layers above each battle map</small>
      </div>
      <span class="option-pair">
        {#each MARKS as mark (mark.key)}<label class="check">
            <input
              type="checkbox"
              checked={prefs.layers[mark.key]}
              onchange={(e) =>
                preferences.update({
                  layers: { ...prefs.layers, [mark.key]: e.currentTarget.checked },
                })}
            />
            {mark.label}
          </label>{/each}
      </span>
    </div>
    <div class="option-row">
      <div>
        <strong>Officer Mode number keys</strong>
        <small>
          {prefs.digitsRecallGroups ? 'Alt + 1–7 selects orders.' : 'Alt + 1–9 recalls groups.'} Shift
          + 1–4 sets speed.
        </small>
      </div>
      <select
        aria-label="Officer Mode number keys"
        value={prefs.digitsRecallGroups ? 'groups' : 'orders'}
        onchange={(e) =>
          preferences.update({ digitsRecallGroups: e.currentTarget.value === 'groups' })}
      >
        <option value="orders">1–7 for orders</option>
        <option value="groups">1–9 for groups</option>
      </select>
    </div>
    <div class="option-row">
      <div>
        <strong>Camera pan speed</strong><small>W A S D and the arrow keys pan the map</small>
      </div>
      <label class="check">
        <input
          type="range"
          aria-label="Camera pan speed"
          data-testid="pref-pan-speed"
          min={PAN_SPEED_RANGE.min}
          max={PAN_SPEED_RANGE.max}
          step="0.25"
          value={prefs.cameraPanSpeed}
          oninput={(e) => preferences.update({ cameraPanSpeed: Number(e.currentTarget.value) })}
        />
        {prefs.cameraPanSpeed}&times;
      </label>
    </div>
    <div class="option-row">
      <div>
        <strong>Side panels</strong><small>
          Battle screens remember the panels you leave open or closed
        </small>
      </div>
      <span class="option-pair">
        <label class="check">
          <input
            type="checkbox"
            aria-label="Left panel open"
            checked={prefs.docks.left}
            onchange={(e) =>
              preferences.update({ docks: { ...prefs.docks, left: e.currentTarget.checked } })}
          /> Left
        </label>
        <label class="check">
          <input
            type="checkbox"
            aria-label="Right panel open"
            checked={prefs.docks.right}
            onchange={(e) =>
              preferences.update({ docks: { ...prefs.docks, right: e.currentTarget.checked } })}
          /> Right
        </label>
      </span>
    </div>
    <div class="option-row">
      <div><strong>Reset</strong><small>Restore every preference above to its default</small></div>
      <button data-testid="reset-preferences" onclick={() => preferences.reset()}>
        Reset preferences to defaults
      </button>
    </div>
    {#if !preferences.saved}<p class="error" role="status" data-testid="preferences-unsaved">
        This browser is not saving preferences; changes last until you close the page.
      </p>{/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  </section>
</main>

<style>
  .option-pair {
    display: flex;
    gap: var(--space-3);
  }
</style>
