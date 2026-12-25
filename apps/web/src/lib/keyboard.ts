/**
 * Keyboard helpers shared by the screens' global shortcuts: which keys a focused control needs
 * itself, letting go of controls used with the pointer, and the labels printed on the player's
 * keys. No app state.
 */

/** Input types that take no text. */
const TEXTLESS_INPUTS: ReadonlySet<string> = new Set([
  'checkbox',
  'radio',
  'range',
  'button',
  'submit',
  'reset',
  'color',
  'file',
  'image',
]);
const SLIDER_KEYS: ReadonlySet<string> = new Set([
  'ArrowLeft',
  'ArrowRight',
  'ArrowUp',
  'ArrowDown',
  'Home',
  'End',
  'PageUp',
  'PageDown',
]);

/**
 * True when the focused control needs this key itself, so that no single-key shortcut may take it:
 * a text field or an open choice (type-ahead) needs them all, a slider its arrows, a tick box Space.
 */
export function controlNeedsKey(event: Pick<KeyboardEvent, 'target' | 'key' | 'code'>): boolean {
  const el = event.target as HTMLElement | null;
  if (!el) return false;
  if (el.isContentEditable || el.tagName === 'TEXTAREA' || el.tagName === 'SELECT') return true;
  if (el.tagName !== 'INPUT') return false;
  const { type } = el as HTMLInputElement;
  if (!TEXTLESS_INPUTS.has(type)) return true;
  if (type === 'range') return SLIDER_KEYS.has(event.key);
  if (type === 'radio') return event.code === 'Space' || event.key.startsWith('Arrow');
  return event.code === 'Space';
}

/**
 * Lets go of a tick box or dropdown once it has been used with the pointer, so that the next key is
 * a shortcut again: Space pauses the battle rather than unticking the box. Someone who works the
 * controls from the keyboard keeps his place. In a panel or dialog that takes focus itself
 * (`tabindex="-1"`) the panel gets it, so that its own keys (Esc) go on working. Returns a function
 * that stops this.
 */
export function releaseUsedControls(): () => void {
  let byPointer = false;
  const pointer = () => (byPointer = true);
  const key = () => (byPointer = false);
  const change = (event: Event) => {
    const el = event.target as HTMLElement | null;
    const oneShot =
      el?.tagName === 'SELECT' ||
      (el?.tagName === 'INPUT' && ['checkbox', 'radio'].includes((el as HTMLInputElement).type));
    if (!byPointer || !el || !oneShot) return;
    const panel = el.closest<HTMLElement>('[tabindex="-1"]');
    if (panel) panel.focus({ preventScroll: true });
    else el.blur();
  };
  window.addEventListener('pointerdown', pointer, true);
  window.addEventListener('keydown', key, true);
  window.addEventListener('change', change);
  return () => {
    window.removeEventListener('pointerdown', pointer, true);
    window.removeEventListener('keydown', key, true);
    window.removeEventListener('change', change);
  };
}

/** The Keyboard Map API (Chromium), declared locally: `navigator.keyboard.getLayoutMap()`. */
interface KeyboardLayoutMap {
  get(code: string): string | undefined;
}
interface LayoutKeyboard {
  getLayoutMap(): Promise<KeyboardLayoutMap>;
}

/** A key position's US label: `KeyW` → `W`, `Digit1` → `1`. */
export function usKeyLabel(code: string): string {
  return code.replace(/^(Key|Digit)/, '');
}

/**
 * Labels for key positions (`event.code`) as printed on the player's own keyboard, e.g. `Z` for
 * `KeyW` on AZERTY. Falls back to US labels where the Keyboard Map API is missing or refuses
 * (it rejects with a `DOMException`, e.g. in a cross-origin frame).
 */
export async function keyLabeller(): Promise<(code: string) => string> {
  const keyboard = (navigator as Navigator & { keyboard?: LayoutKeyboard }).keyboard;
  let layout: KeyboardLayoutMap | null = null;
  if (keyboard && typeof keyboard.getLayoutMap === 'function') {
    try {
      layout = await keyboard.getLayoutMap();
    } catch (e) {
      if (!(e instanceof DOMException)) throw e;
    }
  }
  return (code) => layout?.get(code)?.toUpperCase() ?? usKeyLabel(code);
}
