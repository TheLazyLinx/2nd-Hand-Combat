/**
 * Keyboard helpers shared by the screens' global shortcuts: the typing-target check and the
 * labels printed on the player's keys. DOM reads only; no app state.
 */

/** True when a key event's target is a text field, select or editable element, where single-key
 * shortcuts (Delete, R, G) must not fire. */
export function isTypingTarget(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null;
  return !!el && (el.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(el.tagName));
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
