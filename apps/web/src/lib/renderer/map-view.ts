/**
 * Shared PixiJS map canvas: owns the WebGL Application, camera pan/zoom, the cached static
 * terrain (painted by `terrain-painter.ts`), and world/screen mapping.
 *
 * Invariant: presentation only — never modifies simulation state or imports Worker/UI modules.
 */

import { Application, Container, Graphics } from 'pixi.js';
import type { Catalog, Point, Scenario } from '../types';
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
  /** A right click that did not pan the camera. */
  onSecondaryClick?: (point: Point) => void;
  onCameraChange?: (camera: Camera) => void;
  /** Left-button drags go to the gesture callbacks instead of becoming clicks. */
  capturesGestures?: () => boolean;
}

/** Pointer travel (CSS px) under which a right-button press counts as a click, not a pan. */
const SECONDARY_CLICK_SLOP_PX = 4;

const modifiersOf = (event: MouseEvent): PointerModifiers => ({
  additive: event.shiftKey || event.ctrlKey || event.metaKey,
});

export class MapView {
  readonly app = new Application();
  readonly scene = new Container();
  readonly terrain = new Graphics();

  camera: Camera = { x: 0, y: 0, zoom: 1 };
  viewBounds: ViewBounds = { minX: -Infinity, maxX: Infinity, minY: -Infinity, maxY: Infinity };
  destroyed = false;

  private observer?: ResizeObserver;
  private scenario?: Scenario;
  private mapRef?: Scenario['map'];
  private overlayRef?: boolean;
  private maxTextureSize = 4096;
  private terrainResolution = 0;
  private pointer: number | null = null;
  private panning = false;
  private suppressClick = false;
  private lastPointer = { x: 0, y: 0 };
  private pressedAt = { x: 0, y: 0 };
  private continuous = false;
  private renderFrame: number | null = null;

  constructor(
    readonly host: HTMLElement,
    private readonly callbacks: PointerCallbacks,
  ) {}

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
    this.scene.addChild(this.terrain, ...layers);
    this.app.stage.addChild(this.scene);
    this.app.canvas.addEventListener('click', this.click);
    this.app.canvas.addEventListener('pointermove', this.hover);
    this.app.canvas.addEventListener('pointerdown', this.pointerDown);
    this.app.canvas.addEventListener('pointerup', this.pointerUp);
    this.app.canvas.addEventListener('pointercancel', this.pointerUp);
    this.app.canvas.addEventListener('wheel', this.wheel, { passive: false });
    this.app.canvas.addEventListener('contextmenu', this.contextMenu);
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

  syncTerrain(scenario: Scenario, catalog: Catalog, overlay: boolean) {
    this.scenario = scenario;
    if (!this.ready) return;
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
    this.camera = { x: this.scenario.map.width / 2, y: this.scenario.map.height / 2, zoom: 1 };
    this.resize();
    this.callbacks.onCameraChange?.({ ...this.camera });
  }

  /**
   * Moves the camera to look at `point` (map metres). It zooms in to at least 2× first, because
   * at 1× the whole map is in view and the edges clamp the camera to the map's centre.
   */
  centerOn(point: Point) {
    if (!this.scenario) return;
    this.camera = { x: point.x, y: point.y, zoom: Math.max(2, this.camera.zoom) };
    this.resize();
    this.callbacks.onCameraChange?.({ ...this.camera });
  }

  zoomBy(factor: number) {
    this.zoomAt(factor, this.host.clientWidth / 2, this.host.clientHeight / 2);
  }

  inView(x: number, y: number): boolean {
    const b = this.viewBounds;
    return x >= b.minX && x <= b.maxX && y >= b.minY && y <= b.maxY;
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

  private zoomAt(factor: number, x: number, y: number) {
    if (!this.scenario) return;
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
    return this.coordinates({ clientX, clientY });
  }

  private coordinates(event: Pick<MouseEvent, 'clientX' | 'clientY'>, clamp = false): Point | null {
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

  private click = (event: MouseEvent) => {
    if (this.suppressClick) {
      this.suppressClick = false;
      return;
    }
    if (this.callbacks.capturesGestures?.() || event.button !== 0) return;
    const point = this.coordinates(event);
    if (point) this.callbacks.onClick(point.x, point.y, modifiersOf(event));
  };

  private hover = (event: PointerEvent) => {
    if (this.pointer === event.pointerId) {
      if (this.panning) {
        this.camera.x -= (event.clientX - this.lastPointer.x) / this.scene.scale.x;
        this.camera.y -= (event.clientY - this.lastPointer.y) / this.scene.scale.y;
        this.resize();
        this.callbacks.onCameraChange?.({ ...this.camera });
      } else {
        const point = this.coordinates(event, true);
        if (point) this.callbacks.onGestureMove?.(point);
      }
      this.lastPointer = { x: event.clientX, y: event.clientY };
    }
    const point = this.coordinates(event);
    this.callbacks.onPointerWorld?.(point);
    if (point) this.callbacks.onHover(Math.floor(point.x), Math.floor(point.y));
  };

  private pointerDown = (event: PointerEvent) => {
    const point = this.coordinates(event);
    if (!point) return;
    this.panning = event.button === 1 || event.button === 2;
    if (!this.panning && (!this.callbacks.capturesGestures?.() || event.button !== 0)) return;
    event.preventDefault();
    this.pointer = event.pointerId;
    this.lastPointer = { x: event.clientX, y: event.clientY };
    this.pressedAt = { x: event.clientX, y: event.clientY };
    this.app.canvas.setPointerCapture(event.pointerId);
    if (!this.panning) this.callbacks.onGestureStart?.(point, modifiersOf(event));
  };

  private pointerUp = (event: PointerEvent) => {
    if (this.pointer !== event.pointerId) return;
    const point = this.coordinates(event, true);
    if (!this.panning && point) this.callbacks.onGestureEnd?.(point, modifiersOf(event));
    const travel = Math.hypot(event.clientX - this.pressedAt.x, event.clientY - this.pressedAt.y);
    if (this.panning && event.button === 2 && travel < SECONDARY_CLICK_SLOP_PX) {
      const at = this.coordinates(event);
      if (at) this.callbacks.onSecondaryClick?.(at);
    }
    if (this.panning) {
      this.suppressClick = true;
      setTimeout(() => {
        this.suppressClick = false;
      }, 0);
    }
    this.pointer = null;
    this.panning = false;
  };

  private wheel = (event: WheelEvent) => {
    event.preventDefault();
    const rect = this.app.canvas.getBoundingClientRect();
    this.zoomAt(
      event.deltaY < 0 ? 1.2 : 1 / 1.2,
      event.clientX - rect.left,
      event.clientY - rect.top,
    );
  };

  private contextMenu = (event: MouseEvent) => event.preventDefault();

  private contextRestored = () => this.requestRender();

  destroy(onBeforeAppDestroy?: () => void) {
    this.destroyed = true;
    if (this.renderFrame !== null) {
      cancelAnimationFrame(this.renderFrame);
      this.renderFrame = null;
    }
    this.observer?.disconnect();
    if (this.app.renderer) {
      onBeforeAppDestroy?.();
      this.app.canvas.removeEventListener('click', this.click);
      this.app.canvas.removeEventListener('pointermove', this.hover);
      this.app.canvas.removeEventListener('pointerdown', this.pointerDown);
      this.app.canvas.removeEventListener('pointerup', this.pointerUp);
      this.app.canvas.removeEventListener('pointercancel', this.pointerUp);
      this.app.canvas.removeEventListener('wheel', this.wheel);
      this.app.canvas.removeEventListener('contextmenu', this.contextMenu);
      this.app.canvas.removeEventListener('webglcontextrestored', this.contextRestored);
      this.app.destroy(true, { children: true });
    }
  }
}
