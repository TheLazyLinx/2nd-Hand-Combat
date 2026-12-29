/**
 * The one keyboard shortcut matcher. Screens and the battle keyboard
 * controller ask `matchShortcut` what a key event means instead of reading `event.key` or
 * `event.code` themselves. Pure: no app state, no DOM changes.
 *
 * Keyboard-layout rule. A shortcut is matched either by the key's **position** or by its
 * **letter**:
 * - Position (`event.code`): camera movement (`KeyW`/`KeyA`/`KeyS`/`KeyD` and the arrows, so
 *   `ZQSD` on AZERTY), the digit row (`Digit0`–`Digit9`) and `Space`. On AZERTY the unshifted
 *   digit row types `&é"'(-è`, and shifted digits on QWERTY report `!@#$`, so digits are never
 *   matched by `event.key`. Unmodified `Numpad0`–`Numpad9` count as digits; `Shift+Numpad` does
 *   not (with Num Lock on, Windows sends navigation keys instead).
 * - Letter (`event.key`, case-insensitive): mnemonics whose meaning is the letter printed on the
 *   key: Ctrl/Cmd+Z and Ctrl/Cmd+Y (undo, redo), G, F, R, Delete, Esc and `?`.
 * Camera keys take precedence over letters, so a layout that types `r` at the `KeyS` position
 * (Colemak) pans there.
 *
 * A shortcut is ignored while the focused control needs its key (`controlNeedsKey`: a text field or
 * select needs typing keys, a slider its arrows, a tick box Space), and while an input method is
 * composing.
 */
import { controlNeedsKey } from './keyboard';
import { PLAYBACK_SPEEDS, type PlaybackSpeed } from './types';

/** A held camera key's direction, in screen axes (`y` grows downward). */
export interface PanVector {
  x: -1 | 0 | 1;
  y: -1 | 0 | 1;
}

export type ShortcutAction =
  | { kind: 'pan'; vector: PanVector }
  | { kind: 'togglePause' }
  | { kind: 'speed'; speed: PlaybackSpeed }
  | { kind: 'fit' }
  /** Unmodified digits for Officer Mode orders or group recall. */
  | { kind: 'digit'; digit: number }
  /** Alt + `1`–`9`, for Officer Mode's groups of squads: browsers keep Ctrl + a digit. */
  | { kind: 'recallGroup'; digit: number }
  | { kind: 'undo' }
  | { kind: 'redo' }
  /** Delete, or Backspace (`backspace`), which Map Maker leaves alone. */
  | { kind: 'delete'; backspace: boolean }
  | { kind: 'escape' }
  | { kind: 'help' }
  | { kind: 'group' }
  | { kind: 'formation' }
  | { kind: 'rotate'; reverse: boolean };

/** The fields of a `KeyboardEvent` the matcher reads. */
export type ShortcutEvent = Pick<
  KeyboardEvent,
  'key' | 'code' | 'shiftKey' | 'ctrlKey' | 'metaKey' | 'altKey' | 'isComposing' | 'target'
>;

const PAN_CODES: Readonly<Record<string, PanVector>> = {
  KeyW: { x: 0, y: -1 },
  ArrowUp: { x: 0, y: -1 },
  KeyS: { x: 0, y: 1 },
  ArrowDown: { x: 0, y: 1 },
  KeyA: { x: -1, y: 0 },
  ArrowLeft: { x: -1, y: 0 },
  KeyD: { x: 1, y: 0 },
  ArrowRight: { x: 1, y: 0 },
};

/** The digit (0–9) at a digit-row or numpad position, or `null`. */
function digitAt(code: string): { digit: number; numpad: boolean } | null {
  const row = /^Digit(\d)$/.exec(code);
  if (row) return { digit: Number(row[1]), numpad: false };
  const pad = /^Numpad(\d)$/.exec(code);
  return pad ? { digit: Number(pad[1]), numpad: true } : null;
}

/** The camera direction of a pan key (by position), or `null`. Used on `keyup` too. */
export function panVectorOf(code: string): PanVector | null {
  return PAN_CODES[code] ?? null;
}

/** What `event` asks for, or `null` when it is no shortcut (or must be ignored). */
export function matchShortcut(event: ShortcutEvent): ShortcutAction | null {
  if (event.isComposing) return null;
  const letter = event.key.toLowerCase();
  // A dropdown can stay focused after a keyboard selection. It has no native text history.
  const historyInSelect =
    (event.ctrlKey || event.metaKey) &&
    (letter === 'z' || letter === 'y') &&
    (event.target as HTMLElement | null)?.tagName === 'SELECT';
  if (!historyInSelect && controlNeedsKey(event)) return null;
  if (event.ctrlKey || event.metaKey) {
    if (event.altKey) return null;
    if (letter === 'z') return { kind: event.shiftKey ? 'redo' : 'undo' };
    if (letter === 'y') return { kind: 'redo' };
    return null;
  }
  if (event.altKey) {
    const group = event.shiftKey ? null : digitAt(event.code);
    return group && !group.numpad && group.digit > 0
      ? { kind: 'recallGroup', digit: group.digit }
      : null;
  }

  const pan = panVectorOf(event.code);
  if (pan) return { kind: 'pan', vector: pan };
  if (event.code === 'Space') return event.shiftKey ? null : { kind: 'togglePause' };
  const digit = digitAt(event.code);
  if (digit) {
    if (event.shiftKey) {
      // Shift + the digit row's 1–4: 0.5×, 1×, 2×, 4×.
      const speed =
        digit.numpad || digit.digit === 0 ? undefined : PLAYBACK_SPEEDS[digit.digit - 1];
      return speed !== undefined ? { kind: 'speed', speed } : null;
    }
    if (digit.digit === 0) return { kind: 'fit' };
    return digit.digit <= 9 ? { kind: 'digit', digit: digit.digit } : null;
  }

  if (event.key === 'Home') return { kind: 'fit' };
  if (event.key === 'Escape') return { kind: 'escape' };
  if (event.key === '?') return { kind: 'help' };
  if (event.key === 'Delete' || event.key === 'Backspace') {
    return { kind: 'delete', backspace: event.key === 'Backspace' };
  }
  if (letter === 'g') return { kind: 'group' };
  if (letter === 'f') return { kind: 'formation' };
  if (letter === 'r') return { kind: 'rotate', reverse: event.shiftKey };
  return null;
}
