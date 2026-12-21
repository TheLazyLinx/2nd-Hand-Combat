/** Keeps Tab and Shift+Tab inside an open dialog, going round from its last control to its first. */
const FOCUSABLE = 'button:not([disabled]), input:not([disabled])';

export function trapTab(event: KeyboardEvent, dialog: HTMLElement): void {
  if (event.key !== 'Tab') return;
  const focusable = [...dialog.querySelectorAll<HTMLElement>(FOCUSABLE)];
  const first = focusable[0];
  const last = focusable[focusable.length - 1];
  if (!first || !last) return;
  const from = document.activeElement;
  // From the dialog itself (a click on its background) Tab goes in at the matching end.
  if (event.shiftKey && (from === first || from === dialog)) {
    event.preventDefault();
    last.focus();
  } else if (!event.shiftKey && from === last) {
    event.preventDefault();
    first.focus();
  }
}
