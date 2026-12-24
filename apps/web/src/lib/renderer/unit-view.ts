/**
 * Per-soldier render state (`UnitView`) and its batched overlays: the sprite's posture style
 * (`bodySpriteStyle`), fog/viewport visibility of the sprite and id label, the selection ring, status rings (WIA, surrender, broken, pinned,
 * charging, shaken, wary, lightly wounded) and the condition bar.
 *
 * Invariant: presentation only; reads snapshot-derived view state, never simulation state.
 */

import type { Graphics, Sprite, Text } from 'pixi.js';
import type { Behavior, MoraleStateKind } from '../types';
import type { MapView } from './map-view';
import type { UnitRole } from './unit-textures';

export interface UnitView {
  id: number;
  sprite: Sprite;
  label: Text | null;
  from: { x: number; y: number };
  target: { x: number; y: number };
  x: number;
  y: number;
  started: number;
  textureKey: string;
  role: UnitRole;
  /** `null` when the frame withholds the soldier's exact HP: no health bar is drawn. */
  hp: number | null;
  maxHp: number;
  hasState: boolean;
  dead: boolean;
  incapacitated: boolean;
  lightlyWounded: boolean;
  bleeding: boolean;
  surrendered: boolean;
  prone: boolean;
  kneeling: boolean;
  crouched: boolean;
  ducked: boolean;
  moraleState: MoraleStateKind | null;
  behavior: Behavior | null;
  hiddenByFog: boolean;
  /** Out of the Officer Mode commander's sight: drawn faded where last seen or reported. */
  reported: boolean;
  visible: boolean;
}

/** How a soldier's sprite is scaled and shaded for the way he holds his body. */
export interface BodySpriteStyle {
  scaleX: number;
  scaleY: number;
  tint: number;
}

const SPRITE_SCALE = 0.01;
/** Each step lower (kneeling, crouched to cover) shows a slightly smaller silhouette from above. */
const LOWER_STEP = 0.92;
/** Ducked below his cover: a small, shaded silhouette, his head down behind the wall. */
const DUCKED_SCALE = 0.0078;
const DUCKED_TINT = 0x8c8c8c;
const NO_TINT = 0xffffff;

/**
 * Sprite scale and shade for a soldier's posture (ADR 0025, ADR 0027): men lying down
 * (incapacitated or prone) are stretched out; standing, kneeling, and crouched to cover shrink a
 * step at a time; ducked behind cover between shots is smallest and shaded. A soldier
 * alternating between firing over his cover and ducking behind it bobs in and out of view.
 */
export function bodySpriteStyle(
  body: Pick<UnitView, 'incapacitated' | 'prone' | 'kneeling' | 'crouched' | 'ducked'>,
): BodySpriteStyle {
  if (body.incapacitated) return { scaleX: 0.011, scaleY: 0.0065, tint: NO_TINT };
  if (body.prone) return { scaleX: 0.011, scaleY: 0.007, tint: NO_TINT };
  if (body.ducked) return { scaleX: DUCKED_SCALE, scaleY: DUCKED_SCALE, tint: DUCKED_TINT };
  let scale = SPRITE_SCALE;
  if (body.kneeling) scale *= LOWER_STEP;
  if (body.crouched) scale *= LOWER_STEP;
  return { scaleX: scale, scaleY: scale, tint: NO_TINT };
}

/** Shows or hides `view`'s sprite and label for fog, viewport and label policy. */
export function syncUnitVisibility(
  view: UnitView,
  mapView: MapView,
  showLabels: boolean,
  selectedIds: ReadonlySet<number>,
) {
  const visible = !view.hiddenByFog && mapView.inView(view.x, view.y);
  view.visible = visible;
  view.sprite.visible = visible;
  if (visible) {
    view.sprite.position.set(view.x, view.y);
  }
  if (view.label) {
    const labelVisible = visible && (showLabels || selectedIds.has(view.id));
    view.label.visible = labelVisible;
    if (labelVisible) view.label.position.set(view.x, view.y + 0.4);
  }
}

/**
 * Draws `view`'s selection ring, status ring and (when `showHp`) condition bar onto `g`; `true`
 * when it drew a condition bar.
 */
export function drawUnitStatus(
  g: Graphics,
  view: UnitView,
  selected: boolean,
  showHp: boolean,
): boolean {
  if (selected) {
    g.circle(view.x, view.y, 0.48).stroke({ color: 0xf6e3ad, width: 0.07 });
  }
  if (view.hasState && !view.dead) {
    if (view.incapacitated) {
      g.circle(view.x, view.y, 0.37).stroke({
        color: view.bleeding ? 0xc93b34 : 0xcfa05a,
        width: 0.06,
        alpha: 0.9,
      });
    } else if (view.surrendered) {
      g.circle(view.x, view.y, 0.38).stroke({ color: 0xf4f0e4, width: 0.06, alpha: 0.9 });
    } else if (view.moraleState === 'broken' || view.behavior === 'routing') {
      g.circle(view.x, view.y, 0.4).stroke({ color: 0xd94b3d, width: 0.06, alpha: 0.9 });
    } else if (view.moraleState === 'pinned' || view.behavior === 'pinned') {
      g.circle(view.x, view.y, 0.39).stroke({ color: 0xe08b36, width: 0.06, alpha: 0.9 });
    } else if (view.behavior === 'charging' || view.behavior === 'melee') {
      g.circle(view.x, view.y, 0.41).stroke({ color: 0xeef4fa, width: 0.06, alpha: 0.9 });
    } else if (view.moraleState === 'shaken') {
      g.circle(view.x, view.y, 0.37).stroke({ color: 0xd9a74a, width: 0.05, alpha: 0.75 });
    } else if (view.moraleState === 'wary') {
      g.circle(view.x, view.y, 0.36).stroke({ color: 0xa9a04e, width: 0.05, alpha: 0.75 });
    } else if (view.lightlyWounded) {
      g.circle(view.x, view.y, 0.36).stroke({
        color: view.bleeding ? 0xd9534f : 0xcf8b42,
        width: 0.05,
        alpha: 0.75,
      });
    }
  }
  if (showHp && view.hasState && !view.surrendered && view.hp !== null) {
    const ratio = Math.max(0, Math.min(1, view.hp / view.maxHp));
    const fill = view.incapacitated ? 0xc94a3c : view.lightlyWounded ? 0xd99b52 : 0xe4c77e;
    g.rect(view.x - 0.4, view.y - 0.65, 0.8, 0.09).fill(0x302f25);
    g.rect(view.x - 0.4, view.y - 0.65, 0.8 * ratio, 0.09).fill(fill);
    return true;
  }
  return false;
}
