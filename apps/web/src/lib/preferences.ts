/**
 * Player preferences, kept in `localStorage` under one versioned key.
 *
 * Invariants:
 * - Presentation only. Nothing here changes a battle's outcome: health display, the playback
 *   speed and pause-on-contact a battle starts with (Worker pacing), the keyboard pan speed, the
 *   map layers and which docks are open.
 * - `parsePreferences` never throws. Each field falls back to its default when missing or
 *   invalid, so a later phase can add a field under the same key, and a malformed record costs
 *   only the fields it breaks.
 * - Storage that is blocked (`SecurityError`) or full (`QuotaExceededError`), both
 *   `DOMException`s, degrades to defaults or an unsaved change. Any other error propagates.
 */
import { PLAYBACK_SPEEDS, type PlaybackSpeed } from './types';

export const PREFERENCES_KEY = '2hc:prefs:v1';

/** The keyboard pan speed multiplier's bounds. */
export const PAN_SPEED_RANGE = { min: 0.5, max: 2 } as const;

/** Presentation layers a player can hide; health bars are `Preferences.showHp`. */
export interface MapLayers {
  /** Terrain grid and contours. */
  terrainOverlay: boolean;
  /** Squad cohesion links and formation cues. */
  showSquadCues: boolean;
  /** Heavy MG traverse arcs. */
  showMgArcs: boolean;
  /** Fog-of-war contact and ghost markers. */
  showContacts: boolean;
}

export interface Preferences {
  /** Health bars over soldiers during battle. */
  showHp: boolean;
  /** A visible enemy's exact health under fog of war. */
  exactEnemyHp: boolean;
  /** Playback speed a battle starts at. */
  defaultSpeed: PlaybackSpeed;
  /** Pause at first contact, as a battle starts. */
  pauseOnContact: boolean;
  /** Keyboard camera pan speed, a multiplier in `PAN_SPEED_RANGE`. */
  cameraPanSpeed: number;
  /** Swap bare digits and Alt+digits in Officer Mode. */
  digitsRecallGroups: boolean;
  /** Map layers shown on the battle screens (the Layers popover). */
  layers: MapLayers;
  /** Battle screen docks, remembered as the player leaves them. */
  docks: { left: boolean; right: boolean };
}

export function defaultPreferences(): Preferences {
  return {
    showHp: true,
    exactEnemyHp: true,
    defaultSpeed: 1,
    pauseOnContact: false,
    cameraPanSpeed: 1,
    digitsRecallGroups: false,
    layers: { terrainOverlay: true, showSquadCues: true, showMgArcs: true, showContacts: true },
    docks: { left: true, right: true },
  };
}

function record(value: unknown): Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
    ? (value as Record<string, unknown>)
    : {};
}

function flag(value: unknown, fallback: boolean): boolean {
  return typeof value === 'boolean' ? value : fallback;
}

function speed(value: unknown, fallback: PlaybackSpeed): PlaybackSpeed {
  return PLAYBACK_SPEEDS.find((s) => s === value) ?? fallback;
}

function panSpeed(value: unknown, fallback: number): number {
  return typeof value === 'number' && value >= PAN_SPEED_RANGE.min && value <= PAN_SPEED_RANGE.max
    ? value
    : fallback;
}

/** Preferences from a stored JSON string (`null` when nothing is stored). */
export function parsePreferences(raw: string | null): Preferences {
  const defaults = defaultPreferences();
  if (raw === null) return defaults;
  let parsed: unknown;
  try {
    parsed = JSON.parse(raw);
  } catch (e) {
    if (e instanceof SyntaxError) return defaults;
    throw e;
  }
  const p = record(parsed);
  const layers = record(p.layers);
  const docks = record(p.docks);
  return {
    showHp: flag(p.showHp, defaults.showHp),
    exactEnemyHp: flag(p.exactEnemyHp, defaults.exactEnemyHp),
    defaultSpeed: speed(p.defaultSpeed, defaults.defaultSpeed),
    pauseOnContact: flag(p.pauseOnContact, defaults.pauseOnContact),
    digitsRecallGroups: flag(p.digitsRecallGroups, defaults.digitsRecallGroups),
    cameraPanSpeed: panSpeed(p.cameraPanSpeed, defaults.cameraPanSpeed),
    layers: {
      terrainOverlay: flag(layers.terrainOverlay, defaults.layers.terrainOverlay),
      showSquadCues: flag(layers.showSquadCues, defaults.layers.showSquadCues),
      showMgArcs: flag(layers.showMgArcs, defaults.layers.showMgArcs),
      showContacts: flag(layers.showContacts, defaults.layers.showContacts),
    },
    docks: {
      left: flag(docks.left, defaults.docks.left),
      right: flag(docks.right, defaults.docks.right),
    },
  };
}

/** `localStorage`, or `null` when the browser blocks it. */
function storage(): Storage | null {
  try {
    return window.localStorage;
  } catch (e) {
    if (e instanceof DOMException) return null;
    throw e;
  }
}

/** The saved preferences, or the defaults when none are saved or storage is unavailable. */
export function loadPreferences(): Preferences {
  const store = storage();
  if (!store) return defaultPreferences();
  try {
    return parsePreferences(store.getItem(PREFERENCES_KEY));
  } catch (e) {
    if (e instanceof DOMException) return defaultPreferences();
    throw e;
  }
}

/** Saves `prefs`; `false` when storage is blocked or full (the change lasts this visit only). */
export function savePreferences(prefs: Preferences): boolean {
  const store = storage();
  if (!store) return false;
  try {
    store.setItem(PREFERENCES_KEY, JSON.stringify(prefs));
    return true;
  } catch (e) {
    if (e instanceof DOMException) return false;
    throw e;
  }
}
