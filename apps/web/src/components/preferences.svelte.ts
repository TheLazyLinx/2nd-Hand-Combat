/**
 * The app-wide preference store (UI_IMPROVEMENTS U1): the saved `Preferences`, read by Home,
 * Options and the battle screens, and saved on every change through `lib/preferences.ts`.
 *
 * Invariant: `value` is replaced whole on every change, never mutated, so it can be passed to
 * `structuredClone` and `JSON.stringify` freely.
 */
import {
  defaultPreferences,
  loadPreferences,
  savePreferences,
  type Preferences,
} from '../lib/preferences';

class PreferenceStore {
  value = $state.raw<Preferences>(loadPreferences());
  /** `false` after the browser refused to save a change (it lasts this visit only). */
  saved = $state(true);

  update(patch: Partial<Preferences>) {
    this.value = { ...this.value, ...patch };
    this.saved = savePreferences(this.value);
  }

  /** Saves a battle screen's dock state when it differs from the saved one. */
  rememberDocks(left: boolean, right: boolean) {
    const docks = this.value.docks;
    if (docks.left !== left || docks.right !== right) this.update({ docks: { left, right } });
  }

  reset() {
    this.value = defaultPreferences();
    this.saved = savePreferences(this.value);
  }
}

export const preferences = new PreferenceStore();
