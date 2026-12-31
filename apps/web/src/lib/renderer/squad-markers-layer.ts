/**
 * Squad markers for a zoomed-out map (#140): while soldiers are only a few pixels wide, each squad
 * the viewer knows of carries a plate of fixed screen size with its side's colour, its strength and
 * how it is holding up (`squadStatus`): the men still able to fight, so a squad that broke reads
 * 0/3 with its broken mark. Each soldier outside any squad is a dot. Zoomed in, the
 * soldiers speak for themselves and nothing is drawn. Exposes `data-squad-markers` for tests.
 *
 * Invariant: presentation only, from the soldiers in the viewer's own frame. Where fog of war
 * withholds an enemy's supply, his squad shows the men in sight, never how many it has in all.
 */

import { Container, Graphics, Text } from 'pixi.js';
import type { CompactSnapshotView } from '../compact-snapshot';
import { factionColor } from '../factions';
import { canFight, squadStatus, type SquadTone } from '../squad-status';
import type { Point, Scenario } from '../types';
import type { MapView } from './map-view';
import type { RenderedUnitPos } from './tactical-layer';

/** Screen pixels per metre below which soldiers are too small to read. */
export const MARKER_MAX_SCALE = 5;
const PLATE_HEIGHT = 16;
const BAND_WIDTH = 6;
const FONT_SIZE = 11;
const DOT_RADIUS = 3;
const PLATE_COLOR = 0xf4efdf;
const INK = 0x262b20;
/** A plate known only from reports is drawn fainter, as its soldiers are. */
const REPORTED_ALPHA = 0.6;

/** Border colours follow the soldiers' status rings (`unit-view.ts`). */
const TONES: Record<SquadTone, { color: number; mark: string }> = {
  steady: { color: 0x4b5340, mark: '' },
  wary: { color: 0xa9a04e, mark: ' ·' },
  shaken: { color: 0xd9a74a, mark: ' ~' },
  pinned: { color: 0xe08b36, mark: ' ▾' },
  broken: { color: 0xd94b3d, mark: ' !' },
  out: { color: 0x777368, mark: ' ×' },
  // Every enemy squad under fog of war: a paler border, without a mark to crowd the map.
  untold: { color: 0x9a9c8c, mark: '' },
  unknown: { color: 0x4b5340, mark: '' },
};

export interface SquadMarker {
  groupId: number;
  faction: number;
  /** The soldiers whose middle the plate marks. */
  at: readonly number[];
  tone: SquadTone;
  text: string;
  reported: boolean;
}

/** What the viewer's frame (`null` before the battle) says of squad `members`; `null`: nothing. */
export function squadMarker(
  group: { id: number; faction: number },
  members: readonly number[],
  snapshot: CompactSnapshotView | null,
): SquadMarker | null {
  if (members.length === 0) return null;
  const marker = { groupId: group.id, faction: group.faction, at: members };
  if (!snapshot) {
    return { ...marker, tone: 'steady', text: String(members.length), reported: false };
  }
  const seen = members.filter((id) => snapshot.has(id));
  const status = squadStatus(snapshot, seen);
  if (status.tone === 'unknown') return null;
  const standing = seen.filter((id) => snapshot.isFit(id));
  const fit = standing.filter((id) => canFight(snapshot.unitSummary(id)));
  const ownSide = seen.length === members.length && !seen.some((id) => snapshot.isWithheld(id));
  // Enemy dead alone do not say whether the squad is finished; enemy routers do show him.
  if (standing.length === 0 && !ownSide) return null;
  return {
    ...marker,
    // Over the men who hold, else those still on the field, else where the squad fell.
    at: fit.length > 0 ? fit : standing.length > 0 ? standing : seen,
    tone: status.tone,
    text: `${ownSide ? `${fit.length}/${members.length}` : fit.length}${TONES[status.tone].mark}`,
    reported: status.reportAge !== null,
  };
}

interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** `box` moved down, in screen pixels, until it is clear of every box in `placed`. */
export function clearOf(box: Box, placed: readonly Box[]): Box {
  let y = box.y;
  for (const other of [...placed].sort((a, b) => a.y - b.y)) {
    const apart = box.x >= other.x + other.width || other.x >= box.x + box.width;
    if (!apart && y < other.y + other.height && other.y < y + box.height) {
      y = other.y + other.height + 1;
    }
  }
  return { ...box, y };
}

export class SquadMarkersLayer {
  readonly graphics = new Graphics();
  readonly labels = new Container();
  /** Draws the markers (the Layers popover's squad cues). */
  shown = true;

  private labelPool: Text[] = [];
  private scenario: Scenario | null = null;
  private markers: SquadMarker[] = [];
  private loose: { id: number; faction: number }[] = [];
  private selected: ReadonlySet<number> = new Set();
  /** Where each plate was last drawn, in map metres. */
  private plates: { groupId: number; box: Box }[] = [];
  private members = new Map<number, number[]>();

  constructor(
    private readonly mapView: MapView,
    private readonly lookup: (id: number) => RenderedUnitPos | undefined,
  ) {}

  get layers(): Container[] {
    return [this.graphics, this.labels];
  }

  update(scenario: Scenario, snapshot: CompactSnapshotView | null, selected: ReadonlySet<number>) {
    if (this.scenario !== scenario) {
      this.scenario = scenario;
      this.members = new Map(scenario.groups.map((g) => [g.id, []]));
      for (const u of scenario.units) {
        if (u.group !== undefined) this.members.get(u.group)?.push(u.id);
      }
    }
    this.selected = selected;
    this.markers = scenario.groups.flatMap(
      (g) => squadMarker(g, this.members.get(g.id) ?? [], snapshot) ?? [],
    );
    this.loose = scenario.units.filter(
      (u) => u.group === undefined && (!snapshot || (snapshot.has(u.id) && snapshot.isFit(u.id))),
    );
    this.redraw();
  }

  /** The squad whose plate covers `point`; the one drawn last lies on top. */
  plateAt(point: Point): number | null {
    const under = this.plates.filter(
      ({ box }) =>
        point.x >= box.x &&
        point.x <= box.x + box.width &&
        point.y >= box.y &&
        point.y <= box.y + box.height,
    );
    return under.at(-1)?.groupId ?? null;
  }

  redraw() {
    this.graphics.clear();
    this.plates = [];
    for (const label of this.labelPool) label.visible = false;
    const scale = this.mapView.scene.scale.x;
    const drawn: string[] = [];
    if (this.shown && this.mapView.ready && this.scenario && scale < MARKER_MAX_SCALE) {
      for (const { id, faction } of this.loose) this.drawDot(id, faction, 1 / scale);
      const placed: Box[] = [];
      for (const marker of this.markers) {
        if (this.drawPlate(marker, 1 / scale, placed, drawn.length)) {
          drawn.push(`${marker.groupId}=${marker.text}`);
        }
      }
    }
    const summary = drawn.join(';');
    if (this.mapView.host.dataset.squadMarkers !== summary) {
      this.mapView.host.dataset.squadMarkers = summary;
    }
  }

  private color(faction: number): number {
    return factionColor(this.scenario?.factions ?? [], faction);
  }

  /** `px` is one screen pixel in metres. */
  private drawDot(id: number, faction: number, px: number) {
    const at = this.lookup(id);
    if (!at || at.hiddenByFog) return;
    this.graphics
      .circle(at.x, at.y, DOT_RADIUS * px)
      .fill({ color: this.color(faction) })
      .stroke({ color: PLATE_COLOR, width: px });
  }

  private drawPlate(marker: SquadMarker, px: number, placed: Box[], index: number): boolean {
    let x = 0;
    let y = 0;
    let count = 0;
    for (const id of marker.at) {
      const at = this.lookup(id);
      if (!at || at.hiddenByFog) continue;
      x += at.x;
      y += at.y;
      count++;
    }
    if (count === 0 || !this.scenario) return false;
    const label = this.borrowLabel(index);
    if (label.text !== marker.text) label.text = marker.text;
    label.scale.set(1);
    const width = Math.ceil(label.width) + BAND_WIDTH + 8;
    const box = clearOf(
      {
        x: x / count / px - width / 2,
        y: y / count / px - PLATE_HEIGHT / 2,
        width,
        height: PLATE_HEIGHT,
      },
      placed,
    );
    placed.push(box);
    this.plates.push({
      groupId: marker.groupId,
      box: { x: box.x * px, y: box.y * px, width: width * px, height: PLATE_HEIGHT * px },
    });

    const alpha = marker.reported ? REPORTED_ALPHA : 1;
    if (marker.at.some((id) => this.selected.has(id))) {
      this.graphics
        .rect((box.x - 3) * px, (box.y - 3) * px, (width + 6) * px, (PLATE_HEIGHT + 6) * px)
        .fill({ color: 0xf6e3ad, alpha: 0.9 });
    }
    this.graphics
      .rect(box.x * px, box.y * px, width * px, PLATE_HEIGHT * px)
      .fill({ color: PLATE_COLOR, alpha })
      .rect(box.x * px, box.y * px, BAND_WIDTH * px, PLATE_HEIGHT * px)
      .fill({ color: this.color(marker.faction), alpha })
      .rect(box.x * px, box.y * px, width * px, PLATE_HEIGHT * px)
      .stroke({ color: TONES[marker.tone].color, width: 2 * px, alpha });
    label.scale.set(px);
    label.alpha = alpha;
    label.position.set((box.x + BAND_WIDTH + 4) * px, (box.y + PLATE_HEIGHT / 2) * px);
    label.visible = true;
    return true;
  }

  private borrowLabel(index: number): Text {
    let label = this.labelPool[index];
    if (!label) {
      label = new Text({
        text: '',
        resolution: 2,
        style: { fontFamily: 'sans-serif', fontSize: FONT_SIZE, fill: INK, fontWeight: '700' },
      });
      label.anchor.set(0, 0.5);
      this.labels.addChild(label);
      this.labelPool[index] = label;
    }
    return label;
  }
}
