/**
 * Shared PixiJS map canvas: owns the WebGL Application, camera pan/zoom (keyboard panning and
 * glides in `camera-motion.ts`), the cached static terrain (painted by `terrain-painter.ts`), and
 * world/screen mapping. The host's `data-camera` reads `x,y,zoom` for tests.
 *
 * Invariant: presentation only — never modifies simulation state or imports Worker/UI modules.
 */

import { Application, Container, Graphics } from 'pixi.js';
import type { Catalog, Point, Scenario } from '../types';
import { CameraMotion, type CameraHost } from './camera-motion';
import { MapPointer } from './map-pointer';
import { paintChanges } from './battlefield-changes';
import { paintTerrain } from './terrain-painter';

export interface Camera {
  x: number;
  y: number;
  zoom: number;
}

export interface ViewBounds {
  minX: number;
  maxX: number;
  minY: number;
  maxY: number;
}

/** Modifier keys held during a map click or gesture: Shift, Ctrl or Cmd add to a selection. */
export interface PointerModifiers {
  /** Furthest distance from pointer-down, in CSS pixels. */
  travelPx?: number;
  additive: boolean;
}

export interface PointerCallbacks {
  onClick: (x: number, y: number, modifiers: PointerModifiers) => void;
  onHover: (cellX: number, cellY: number) => void;
  onPointerWorld?: (point: Point | null) => void;
  onViewportChange?: () => void;
  onGestureStart?: (point: Point, modifiers: PointerModifiers) => void;
  onGestureMove?: (point: Point) => void;
  onGestureEnd?: (point: Point, modifiers: PointerModifiers) => void;
  /** The browser took the pointer away mid-gesture; nothing was released on the map. */
  onGestureCancel?: () => void;
  /** A right click that did not pan the camera. */
  onSecondaryClick?: (point: Point, modifiers: PointerModifiers) => void;
  onCameraChange?: (camera: Camera) => void;
  /** Left-button drags go to the gesture callbacks instead of becoming clicks. */
  capturesGestures?: () => boolean;
}

export class MapView implements CameraHost {
  readonly app = new Application();
  readonly scene = new Container();
  readonly terrain = new Graphics();
  private changes = new Graphics();
  private revision = -1;

  camera: Camera = { x: 0, y: 0, zoom: 1 };
  readonly motion = new CameraMotion(this);
  private readonly input: MapPointer;
  viewBounds: ViewBounds = { minX: -Infinity, maxX: Infinity, minY: -Infinity, maxY: Infinity };
  destroyed = false;

  private observer?: ResizeObserver;
  private scenario?: Scenario;
  private mapRef?: Scenario['map'];
  private overlayRef?: boolean;
  private maxTextureSize = 4096;
  private terrainResolution = 0;
  private continuous = false;
  private renderFrame: number | null = null;

  constructor(
    readonly host: HTMLElement,
    private readonly callbacks: PointerCallbacks,
  ) {
    this.input = new MapPointer(this, callbacks);
  }

  async init(layers: Container[]) {
    await this.app.init({
      preference: 'webgl',
      background: '#a49b77',
      antialias: true,
      autoStart: false,
      resolution: Math.min(window.devicePixelRatio || 1, 2),
      autoDensity: true,
    });
    if (this.destroyed) {
      this.app.destroy(true);
      return;
    }
    const gl = (this.app.renderer as unknown as { gl?: WebGLRenderingContext }).gl;
    if (gl) this.maxTextureSize = Math.min(4096, gl.getParameter(gl.MAX_TEXTURE_SIZE));
    this.host.appendChild(this.app.canvas);
    this.app.canvas.setAttribute('aria-label', 'Battlefield map');
    this.scene.addChild(this.terrain, this.changes, ...layers);
    this.app.stage.addChild(this.scene);
    this.input.attach(this.app.canvas);
    this.app.canvas.addEventListener('webglcontextrestored', this.contextRestored);
    this.observer = new ResizeObserver(() => this.resize());
    this.observer.observe(this.host);
    this.resize();
    if (this.continuous) this.app.start();
    else this.requestRender();
  }

  /** Runs the PixiJS ticker continuously during live battles; renders on demand while idle. */
  setContinuous(enabled: boolean) {
    if (enabled === this.continuous) return;
    this.continuous = enabled;
    if (!this.ready) return;
    if (enabled) {
      if (this.renderFrame !== null) {
        cancelAnimationFrame(this.renderFrame);
        this.renderFrame = null;
      }
      this.app.start();
    } else {
      this.app.stop();
      this.requestRender();
    }
  }

  /** Schedules a single coalesced render frame while the continuous ticker is stopped. */
  requestRender() {
    if (!this.ready || this.continuous || this.renderFrame !== null) return;
    this.renderFrame = requestAnimationFrame(() => {
      this.renderFrame = null;
      if (this.ready && !this.continuous) this.app.render();
    });
  }

  get ready(): boolean {
    return !!this.app.renderer && !this.destroyed;
  }

  get currentScenario(): Scenario | undefined {
    return this.scenario;
  }

  syncTerrain(
    scenario: Scenario,
    catalog: Catalog,
    overlay: boolean,
    delta?: import('../types').TerrainDelta,
  ) {
    this.scenario = scenario;
    if (!this.ready) return;
    if (scenario.map !== this.mapRef || this.revision !== (delta?.revision ?? 0)) {
      this.revision = delta?.revision ?? 0;
      paintChanges(this.changes, scenario.map, delta);
    }
    if (scenario.map !== this.mapRef || overlay !== this.overlayRef) {
      const dimensionsChanged =
        !this.mapRef ||
        this.mapRef.width !== scenario.map.width ||
        this.mapRef.height !== scenario.map.height;
      this.mapRef = scenario.map;
      this.overlayRef = overlay;
      if (dimensionsChanged) {
        this.camera = { x: scenario.map.width / 2, y: scenario.map.height / 2, zoom: 1 };
      }
      paintTerrain(this.terrain, scenario, catalog, overlay);
      this.resize();
    }
  }

  setCamera(camera: Camera) {
    if (
      camera.x === this.camera.x &&
      camera.y === this.camera.y &&
      camera.zoom === this.camera.zoom
    ) {
      return;
    }
    this.camera = { ...camera };
    this.resize();
  }

  fit() {
    if (!this.scenario) return;
    this.motion.stop();
    this.camera = { x: this.scenario.map.width / 2, y: this.scenario.map.height / 2, zoom: 1 };
    this.resize();
    this.callbacks.onCameraChange?.({ ...this.camera });
  }

  /**
   * Glides the camera to look at `point` (map metres), or jumps there under reduced motion. It
   * zooms in to at least `minZoom` (2× by default), because at 1× the whole map is in view and
   * the edges clamp the camera to the map's centre.
   */
  centerOn(point: Point, minZoom = 2) {
    if (!this.scenario) return;
    this.motion.glideTo(point, minZoom);
  }

  moveCamera(camera: Camera) {
    if (!this.scenario) return;
    this.camera = { ...camera };
    this.resize();
    this.callbacks.onCameraChange?.({ ...this.camera });
  }

  metresPerPixel(): number {
    return 1 / this.scene.scale.x;
  }

  zoomBy(factor: number) {
    this.zoomAt(factor, this.host.clientWidth / 2, this.host.clientHeight / 2);
  }

  inView(x: number, y: number, margin = 0): boolean {
    const b = this.viewBounds;
    return (
      x >= b.minX - margin && x <= b.maxX + margin && y >= b.minY - margin && y <= b.maxY + margin
    );
  }

  isPointNearViewport(point: Point): boolean {
    const x = point.x * this.scene.scale.x + this.scene.x;
    const y = point.y * this.scene.scale.y + this.scene.y;
    return (
      x >= -20 && y >= -20 && x <= this.host.clientWidth + 20 && y <= this.host.clientHeight + 20
    );
  }

  resize() {
    if (this.destroyed || !this.app.renderer || !this.scenario) return;
    const width = Math.max(1, this.host.clientWidth);
    const height = Math.max(1, this.host.clientHeight);
    this.app.renderer.resize(width, height);
    const scale =
      Math.min(width / this.scenario.map.width, height / this.scenario.map.height) *
      this.camera.zoom;
    const halfX = width / (2 * scale);
    const halfY = height / (2 * scale);
    this.camera.x =
      halfX >= this.scenario.map.width / 2
        ? this.scenario.map.width / 2
        : Math.max(halfX, Math.min(this.scenario.map.width - halfX, this.camera.x));
    this.camera.y =
      halfY >= this.scenario.map.height / 2
        ? this.scenario.map.height / 2
        : Math.max(halfY, Math.min(this.scenario.map.height - halfY, this.camera.y));
    this.scene.position.set(width / 2 - this.camera.x * scale, height / 2 - this.camera.y * scale);
    this.scene.scale.set(scale);
    this.host.dataset.camera = [this.camera.x, this.camera.y, this.camera.zoom]
      .map((v) => v.toFixed(2))
      .join(',');
    const pad = 1.5;
    this.viewBounds = {
      minX: -this.scene.x / scale - pad,
      maxX: (width - this.scene.x) / scale + pad,
      minY: -this.scene.y / scale - pad,
      maxY: (height - this.scene.y) / scale + pad,
    };
    this.callbacks.onViewportChange?.();
    // The map is static between edits; cache it at the current display resolution.
    const resolution = Math.max(
      0.25,
      Math.min(
        Math.ceil(scale * this.app.renderer.resolution),
        this.maxTextureSize / Math.max(this.scenario.map.width, this.scenario.map.height),
      ),
    );
    if (resolution !== this.terrainResolution) {
      this.terrainResolution = resolution;
      this.terrain.cacheAsTexture({ resolution, antialias: true });
    }
    this.requestRender();
  }

  /** Zooms by `factor` about canvas point (`x`, `y`), keeping the map point there in place. */
  zoomAt(factor: number, x: number, y: number) {
    if (!this.scenario) return;
    this.motion.cancelGlide();
    const old = this.scene.scale.x;
    const worldX = (x - this.scene.x) / old;
    const worldY = (y - this.scene.y) / old;
    this.camera.zoom = Math.max(1, Math.min(16, this.camera.zoom * factor));
    const scale =
      Math.min(
        this.host.clientWidth / this.scenario.map.width,
        this.host.clientHeight / this.scenario.map.height,
      ) * this.camera.zoom;
    this.camera.x = worldX - (x - this.host.clientWidth / 2) / scale;
    this.camera.y = worldY - (y - this.host.clientHeight / 2) / scale;
    this.resize();
    this.callbacks.onCameraChange?.({ ...this.camera });
  }

  /** The map point under client (viewport) coordinates, or `null` off the map. */
  worldAt(clientX: number, clientY: number): Point | null {
    if (!this.ready) return null;
    return this.pointAt({ clientX, clientY });
  }

  /** The map point under a pointer event, or `null` off the map (`clamp` keeps it on the map). */
  pointAt(event: Pick<MouseEvent, 'clientX' | 'clientY'>, clamp = false): Point | null {
    if (!this.scenario) return null;
    const rect = this.app.canvas.getBoundingClientRect();
    let x = (event.clientX - rect.left - this.scene.x) / this.scene.scale.x;
    let y = (event.clientY - rect.top - this.scene.y) / this.scene.scale.y;
    if (clamp) {
      x = Math.max(0, Math.min(this.scenario.map.width - 0.001, x));
      y = Math.max(0, Math.min(this.scenario.map.height - 0.001, y));
    }
    return x >= 0 && y >= 0 && x < this.scenario.map.width && y < this.scenario.map.height
      ? { x, y }
      : null;
  }

  private contextRestored = () => this.requestRender();

  destroy(onBeforeAppDestroy?: () => void) {
    this.destroyed = true;
    this.motion.stop();
    if (this.renderFrame !== null) {
      cancelAnimationFrame(this.renderFrame);
      this.renderFrame = null;
    }
    this.observer?.disconnect();
    if (this.app.renderer) {
      onBeforeAppDestroy?.();
      this.input.detach(this.app.canvas);
      this.app.canvas.removeEventListener('webglcontextrestored', this.contextRestored);
      this.app.destroy(true, { children: true });
    }
  }
}
