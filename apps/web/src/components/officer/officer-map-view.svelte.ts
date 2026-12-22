/**
 * Officer Mode map readouts (parity with Skirmish): the terrain under the
 * cursor for the map header, the hover card for the soldier or heavy MG under the pointer, the
 * squad strip's rows, centring the camera on a squad, whether the shortcut sheet is open, and the
 * scenario the map draws.
 *
 * Invariant: presentation only. During the battle the hover card and the squad strip read only
 * the Commander-POV frame and `OfficerSnapshot`, so fog of war hides exactly what it hides on the
 * map. In the briefing no card is shown, and the map leaves the enemy out unless the player allows
 * the All-seeing viewer.
 */
import { analysisCell, cellReadout } from '../../lib/factions';
import { hoverCard } from '../../lib/hover-card';
import { withoutEnemyDeployment } from '../../lib/officer-setup';
import { officerStripRows } from '../../lib/officer-strip';
import { rosterPoint } from '../../lib/roster-focus';
import type { Point, Scenario } from '../../lib/types';
import type { LiveBattle } from '../live-battle.svelte';

export class OfficerMapView {
  /** The map cell under the cursor. */
  cellX = $state(0);
  cellY = $state(0);
  /** The pointer's map position (`null` off the map). */
  pointer = $state.raw<Point | null>(null);
  sheetOpen = $state(false);

  /** The briefing shows both sides: the player has allowed the All-seeing viewer. */
  readonly briefingAllSeeing = $derived.by(
    () => this.battle.phase === 'setup' && !!this.scenario()?.officerMode?.allowAllSeeingViewer,
  );

  /** What the map draws. Until the first frame brings its own fog, that is the player's side. */
  readonly drawn = $derived.by(() => {
    const scenario = this.scenario();
    if (!scenario || this.battle.snapshot || this.briefingAllSeeing) return scenario;
    return withoutEnemyDeployment(scenario);
  });

  readonly terrainReadout: string = $derived.by(() =>
    cellReadout(
      this.battle.catalog,
      analysisCell(
        this.scenario(),
        this.battle.analysis,
        this.cellX,
        this.cellY,
        this.battle.snapshot?.terrainDelta,
      ),
      this.cellX,
      this.cellY,
    ),
  );

  readonly card = $derived.by(() => {
    const scenario = this.scenario();
    const { catalog, snapshot } = this.battle;
    if (!scenario || !catalog || !snapshot || !this.pointer || !this.battle.live) return null;
    return hoverCard(scenario, catalog, snapshot, this.pointer);
  });

  readonly stripRows = $derived.by(() => {
    const scenario = this.scenario();
    return scenario ? officerStripRows(scenario, this.battle.officer, this.battle.snapshot) : [];
  });

  constructor(
    private readonly battle: LiveBattle,
    private readonly scenario: () => Scenario | null,
  ) {}

  hover(x: number, y: number) {
    this.cellX = x;
    this.cellY = y;
  }

  /** Centres the camera on the soldiers of squad `groupId` the commander can see. */
  centerOnSquad(groupId: number) {
    const scenario = this.scenario();
    if (!scenario) return;
    const point = rosterPoint({ kind: 'squad', groupId }, scenario, this.battle.snapshot);
    if (point) this.battle.battlefield?.centerOn(point);
  }
}
