/** What a screen hands the shared battle controller (`live-battle.svelte.ts`), and its phases. */
import type { PointerModifiers } from '../lib/battlefield';
import type { CompactSnapshotView } from '../lib/compact-snapshot';
import type { Catalog, Point } from '../lib/types';

export type BattlePhase = 'loading' | 'setup' | 'running' | 'paused' | 'finished' | 'error';

export interface LiveBattleOptions {
  /** The catalog arrived: build the initial setup scenario. */
  onReady: (catalog: Catalog) => void;
  onMapClick: (x: number, y: number, modifiers: PointerModifiers) => void;
  /** Map hover in cell coordinates, when the screen shows terrain under the cursor. */
  onHover?: (x: number, y: number) => void;
  /** The pointer's map position (`null` off the map), e.g. for a placement ghost. */
  onPointer?: (point: Point | null) => void;
  /** A right click that did not pan the camera. */
  onSecondaryClick?: (point: Point, modifiers: PointerModifiers) => void;
  /** A new live frame arrived (e.g. to drop a selection that left the frame). */
  onFrame?: (frame: CompactSnapshotView) => void;
  /** Show a command the battle refused as an order error instead of failing the screen. */
  refusalsAsOrderErrors?: boolean;
  /** The "Exact enemy health" option, read when a battle starts (default true). */
  exactEnemyHp?: () => boolean;
}
