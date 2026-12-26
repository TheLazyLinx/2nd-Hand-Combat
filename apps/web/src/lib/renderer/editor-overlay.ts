/**
 * MapMaker editor presentation overlay: patrol path, resize preview mask, obstacle/patrol
 * selection outline, objective zones, heavy MG mounts with their traverse arcs, the selected
 * group's standing-plan route, display-binned steep-slope markers, validation issue rings, and
 * brush cursor.
 */

import { Container, Graphics } from 'pixi.js';
import { factionColor } from '../factions';
import type { RouteStop } from '../order-plan';
import type { AnalysisIssue, EmplacedWeaponDefinition, Point, Scenario } from '../types';
import type { Camera, MapView, PointerModifiers } from './map-view';
import { RouteChainPainter } from './route-chains';

export interface EditorOptions {
  onStart: (point: Point, modifiers: PointerModifiers) => void;
  onMove: (point: Point) => void;
  onEnd: (point: Point, modifiers: PointerModifiers) => void;
  onCancel: () => void;
  camera?: Camera;
  onCameraChange?: (camera: Camera) => void;
  issues?: { severity: AnalysisIssue['severity']; position: Point | null }[];
  steepEdges?: Point[];
  brushRadius?: number;
  brushAtVertices?: boolean;
  resizePreview?: { width: number; height: number };
  selection?: {
    kind: 'unit' | 'obstacle' | 'patrol' | 'objective' | 'emplaced';
    index: number;
  } | null;
  /** Catalog heavy MG definitions, for traverse arcs. */
  emplacedDefinitions?: readonly EmplacedWeaponDefinition[];
  /** Selected group's standing plan stops: main queue first, then Plan B/C. */
  planStops?: readonly (readonly RouteStop[])[];
}

const PLAN_COLORS = [0xf6e3ad, 0xe69a4c, 0xd96b3d];
/** Drawn length of a heavy MG's traverse wedge, in metres. */
const ARC_RADIUS = 6;

export class EditorOverlay {
  readonly patrol = new Graphics();
  readonly annotations = new Graphics();
  readonly editorFeedback = new Graphics();
  readonly brush = new Graphics();

  options?: EditorOptions;
  private readonly routes: RouteChainPainter;
  private brushVisible = false;
  private annotationsKey: {
    steepEdges?: Point[];
    issues?: EditorOptions['issues'];
    scale: number;
    sceneX: number;
    sceneY: number;
    width: number;
    height: number;
  } | null = null;

  constructor(private readonly mapView: MapView) {
    this.routes = new RouteChainPainter(mapView);
  }

  get layers(): Container[] {
    return [this.patrol, this.annotations, this.editorFeedback, this.routes.labels, this.brush];
  }

  setEditor(options: EditorOptions, scenario: Scenario | undefined) {
    this.options = options;
    if (options.camera) {
      this.mapView.setCamera(options.camera);
    }
    this.editorFeedback.clear();
    const map = scenario?.map;
    if (map && options.resizePreview) {
      const w = Math.min(map.width, Math.max(0, options.resizePreview.width));
      const h = Math.min(map.height, Math.max(0, options.resizePreview.height));
      if (w < map.width) {
        this.editorFeedback
          .rect(w, 0, map.width - w, map.height)
          .fill({ color: 0x222222, alpha: 0.5 });
      }
      if (h < map.height) {
        this.editorFeedback.rect(0, h, w, map.height - h).fill({ color: 0x222222, alpha: 0.5 });
      }
      this.editorFeedback.rect(0, 0, w, h).stroke({ color: 0xffffff, width: 0.12 });
    }
    const selection = options.selection;
    if (map && selection?.kind === 'obstacle') {
      const o = map.obstacles[selection.index];
      if (o) {
        this.editorFeedback
          .rect(o.x, o.y, o.width, o.height)
          .stroke({ color: 0xffffff, width: 0.12 });
      }
    }
    if (map && selection?.kind === 'patrol') {
      const p = map.patrol[selection.index];
      if (p) this.editorFeedback.circle(p.x, p.y, 0.4).stroke({ color: 0xffffff, width: 0.12 });
    }
    for (const zone of scenario?.objectiveZones ?? []) {
      const color =
        zone.initialOwner !== undefined && scenario
          ? factionColor(scenario.factions, zone.initialOwner)
          : 0xe6c15a;
      const isSelected = selection?.kind === 'objective' && selection.index === zone.id;
      const strokeColor = isSelected ? 0xffffff : color;
      const strokeWidth = isSelected ? 0.18 : 0.11;
      if (zone.shape.kind === 'circle') {
        this.editorFeedback
          .circle(zone.shape.center.x, zone.shape.center.y, zone.shape.radius)
          .fill({ color, alpha: isSelected ? 0.22 : 0.12 })
          .stroke({ color: strokeColor, width: strokeWidth, alpha: 0.9 });
      } else {
        this.editorFeedback
          .rect(zone.shape.x, zone.shape.y, zone.shape.width, zone.shape.height)
          .fill({ color, alpha: isSelected ? 0.22 : 0.12 })
          .stroke({ color: strokeColor, width: strokeWidth, alpha: 0.9 });
      }
    }
    this.drawMounts(scenario, options);
    this.routes.begin();
    (options.planStops ?? []).forEach((stops, i) => {
      this.routes.draw(this.editorFeedback, stops, PLAN_COLORS[Math.min(i, 2)], 0.9);
    });
    this.mapView.host.dataset.editorPlanStops = String(this.routes.labelCount);
    this.patrol.clear();
    const points = scenario?.map.patrol ?? [];
    if (points.length) {
      this.patrol.moveTo(points[0].x, points[0].y);
      for (const point of points.slice(1)) this.patrol.lineTo(point.x, point.y);
      this.patrol.stroke({ color: 0xead58f, width: 0.1 });
      for (const point of points) {
        this.patrol
          .circle(point.x, point.y, 0.2)
          .fill(0xead58f)
          .stroke({ color: 0x30382d, width: 0.06 });
      }
    }
    this.updateAnnotations(options);
  }

  private updateAnnotations(options: EditorOptions) {
    const steepEdges = options.steepEdges?.length ? options.steepEdges : undefined;
    const issues = options.issues?.length ? options.issues : undefined;
    const scaleX = this.mapView.scene.scale.x;
    const sceneX = this.mapView.scene.x;
    const sceneY = this.mapView.scene.y;
    const width = this.mapView.host.clientWidth;
    const height = this.mapView.host.clientHeight;
    const prev = this.annotationsKey;
    if (
      prev &&
      prev.steepEdges === steepEdges &&
      prev.issues === issues &&
      prev.scale === scaleX &&
      prev.sceneX === sceneX &&
      prev.sceneY === sceneY &&
      prev.width === width &&
      prev.height === height
    ) {
      return;
    }
    this.annotationsKey = { steepEdges, issues, scale: scaleX, sceneX, sceneY, width, height };
    this.annotations.clear();
    // Dense cliffs can contain tens of thousands of edges. Aggregate at display resolution
    // using 2-triangle rects so zooming and panning stay responsive on software WebGL.
    let drewSteep = false;
    if (steepEdges) {
      if (steepEdges.length <= 2000) {
        for (const point of steepEdges) {
          if (!this.mapView.isPointNearViewport(point)) continue;
          this.annotations.circle(point.x, point.y, 0.16);
          drewSteep = true;
        }
      } else {
        const bins = new Set<number>();
        const binPixels = 16;
        const half = Math.min(0.16, 4 / scaleX);
        const size = half * 2;
        for (const point of steepEdges) {
          if (!this.mapView.isPointNearViewport(point)) continue;
          const bx = Math.floor((point.x * scaleX + sceneX) / binPixels);
          const by = Math.floor((point.y * scaleX + sceneY) / binPixels);
          const key = ((bx + 1024) << 15) | (by + 1024);
          if (bins.has(key)) continue;
          bins.add(key);
          const x = ((bx + 0.5) * binPixels - sceneX) / scaleX;
          const y = ((by + 0.5) * binPixels - sceneY) / scaleX;
          this.annotations.rect(x - half, y - half, size, size);
        }
        drewSteep = bins.size > 0;
      }
      if (drewSteep) this.annotations.fill({ color: 0xf0aa34, alpha: 0.85 });
    }
    for (const issue of issues ?? []) {
      if (issue.position && this.mapView.isPointNearViewport(issue.position)) {
        this.annotations
          .circle(issue.position.x, issue.position.y, 0.45)
          .stroke({ color: issue.severity === 'error' ? 0xde4039 : 0xf0aa34, width: 0.12 });
      }
    }
  }

  /** Heavy MG mounts: faction-coloured base, facing line and traverse wedge; selected in white. */
  private drawMounts(scenario: Scenario | undefined, options: EditorOptions) {
    const mounts = scenario?.emplacedWeapons ?? [];
    this.mapView.host.dataset.editorMounts = String(mounts.length);
    for (const m of mounts) {
      const color =
        m.initialFaction !== undefined && scenario
          ? factionColor(scenario.factions, m.initialFaction)
          : 0xb9b29a;
      const selected = options.selection?.kind === 'emplaced' && options.selection.index === m.id;
      const def = options.emplacedDefinitions?.find((d) => d.id === m.definitionId);
      const half = ((def?.traverseHalfArcDeg ?? 30) * Math.PI) / 180;
      const { x, y } = m.position;
      this.editorFeedback
        .moveTo(x, y)
        .arc(x, y, ARC_RADIUS, m.facingRad - half, m.facingRad + half)
        .lineTo(x, y)
        .fill({ color, alpha: selected ? 0.2 : 0.1 })
        .stroke({ color: selected ? 0xffffff : color, width: 0.08, alpha: 0.8 });
      this.editorFeedback
        .moveTo(x, y)
        .lineTo(x + Math.cos(m.facingRad) * 1.4, y + Math.sin(m.facingRad) * 1.4)
        .stroke({ color: 0x262b20, width: 0.14 })
        .rect(x - 0.45, y - 0.3, 0.9, 0.6)
        .fill(color)
        .stroke({ color: selected ? 0xffffff : 0x262b20, width: selected ? 0.12 : 0.06 });
    }
  }

  updateBrush(point: Point | null): boolean {
    if (!point || !this.options) {
      if (!this.brushVisible) return false;
      this.brush.clear();
      this.brushVisible = false;
      return true;
    }
    this.brush.clear();
    this.brushVisible = true;
    const radius = Math.max(0, this.options.brushRadius ?? 0);
    const vertex = this.options.brushAtVertices ?? false;
    const x = vertex ? Math.round(point.x) : Math.floor(point.x);
    const y = vertex ? Math.round(point.y) : Math.floor(point.y);
    this.brush
      .rect(
        x - radius - (vertex ? 0.15 : 0),
        y - radius - (vertex ? 0.15 : 0),
        2 * radius + (vertex ? 0.3 : 1),
        2 * radius + (vertex ? 0.3 : 1),
      )
      .stroke({ color: 0xffffff, width: 0.08, alpha: 0.9 });
    return true;
  }
}
