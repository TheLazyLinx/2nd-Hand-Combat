/**
 * Keyboard helpers shared by the screens' global shortcuts. Pure DOM checks; no app state.
 */

/** True when a key event's target is a text field, select or editable element, where single-key
 * shortcuts (Delete, R, G) must not fire. */
export function isTypingTarget(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null;
  return !!el && (el.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(el.tagName));
}
