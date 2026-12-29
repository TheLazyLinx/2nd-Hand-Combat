/**
 * Pointer input on the map canvas (split from `map-view.ts`): left clicks, hover, left-button
 * gestures for screens that capture them, right- or middle-drag panning (a short right press is
 * a secondary click instead) and wheel zoom. A press the browser cancels (a touch it takes over)
 * is not a release: it ends a pan and cancels a gesture. Presentation only: it moves the camera
 * and reports map points to `PointerCallbacks`.
 */
import type { MapView, PointerCallbacks, PointerModifiers } from './map-view';

/** Pointer travel (CSS px) under which a right-button press counts as a click, not a pan. */
const SECONDARY_CLICK_SLOP_PX = 4;

const modifiersOf = (event: MouseEvent): PointerModifiers => ({
  additive: event.shiftKey || event.ctrlKey || event.metaKey,
});

export class MapPointer {
  private pointer: number | null = null;
  private panning = false;
  private suppressClick = false;
  private lastPointer = { x: 0, y: 0 };
  private travelPx = 0;
  private pressedAt = { x: 0, y: 0 };

  constructor(
    private readonly view: MapView,
    private readonly callbacks: PointerCallbacks,
  ) {}

  attach(canvas: HTMLCanvasElement) {
    canvas.addEventListener('click', this.click);
    canvas.addEventListener('pointermove', this.hover);
    canvas.addEventListener('pointerdown', this.pointerDown);
    canvas.addEventListener('pointerup', this.pointerUp);
    canvas.addEventListener('pointercancel', this.pointerCancel);
    canvas.addEventListener('wheel', this.wheel, { passive: false });
    canvas.addEventListener('contextmenu', this.contextMenu);
  }

  detach(canvas: HTMLCanvasElement) {
    canvas.removeEventListener('click', this.click);
    canvas.removeEventListener('pointermove', this.hover);
    canvas.removeEventListener('pointerdown', this.pointerDown);
    canvas.removeEventListener('pointerup', this.pointerUp);
    canvas.removeEventListener('pointercancel', this.pointerCancel);
    canvas.removeEventListener('wheel', this.wheel);
    canvas.removeEventListener('contextmenu', this.contextMenu);
  }

  private click = (event: MouseEvent) => {
    if (this.suppressClick) {
      this.suppressClick = false;
      return;
    }
    if (this.callbacks.capturesGestures?.() || event.button !== 0) return;
    const point = this.view.pointAt(event);
    if (point) this.callbacks.onClick(point.x, point.y, modifiersOf(event));
  };

  private trackTravel(event: PointerEvent) {
    const distance = Math.hypot(event.clientX - this.pressedAt.x, event.clientY - this.pressedAt.y);
    this.travelPx = Math.max(this.travelPx, distance);
  }

  private hover = (event: PointerEvent) => {
    if (this.pointer === event.pointerId) {
      this.trackTravel(event);
      if (this.panning) {
        const { camera, scene } = this.view;
        this.view.moveCamera({
          x: camera.x - (event.clientX - this.lastPointer.x) / scene.scale.x,
          y: camera.y - (event.clientY - this.lastPointer.y) / scene.scale.y,
          zoom: camera.zoom,
        });
      } else {
        const point = this.view.pointAt(event, true);
        if (point) this.callbacks.onGestureMove?.(point);
      }
      this.lastPointer = { x: event.clientX, y: event.clientY };
    }
    const point = this.view.pointAt(event);
    this.callbacks.onPointerWorld?.(point);
    if (point) this.callbacks.onHover(Math.floor(point.x), Math.floor(point.y));
  };

  private pointerDown = (event: PointerEvent) => {
    const point = this.view.pointAt(event);
    if (!point) return;
    this.panning = event.button === 1 || event.button === 2;
    if (this.panning) this.view.motion.cancelGlide();
    if (!this.panning && (!this.callbacks.capturesGestures?.() || event.button !== 0)) return;
    event.preventDefault();
    this.pointer = event.pointerId;
    this.lastPointer = { x: event.clientX, y: event.clientY };
    this.travelPx = 0;
    this.pressedAt = { x: event.clientX, y: event.clientY };
    this.view.app.canvas.setPointerCapture(event.pointerId);
    if (!this.panning) this.callbacks.onGestureStart?.(point, modifiersOf(event));
  };

  private pointerUp = (event: PointerEvent) => {
    if (this.pointer !== event.pointerId) return;
    const point = this.view.pointAt(event, true);
    this.trackTravel(event);
    if (!this.panning && point)
      this.callbacks.onGestureEnd?.(point, { ...modifiersOf(event), travelPx: this.travelPx });
    if (this.panning && event.button === 2 && this.travelPx < SECONDARY_CLICK_SLOP_PX) {
      const at = this.view.pointAt(event);
      if (at) this.callbacks.onSecondaryClick?.(at, modifiersOf(event));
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

  private pointerCancel = (event: PointerEvent) => {
    if (this.pointer !== event.pointerId) return;
    if (!this.panning) this.callbacks.onGestureCancel?.();
    this.pointer = null;
    this.panning = false;
  };

  private wheel = (event: WheelEvent) => {
    event.preventDefault();
    const rect = this.view.app.canvas.getBoundingClientRect();
    this.view.zoomAt(
      event.deltaY < 0 ? 1.2 : 1 / 1.2,
      event.clientX - rect.left,
      event.clientY - rect.top,
    );
  };

  private contextMenu = (event: MouseEvent) => event.preventDefault();
}
