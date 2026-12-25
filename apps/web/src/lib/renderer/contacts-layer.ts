/**
 * Fog-of-war contact marker layer (ADR 0011):
 * renders reported contacts as hollow markers with error rings and last-known contacts
 * as fading ghosts with age readouts. Presentation only; never mutates simulation state.
 */

import { Container, Graphics, Text } from 'pixi.js';
import { factionColor } from '../factions';
import { formatFixed } from '../format';
import { COMMANDER_REPORTS } from '../../generated/sim-types';
import type { Scenario, ViewerContact } from '../types';
import type { MapView } from './map-view';

/** How long a soldier remembers an enemy he no longer sees. */
const MEMORY_WINDOW_SECONDS = 10;
const FAINTEST = 0.18;
/** The least a marker measures across on screen, in pixels, so that it can be seen zoomed out. */
const MIN_MARKER_PIXELS = 7;

/**
 * How strongly to draw `contact`, from 1 (just seen) down to `FAINTEST`. What the Officer Mode
 * commander has been told fades over the time he keeps a report: a runner's news is older than a
 * soldier's memory when it arrives.
 */
export function contactFade(
  contact: Pick<ViewerContact, 'source' | 'ageSeconds'>,
  commander: boolean,
): number {
  const window =
    commander && contact.source === 'reported'
      ? COMMANDER_REPORTS.keptSeconds
      : MEMORY_WINDOW_SECONDS;
  return Math.max(FAINTEST, 1 - contact.ageSeconds / window);
}

export class ContactsLayer {
  readonly graphics = new Graphics();
  readonly labels = new Container();

  private labelPool: Text[] = [];
  private lastScenario: Scenario | null = null;
  private lastContacts: readonly ViewerContact[] = [];
  private commander = false;
  /** Draws fog-of-war contact and ghost markers. */
  shown = true;

  constructor(private readonly mapView: MapView) {}

  get layers(): Container[] {
    return [this.graphics, this.labels];
  }

  private borrowLabel(index: number): Text {
    let label = this.labelPool[index];
    if (!label) {
      label = new Text({
        text: '',
        resolution: 2,
        style: {
          fontFamily: 'sans-serif',
          fontSize: 13,
          fill: 0x262b20,
          fontWeight: '600',
        },
      });
      label.scale.set(0.022);
      label.anchor.set(0.5, 0);
      this.labels.addChild(label);
      this.labelPool[index] = label;
    }
    return label;
  }

  clear() {
    this.lastScenario = null;
    this.lastContacts = [];
    this.graphics.clear();
    for (const label of this.labelPool) label.visible = false;
    this.mapView.host.dataset.renderedContacts = '0';
    this.mapView.host.dataset.renderedReportedContacts = '0';
    this.mapView.host.dataset.renderedGhostContacts = '0';
  }

  /** `commander`: the battle is seen by Officer Mode's commander. */
  update(scenario: Scenario, contacts: readonly ViewerContact[], commander: boolean) {
    this.lastScenario = scenario;
    this.commander = commander;
    this.lastContacts = contacts;
    this.redraw();
  }

  redraw() {
    this.graphics.clear();
    for (const label of this.labelPool) label.visible = false;
    if (
      !this.shown ||
      !this.mapView.ready ||
      !this.lastScenario ||
      this.lastContacts.length === 0
    ) {
      this.mapView.host.dataset.renderedContacts = '0';
      this.mapView.host.dataset.renderedReportedContacts = '0';
      this.mapView.host.dataset.renderedGhostContacts = '0';
      return;
    }

    const showLabels = this.mapView.scene.scale.x >= 8;
    const grow = Math.max(1, MIN_MARKER_PIXELS / (0.6 * this.mapView.scene.scale.x));
    let labelIndex = 0;
    let rendered = 0;
    let reportedCount = 0;
    let ghostCount = 0;

    for (const contact of this.lastContacts) {
      // Currently seen enemies are already rendered as live unit sprites in BattleLayer.
      if (contact.currentlySeen) continue;
      const { x, y } = contact.position;
      if (!this.mapView.inView(x, y)) continue;

      const color = factionColor(this.lastScenario.factions, contact.faction);
      const fade = contactFade(contact, this.commander);

      if (contact.source === 'reported') {
        reportedCount++;
        if (contact.errorRadius > 0) {
          this.graphics
            .circle(x, y, contact.errorRadius)
            .fill({ color, alpha: 0.08 * fade })
            .stroke({ color, width: 0.05, alpha: 0.55 * fade });
        }
        // Hollow marker indicating a reported (indirect) contact.
        this.graphics
          .circle(x, y, 0.3 * grow)
          .stroke({ color, width: 0.08 * grow, alpha: 0.9 * fade })
          .circle(x, y, 0.21 * grow)
          .stroke({ color: 0xf4ead0, width: 0.03 * grow, alpha: 0.7 * fade });
      } else {
        ghostCount++;
        // Fading ghost marker for a last-known direct sighting no longer in line of sight.
        this.graphics
          .circle(x, y, 0.28 * grow)
          .fill({ color, alpha: 0.52 * fade })
          .stroke({ color: 0xf4ead0, width: 0.05 * grow, alpha: 0.65 * fade });
      }

      if (showLabels) {
        const label = this.borrowLabel(labelIndex++);
        const hopSuffix =
          contact.source === 'reported' && contact.hops > 1 ? ` · ${contact.hops}h` : '';
        label.text = `${formatFixed(contact.ageSeconds, 1)}s${hopSuffix}`;
        label.alpha = Math.max(0.35, fade);
        label.position.set(x, y + 0.36);
        label.visible = true;
      }
      rendered++;
    }

    this.mapView.host.dataset.renderedContacts = String(rendered);
    this.mapView.host.dataset.renderedReportedContacts = String(reportedCount);
    this.mapView.host.dataset.renderedGhostContacts = String(ghostCount);
  }
}
