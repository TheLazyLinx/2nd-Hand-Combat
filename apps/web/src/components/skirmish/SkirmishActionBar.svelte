<script lang="ts">
  /**
   * Skirmish & Officer Mode battle lifecycle action bar:
   * Start, Pause, Resume, End battle, Reset, Undo/Redo and Clear all (setup, Skirmish only; Clear
   * all confirmed in place),
   * plus presentation-only tactical playback speed
   * (`0.5×`, `1×`, `2×`, `4×`) and optional Pause-on-first-contact toggle.
   * Once the battle is over, an "After-action report" pill reopens the report; while the report
   * is open its own Reset button stands in for this bar's.
   */
  import { PLAYBACK_SPEEDS, type PlaybackSpeed } from '../../lib/types';
  import Icon from '../Icon.svelte';
  import { AAR_TRIGGER_ID } from '../ResultsModal.svelte';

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
    /** Setup only: remove every soldier, squad and gun; omitted where setup cannot be cleared. */
    onClear?: () => void;
    canClear?: boolean;
    /** Setup only: step the deployment back or forward; omitted where setup has no history. */
    onUndo?: () => void;
    onRedo?: () => void;
    canUndo?: boolean;
    canRedo?: boolean;
    onChangeSpeed: (speed: PlaybackSpeed) => void;
    onTogglePauseOnContact: (enabled: boolean) => void;
    /** After the battle: reopen the after-action report, which is open when `reportOpen`. */
    onOpenReport?: () => void;
    reportOpen?: boolean;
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
    onClear,
    canClear = false,
    onUndo,
    onRedo,
    canUndo = false,
    canRedo = false,
    onChangeSpeed,
    onTogglePauseOnContact,
    onOpenReport,
    reportOpen = false,
  }: Props = $props();

  let confirmingClear = $state(false);
  $effect(() => {
    if (phase !== 'setup' || !canClear) confirmingClear = false;
  });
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
          ? canStart
            ? 'Ready to start.'
            : blockingIssue || 'Place at least one soldier on each side.'
          : phase === 'paused'
            ? 'Resume when you are ready.'
            : 'Doctrine stays fixed during battle.'}
      </small>
    {/if}
  </div>
  <div class="playback-controls" aria-label="Playback controls">
    <div class="speed-group" role="group" aria-label="Playback speed">
      {#each PLAYBACK_SPEEDS as s (s)}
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
    {#if phase === 'setup' && onUndo && onRedo}<span class="history-buttons">
        <button
          data-testid="undo-setup"
          aria-label="Undo"
          title="Undo (Ctrl+Z)"
          disabled={busy || !canUndo}
          onclick={onUndo}
        >
          <Icon name="undo" />
        </button><button
          data-testid="redo-setup"
          aria-label="Redo"
          title="Redo (Ctrl+Y)"
          disabled={busy || !canRedo}
          onclick={onRedo}
        >
          <Icon name="redo" />
        </button>
      </span>{/if}{#if phase === 'setup' && onClear}{#if confirmingClear}<span
          class="clear-confirm"
          role="group"
          aria-label="Confirm clear all"
        >
          Remove every soldier, squad and gun? <button
            class="danger"
            data-testid="confirm-clear"
            disabled={busy}
            onclick={() => {
              confirmingClear = false;
              onClear();
            }}
          >
            Clear all
          </button><button onclick={() => (confirmingClear = false)}>Keep</button>
        </span>{:else}<button
          data-testid="clear-forces"
          disabled={busy || !canClear}
          title="Remove every soldier, squad and gun from the map"
          onclick={() => (confirmingClear = true)}
        >
          Clear all
        </button>{/if}{/if}{#if phase === 'setup'}<button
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
      </button>{/if}{#if phase === 'finished' && onOpenReport}<button
        id={AAR_TRIGGER_ID}
        class="report-pill"
        data-testid="aar-reopen"
        aria-haspopup="dialog"
        onclick={onOpenReport}
      >
        After-action report
      </button>{/if}{#if hasStarting && phase !== 'setup' && !reportOpen}<button
        data-testid="reset-battle"
        onclick={onReset}
      >
        Reset
      </button>{/if}
  </div>
</div>

<style>
  .report-pill {
    border-radius: 999px;
    font-weight: 700;
  }
  .history-buttons {
    display: inline-flex;
  }
  .history-buttons button {
    min-width: 34px;
    font-size: 15px;
    line-height: 1;
  }
  .history-buttons button + button {
    border-left: 0;
  }
  .clear-confirm {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    font-weight: 600;
    color: #8a3b22;
  }
  button.danger {
    border-color: #c08b74;
    color: #8a3b22;
  }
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
