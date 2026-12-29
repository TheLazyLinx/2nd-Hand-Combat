/**
 * Public Battlefield renderer facade composing the shared `MapView` (camera & terrain cache),
 * `BattleLayer` (batched sprites, HP overlays, interpolation, viewport culling), `EditorOverlay`
 * (MapMaker gizmos, brush preview, steep-slope and validation annotations) and
 * `InteractionOverlay` (placement ghosts and the selection box), and `AreasLayer` (where squads may
 * be posted between two linked battles).
 *
 * Left-button drags go to the active gesture handlers (Map Maker's editor, or a screen's own
 * through `setGestures`); without them a left press is a click.
 */

import type { CompactSnapshotView } from './compact-snapshot';
import type { DoctrineMarks } from './doctrine-marks';
import { BattleLayer, type LayerVisibility } from './renderer/battle-layer';
import { AreasLayer, type PostingGround } from './renderer/areas-layer';
import { EditorOverlay, type EditorOptions } from './renderer/editor-overlay';
import {
  InteractionOverlay,
  type GunFocus,
  type PlacementGhost,
  type SelectionBox,
} from './renderer/interaction-overlay';
import { MapView, type Camera, type PointerModifiers } from './renderer/map-view';
import type { RouteStop } from './order-plan';
import type { Catalog, Point, Scenario, ScenarioAnalysis } from './types';

export type {
  Camera,
  EditorOptions,
  GunFocus,
  LayerVisibility,
  PlacementGhost,
  PointerModifiers,
  PostingGround,
  SelectionBox,
};

/** Map input a screen listens to. */
export interface BattlefieldInput {
  onClick: (x: number, y: number, modifiers: PointerModifiers) => void;
  onHover: (x: number, y: number) => void;
  /** The pointer's map position (`null` off the map), for placement ghosts. */
  onPointer?: (point: Point | null) => void;
  /** A right click that did not pan the camera (e.g. cancel the armed placement). */
  onSecondaryClick?: (point: Point, modifiers: PointerModifiers) => void;
}

/** Left-button drag handlers a screen installs while it wants gestures instead of clicks. */
export interface GestureHandlers {
  onStart: (point: Point, modifiers: PointerModifiers) => void;
  onMove: (point: Point) => void;
  onEnd: (point: Point, modifiers: PointerModifiers) => void;
  /** The gesture was interrupted: nothing is placed, moved or painted. */
  onCancel: () => void;
}

/** A presentation of scenario and snapshots. Interpolation never changes simulation state. */
export class Battlefield {
  private readonly mapView: MapView;
  private readonly battleLayer: BattleLayer;
  private readonly editorOverlay: EditorOverlay;
  private readonly interaction: InteractionOverlay;
  private readonly areas: AreasLayer;
  private gestures: GestureHandlers | null = null;

  constructor(host: HTMLElement, input: BattlefieldInput) {
    const active = (): GestureHandlers | null => this.editorOverlay.options ?? this.gestures;
    this.mapView = new MapView(host, {
      onClick: input.onClick,
      onHover: input.onHover,
      onPointerWorld: (point) => {
        if (this.editorOverlay.updateBrush(point)) this.mapView.requestRender();
        input.onPointer?.(point);
      },
      onViewportChange: () => {
        this.battleLayer.applyCulling();
        this.interaction.redraw();
        this.areas.redraw();
      },
      onGestureStart: (point, modifiers) => active()?.onStart(point, modifiers),
      onGestureMove: (point) => active()?.onMove(point),
      onGestureEnd: (point, modifiers) => active()?.onEnd(point, modifiers),
      onGestureCancel: () => active()?.onCancel(),
      onSecondaryClick: input.onSecondaryClick,
      onCameraChange: (camera) => this.editorOverlay.options?.onCameraChange?.(camera),
      capturesGestures: () => active() !== null,
    });
    this.battleLayer = new BattleLayer(this.mapView);
    this.editorOverlay = new EditorOverlay(this.mapView);
    this.interaction = new InteractionOverlay(this.mapView);
    this.areas = new AreasLayer(this.mapView);
  }

  async init() {
    await this.mapView.init([
      ...this.editorOverlay.layers,
      ...this.areas.layers,
      ...this.battleLayer.layers,
      this.interaction.layer,
    ]);
    if (this.mapView.ready) {
      this.mapView.app.ticker.add(this.battleLayer.animate);
    }
  }

  update(
    scenario: Scenario,
    snapshot: CompactSnapshotView | null,
    selected: ReadonlySet<number>,
    running: boolean,
    catalog: Catalog,
    layers: LayerVisibility,
    analysis: ScenarioAnalysis | null = null,
  ) {
    this.mapView.syncTerrain(scenario, catalog, layers.terrainOverlay, snapshot?.terrainDelta);
    this.battleLayer.update(scenario, snapshot, selected, layers, running, catalog, analysis);
    this.mapView.setContinuous(running);
    this.mapView.requestRender();
  }

  /** Shows the Officer Mode draft plan's route chains (main queue first, then branches). */
  setPlanPreview(chains: readonly (readonly RouteStop[])[]) {
    this.battleLayer.setPlanPreview(chains);
    this.mapView.requestRender();
  }

  setEditor(options: EditorOptions) {
    this.editorOverlay.setEditor(options, this.mapView.currentScenario);
    this.mapView.requestRender();
  }

  /** Installs (or, with `null`, removes) a screen's own left-drag gesture handlers. */
  setGestures(handlers: GestureHandlers | null) {
    this.gestures = handlers;
  }

  setGhost(ghost: PlacementGhost | null) {
    if (this.interaction.setGhost(ghost)) this.mapView.requestRender();
  }

  /** Draws the selected squad's engagement and charge rings (setup only), or clears them. */
  setDoctrineMarks(marks: DoctrineMarks | null) {
    if (this.interaction.setDoctrine(marks)) this.mapView.requestRender();
  }

  /** Rings the selected gun and shows its crew radius and crew squad (setup only). */
  setGunFocus(focus: GunFocus | null) {
    if (this.interaction.setFocus(focus)) this.mapView.requestRender();
  }

  /** Marks out where squads may be posted, and the rifle pits there, or clears it. */
  setPostingGround(ground: PostingGround | null) {
    if (this.areas.set(ground)) this.mapView.requestRender();
  }

  setSelectionBox(box: SelectionBox | null) {
    if (this.interaction.setBox(box)) this.mapView.requestRender();
  }

  /** The map point under client (viewport) coordinates, e.g. an HTML drop, or `null`. */
  worldAt(clientX: number, clientY: number): Point | null {
    return this.mapView.worldAt(clientX, clientY);
  }

  /** The squad whose plate is drawn at `point` on a zoomed-out map, if any. */
  squadPlateAt(point: Point): number | null {
    return this.battleLayer.squadPlateAt(point);
  }

  /** Map metres a screen pixel covers at the present zoom. */
  metresPerPixel(): number {
    return this.mapView.metresPerPixel();
  }

  fit() {
    this.mapView.fit();
  }

  /** Glides (or, under reduced motion, jumps) to look at `point`, zoomed to `minZoom` or more. */
  centerOn(point: Point, minZoom?: number) {
    this.mapView.centerOn(point, minZoom);
  }

  /**
   * Pans the camera along (`x`, `y`), each -1, 0 or 1 in screen axes, at `speed` times the base
   * rate until called with a zero vector.
   */
  setPan(x: number, y: number, speed: number) {
    this.mapView.motion.setPan(x, y, speed);
  }

  zoomBy(factor: number) {
    this.mapView.zoomBy(factor);
  }

  destroy() {
    this.mapView.destroy(() => {
      this.mapView.app.ticker.remove(this.battleLayer.animate);
      this.battleLayer.destroyTextures();
    });
  }
}
