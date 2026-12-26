/**
 * Officer Mode presentation overlay (ADR 0021 Part B):
 * renders the active commander halo, attenuated voice/whistle areas (ovals along his unit), commander move waypoint,
 * active squad maneuver & beaten-zone markers, in-transit voice/whistle/messenger order
 * arrows with delivery progress, and Officer Mode v2 route chains (ADR 0024 §2): the remaining
 * movement steps of each active squad plan plus the draft plan being recorded.
 *
 * Invariant: reads `OfficerSnapshot`, rendered unit positions and the draft-plan preview
 * read-only; never mutates state.
 */

import { Container, Graphics } from 'pixi.js';
import { routeStops, type RouteStop } from '../order-plan';
import type { OfficerSnapshot, OrderPayload, OrderTransport, Point } from '../types';
import type { MapView } from './map-view';
import { RouteChainPainter } from './route-chains';

const TRANSPORT_COLORS: Record<OrderTransport, number> = {
  selfDirect: 0xf6e3ad,
  voice: 0xf2d16b,
  whistle: 0x8cc9e8,
  messenger: 0xe69a4c,
};

function maneuverPoint(payload: OrderPayload | null): { point: Point; color: number } | null {
  if (!payload) return null;
  if (payload.kind === 'moveAdvance') return { point: payload.destination, color: 0x8ec97f };
  if (payload.kind === 'hold' && payload.position) {
    return { point: payload.position, color: 0x8cc9e8 };
  }
  if (payload.kind === 'assaultCharge') return { point: payload.targetPoint, color: 0xe0604c };
  if (payload.kind === 'fallBackRally') return { point: payload.destination, color: 0xe6a656 };
  return null;
}

/** Outline of the ground a call of `range` metres covers from `at`: a circle, or an oval of the
 * same area along the commander's men. */
function commandOval(officer: OfficerSnapshot, at: Point, range: number): Point[] {
  const { commandAxis: axis, commandStretch: stretch } = officer;
  const [long, short] = [range * stretch, range / stretch];
  // Any axis draws a circle.
  const [ux, uy] = stretch > 1 ? [axis.x, axis.y] : [1, 0];
  const corners = 72;
  return Array.from({ length: corners }, (_, i) => {
    const turn = (2 * Math.PI * i) / corners;
    const [along, across] = [long * Math.cos(turn), short * Math.sin(turn)];
    return { x: at.x + along * ux - across * uy, y: at.y + along * uy + across * ux };
  });
}

const ROUTE_CHAIN_COLOR = 0x8ec97f;
const PLAN_PREVIEW_COLORS = [0xf6e3ad, 0xe69a4c, 0xd96b3d];

export class OfficerLayer {
  readonly graphics = new Graphics();

  private lastOfficer: OfficerSnapshot | null = null;
  private lastTick = 0;
  private planPreview: readonly (readonly RouteStop[])[] = [];
  private readonly routes: RouteChainPainter;

  constructor(private readonly mapView: MapView) {
    this.routes = new RouteChainPainter(mapView);
  }

  get layers(): Container[] {
    return [this.graphics, this.routes.labels];
  }

  clear() {
    this.lastOfficer = null;
    this.lastTick = 0;
    this.graphics.clear();
    this.routes.begin();
    delete this.mapView.host.dataset.activeCommanderId;
    this.mapView.host.dataset.inTransitOrders = '0';
    this.mapView.host.dataset.routeChains = '0';
    this.mapView.host.dataset.planPreviewPoints = '0';
    this.mapView.host.dataset.routeStepLabels = '0';
  }

  /** Draft plan route chains (main queue first, then Plan B/C), drawn until replaced. */
  setPlanPreview(chains: readonly (readonly RouteStop[])[]) {
    this.planPreview = chains;
  }

  update(officer: OfficerSnapshot | null | undefined, tick: number, commanderPos: Point | null) {
    this.lastOfficer = officer ?? null;
    this.lastTick = tick;
    this.redraw(commanderPos);
  }

  redraw(commanderPos: Point | null) {
    this.graphics.clear();
    this.routes.begin();
    const officer = this.lastOfficer;
    if (!this.mapView.ready || !officer) {
      delete this.mapView.host.dataset.activeCommanderId;
      this.mapView.host.dataset.inTransitOrders = '0';
      this.mapView.host.dataset.routeChains = '0';
      this.mapView.host.dataset.planPreviewPoints = '0';
      this.mapView.host.dataset.routeStepLabels = '0';
      return;
    }

    const tick = this.lastTick;
    this.mapView.host.dataset.activeCommanderId =
      officer.activeCommanderId === null ? '' : String(officer.activeCommanderId);
    this.mapView.host.dataset.inTransitOrders = String(officer.inTransitOrders.length);

    // Commander voice & whistle attenuation rings and gold double halo.
    if (commanderPos) {
      if (officer.effectiveWhistleRange > officer.effectiveVoiceRange + 0.5) {
        this.graphics
          .poly(commandOval(officer, commanderPos, officer.effectiveWhistleRange))
          .stroke({ color: 0x8cc9e8, width: 0.08, alpha: 0.35 });
      }
      if (officer.effectiveVoiceRange > 0.5) {
        this.graphics
          .poly(commandOval(officer, commanderPos, officer.effectiveVoiceRange))
          .fill({ color: 0xf2d16b, alpha: 0.04 })
          .stroke({ color: 0xf2d16b, width: 0.1, alpha: 0.5 });
      }
      this.graphics
        .circle(commanderPos.x, commanderPos.y, 0.56)
        .stroke({ color: 0xf6e3ad, width: 0.09, alpha: 0.95 })
        .circle(commanderPos.x, commanderPos.y, 0.72)
        .stroke({ color: 0xc56d42, width: 0.06, alpha: 0.85 });
    }

    // Commander self-move destination waypoint.
    if (officer.commanderMove) {
      const m = officer.commanderMove;
      if (commanderPos) {
        this.graphics
          .moveTo(commanderPos.x, commanderPos.y)
          .lineTo(m.x, m.y)
          .stroke({ color: 0xf6e3ad, width: 0.07, alpha: 0.65 });
      }
      this.graphics
        .circle(m.x, m.y, 0.5)
        .stroke({ color: 0xf6e3ad, width: 0.09, alpha: 0.9 })
        .moveTo(m.x - 0.65, m.y)
        .lineTo(m.x + 0.65, m.y)
        .moveTo(m.x, m.y - 0.65)
        .lineTo(m.x, m.y + 0.65)
        .stroke({ color: 0xf6e3ad, width: 0.07, alpha: 0.85 });
    }

    // Active maneuver destinations and beaten-zone circles.
    for (const active of officer.activeGroupOrders) {
      const marker = maneuverPoint(active.maneuver);
      if (marker) {
        const { x, y } = marker.point;
        this.graphics
          .circle(x, y, 0.45)
          .stroke({ color: marker.color, width: 0.09, alpha: 0.8 })
          .moveTo(x - 0.55, y - 0.55)
          .lineTo(x + 0.55, y + 0.55)
          .moveTo(x + 0.55, y - 0.55)
          .lineTo(x - 0.55, y + 0.55)
          .stroke({ color: marker.color, width: 0.07, alpha: 0.7 });
      }
      if (active.beatenZone && active.beatenZoneRadius) {
        const bz = active.beatenZone;
        const r = active.beatenZoneRadius;
        const cross = Math.min(1.4, r * 0.4);
        this.graphics
          .circle(bz.x, bz.y, r)
          .fill({ color: 0xd96b3d, alpha: 0.11 })
          .stroke({ color: 0xd96b3d, width: 0.11, alpha: 0.78 })
          .moveTo(bz.x - cross, bz.y)
          .lineTo(bz.x + cross, bz.y)
          .moveTo(bz.x, bz.y - cross)
          .lineTo(bz.x, bz.y + cross)
          .stroke({ color: 0xd96b3d, width: 0.08, alpha: 0.75 });
      }
    }

    // Route chains: remaining movement steps of each squad's stacked plan.
    let routeChains = 0;
    for (const active of officer.activeGroupOrders) {
      const stops = routeStops(active.remainingSteps, '', active.activeStepIndex + 1);
      if (stops.length < 2) continue;
      routeChains++;
      this.routes.draw(this.graphics, stops, ROUTE_CHAIN_COLOR, 0.7);
    }
    this.mapView.host.dataset.routeChains = String(routeChains);

    // Draft plan being recorded in the command panel.
    let previewPoints = 0;
    this.planPreview.forEach((stops, i) => {
      previewPoints += stops.length;
      const color = PLAN_PREVIEW_COLORS[Math.min(i, PLAN_PREVIEW_COLORS.length - 1)];
      this.routes.draw(this.graphics, stops, color, 0.85);
    });
    this.mapView.host.dataset.planPreviewPoints = String(previewPoints);
    this.mapView.host.dataset.routeStepLabels = String(this.routes.labelCount);

    // In-transit voice/whistle/messenger order arrows and moving courier markers.
    for (const item of officer.inTransitOrders) {
      const color = TRANSPORT_COLORS[item.transport];
      const dx = item.destination.x - item.origin.x;
      const dy = item.destination.y - item.origin.y;
      const dist = Math.hypot(dx, dy);
      const span = Math.max(1, item.deliverTick - item.issuedTick);
      const frac = Math.max(0, Math.min(1, (tick - item.issuedTick) / span));
      const px = item.origin.x + dx * frac;
      const py = item.origin.y + dy * frac;

      this.graphics
        .moveTo(item.origin.x, item.origin.y)
        .lineTo(item.destination.x, item.destination.y)
        .stroke({ color, width: 0.09, alpha: 0.6 });

      if (dist > 0.6) {
        const ux = dx / dist;
        const uy = dy / dist;
        const ax = item.destination.x - ux * 0.85;
        const ay = item.destination.y - uy * 0.85;
        const lx = -uy * 0.45;
        const ly = ux * 0.45;
        this.graphics
          .moveTo(ax + lx, ay + ly)
          .lineTo(item.destination.x, item.destination.y)
          .lineTo(ax - lx, ay - ly)
          .stroke({ color, width: 0.1, alpha: 0.85 });
      }

      this.graphics
        .circle(item.destination.x, item.destination.y, 0.45)
        .stroke({ color, width: 0.07, alpha: 0.65 })
        .circle(px, py, 0.38)
        .fill({ color, alpha: 0.95 })
        .stroke({ color: 0x262b20, width: 0.06, alpha: 0.9 });
    }
  }
}
