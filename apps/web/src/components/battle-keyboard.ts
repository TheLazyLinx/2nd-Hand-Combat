/**
 * Map keyboard controller for Skirmish, Officer Mode and Map Maker. Every
 * key goes through `matchShortcut` (`lib/battle-shortcuts.ts`); the screen's own shortcuts are
 * asked first, then this controller handles the shared ones:
 * - held `WASD` / arrows (by position, so `ZQSD` on AZERTY) pan the camera at the saved
 *   `cameraPanSpeed`, until the key is released or the window loses focus;
 * - `0` or `Home` fits the map;
 * - with a live battle, `Space` pauses or resumes it and `Shift+1`–`Shift+4` set 0.5×–4×. Neither
 *   does anything in setup, so a stray Space never starts a battle.
 * Unmodified `1`–`7` are left to the screen (Officer Mode tools).
 *
 * Invariant: presentation and playback pacing only; never changes a battle's outcome.
 */
import { matchShortcut, type PanVector, type ShortcutAction } from '../lib/battle-shortcuts';
import type { Battlefield } from '../lib/battlefield';
import { releaseUsedControls } from '../lib/keyboard';
import type { LiveBattle } from './live-battle.svelte';
import { preferences } from './preferences.svelte';

export interface BattleKeyboardOptions {
  battlefield: () => Battlefield | null;
  /** Present while the screen accepts local command or deployment edits. */
  edits?: () => LiveBattle['edits'] | null;
  /** The battle whose playback `Space` and `Shift+1`–`4` control; none in Map Maker. */
  playback?: Pick<LiveBattle, 'phase' | 'pause' | 'resume' | 'changeSpeed'>;
  /** The screen's own shortcuts, asked first; `true` when it handled `action`. */
  onAction?: (action: ShortcutAction, event: KeyboardEvent) => boolean;
  /** While this is true (a dialog is open) only `onAction` sees keys. */
  blocked?: () => boolean;
}

const sign = (v: number): -1 | 0 | 1 => (v > 0 ? 1 : v < 0 ? -1 : 0);

/** Listens on `window` until the returned function is called. */
export function attachBattleKeyboard(options: BattleKeyboardOptions): () => void {
  /** Held pan keys by `event.code`, so a key's release stops its own direction. */
  const held = new Map<string, PanVector>();

  const applyPan = () => {
    let x = 0;
    let y = 0;
    for (const v of held.values()) {
      x += v.x;
      y += v.y;
    }
    options.battlefield()?.setPan(sign(x), sign(y), preferences.value.cameraPanSpeed);
  };

  const shared = (action: ShortcutAction, event: KeyboardEvent) => {
    const playback = options.playback;
    const live = playback?.phase === 'running' || playback?.phase === 'paused';
    switch (action.kind) {
      case 'undo':
      case 'redo':
        options.edits?.()?.travel(action.kind);
        return;
      case 'pan':
        event.preventDefault();
        if (!held.has(event.code)) {
          held.set(event.code, action.vector);
          applyPan();
        }
        return;
      case 'fit':
        event.preventDefault();
        options.battlefield()?.fit();
        return;
      case 'togglePause':
        if (!live || !playback) return;
        // Also keeps a focused button from being pressed by the same Space.
        event.preventDefault();
        if (playback.phase === 'running') playback.pause();
        else playback.resume();
        return;
      case 'speed':
        if (!live || !playback) return;
        event.preventDefault();
        playback.changeSpeed(action.speed);
        return;
      default:
        return;
    }
  };

  const keydown = (event: KeyboardEvent) => {
    if (event.defaultPrevented) return;
    const action = matchShortcut(event);
    if (action?.kind === 'undo' || action?.kind === 'redo') event.preventDefault();
    if (event.repeat && action && action.kind !== 'pan') {
      if (action.kind === 'togglePause') event.preventDefault();
      return;
    }
    if (!action) return;
    if (options.onAction?.(action, event)) return;
    if (options.blocked?.()) return;
    shared(action, event);
  };
  const keyup = (event: KeyboardEvent) => {
    if (held.delete(event.code)) applyPan();
  };
  const release = () => {
    if (held.size === 0) return;
    held.clear();
    applyPan();
  };

  const detachRelease = releaseUsedControls();
  window.addEventListener('keydown', keydown);
  window.addEventListener('keyup', keyup);
  window.addEventListener('blur', release);
  return () => {
    detachRelease();
    window.removeEventListener('keydown', keydown);
    window.removeEventListener('keyup', keyup);
    window.removeEventListener('blur', release);
    release();
  };
}
