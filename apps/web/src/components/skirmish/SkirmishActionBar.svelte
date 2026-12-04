<script lang="ts">
  /**
   * Skirmish & Officer Mode battle lifecycle action bar:
   * Start, Pause, Resume, End battle, Reset, plus presentation-only tactical playback speed
   * (`0.5×`, `1×`, `2×`, `4×`) and optional Pause-on-first-contact toggle (Sprint E Phase 25).
   */
  import type { PlaybackSpeed } from '../../lib/types';

  const SPEEDS: readonly PlaybackSpeed[] = [0.5, 1, 2, 4];

  interface Props {
    phase: 'loading' | 'setup' | 'running' | 'paused' | 'finished' | 'error';
    busy: boolean;
    canStart: boolean;
    blockingIssue?: string;
    hasStarting: boolean;
    speed: PlaybackSpeed;
    pauseOnContact: boolean;
    autoPausedReason?: 'contact' | null;
    onStart: () => void;
    onPause: () => void;
    onResume: () => void;
    onEndBattle: () => void;
    onReset: () => void;
    onChangeSpeed: (speed: PlaybackSpeed) => void;
    onTogglePauseOnContact: (enabled: boolean) => void;
  }

  let {
    phase,
    busy,
    canStart,
    blockingIssue = '',
    hasStarting,
    speed,
    pauseOnContact,
    autoPausedReason = null,
    onStart,
    onPause,
    onResume,
    onEndBattle,
    onReset,
    onChangeSpeed,
    onTogglePauseOnContact,
  }: Props = $props();
</script>

<div class="action-bar">
  <div>
    <strong>
      {phase === 'setup'
        ? 'Prepare your forces'
        : phase === 'finished'
          ? 'Battle complete'
          : phase === 'paused'
            ? autoPausedReason === 'contact'
              ? 'Paused on first contact'
              : 'Battle paused'
            : 'Battle in progress'}
    </strong>
    {#if phase === 'paused' && autoPausedReason === 'contact'}
      <small data-testid="paused-on-contact">First contact detected — resume when ready.</small>
    {:else}
      <small>
        {phase === 'setup'
          ? blockingIssue || 'Place at least one soldier on each side.'
          : phase === 'paused'
            ? 'Resume when you are ready.'
            : 'Doctrine stays fixed during battle.'}
      </small>
    {/if}
  </div>
  <div class="playback-controls" aria-label="Playback controls">
    <div class="speed-group" role="group" aria-label="Playback speed">
      {#each SPEEDS as s (s)}
        <button
          type="button"
          class="speed-btn"
          class:active={speed === s}
          data-testid={`speed-${s}`}
          aria-pressed={speed === s}
          onclick={() => onChangeSpeed(s)}
        >
          {s}&times;
        </button>
      {/each}
    </div>
    <label class="contact-toggle">
      <input
        type="checkbox"
        data-testid="pause-on-contact"
        checked={pauseOnContact}
        onchange={(e) => onTogglePauseOnContact(e.currentTarget.checked)}
      />
      Pause on contact
    </label>
  </div>
  <div class="actions">
    {#if phase === 'setup'}<button
        class="primary"
        data-testid="start-battle"
        disabled={busy || !canStart}
        onclick={onStart}
      >
        Start battle <span>&rarr;</span>
      </button>{:else if phase === 'running'}<button
        class="primary"
        data-testid="pause-battle"
        onclick={onPause}
      >
        Pause battle
      </button>{:else if phase === 'paused'}<button
        class="primary"
        data-testid="resume-battle"
        onclick={onResume}
      >
        Resume battle
      </button>{/if}{#if phase === 'running' || phase === 'paused'}<button
        data-testid="end-battle"
        onclick={onEndBattle}
      >
        End battle
      </button>{/if}{#if hasStarting && phase !== 'setup'}<button
        data-testid="reset-battle"
        onclick={onReset}
      >
        Reset
      </button>{/if}
  </div>
</div>

<style>
  .playback-controls {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
  }
  .speed-group {
    display: inline-flex;
    border: 1px solid #a5aa98;
  }
  .speed-btn {
    border: none;
    border-right: 1px solid #c6cab9;
    background: transparent;
    color: #364033;
    padding: 7px 10px;
    font-size: 11px;
    font-weight: 700;
    cursor: pointer;
  }
  .speed-btn:last-child {
    border-right: none;
  }
  .speed-btn.active {
    background: #364033;
    color: #f4efe1;
  }
  .contact-toggle {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    font-weight: 600;
    color: #485042;
    cursor: pointer;
    user-select: none;
  }
</style>
