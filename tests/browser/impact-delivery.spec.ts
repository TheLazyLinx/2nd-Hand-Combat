// Every shot, strike and blast reaches the renderer at every playback speed: the simulation keeps
// each impact for at least as long as the Worker can go between two published frames. Runs in Node
// with the Worker's real pacing (`lib/worker-pacing.ts`) and the real generated WASM battle.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { expect, test } from '@playwright/test';
import { catalog_json, initSync, WasmBattle } from '../../apps/web/src/generated/wasm/sim_wasm.js';
import type { Catalog, ImpactEvent, PlaybackSpeed } from '../../apps/web/src/lib/types';
import { blastRingRadius } from '../../apps/web/src/lib/renderer/effects-layer';
import {
  accrue,
  MAX_CATCHUP_STEPS,
  shouldPublish,
  STEP_MS,
} from '../../apps/web/src/lib/worker-pacing';

initSync({
  module: readFileSync(
    fileURLToPath(new URL('../../apps/web/src/generated/wasm/sim_wasm_bg.wasm', import.meta.url)),
  ),
});
const catalog = JSON.parse(catalog_json()) as Catalog;
const SPEEDS: readonly PlaybackSpeed[] = [0.5, 1, 2, 4];
const BATTLE_TICKS = 400;

/** The impacts a publish sends, as `worker.ts` asks for them. Reading them changes nothing. */
function publish(battle: WasmBattle, lastPublishedTick: number): ImpactEvent[] {
  const frame = battle.publish_frame(lastPublishedTick, undefined, 0);
  try {
    return JSON.parse(frame.impacts_json) as ImpactEvent[];
  } finally {
    frame.free();
  }
}

/**
 * Runs one battle and returns every impact in it, and those each cadence sends. A cadence is the
 * set of ticks it publishes on; the battle's last tick is always published.
 */
function runBattle(cadences: ReadonlyMap<string, ReadonlySet<number>>) {
  const { scenario } = catalog.scenarios.find((s) => s.id === 'bois-le-comte-1914')!;
  const battle = new WasmBattle(JSON.stringify(scenario));
  const all: ImpactEvent[] = [];
  const readers = [...cadences].map(([name, ticks]) => ({
    name,
    ticks,
    last: 0,
    sent: [] as ImpactEvent[],
  }));
  for (let tick = 1; tick <= BATTLE_TICKS; tick++) {
    battle.advance(1);
    all.push(...publish(battle, tick - 1));
    for (const reader of readers) {
      if (tick !== BATTLE_TICKS && !reader.ticks.has(tick)) continue;
      reader.sent.push(...publish(battle, reader.last));
      reader.last = tick;
    }
  }
  battle.free();
  // Enough shots, on enough different ticks, that a short log would lose some.
  expect(new Set(all.map((e) => e.tick)).size).toBeGreaterThan(50);
  return { all, readers };
}

/**
 * The most ticks that can pass between two publishes: every pump of 1 to `MAX_CATCHUP_STEPS`
 * steps, at any speed (it may change between pumps), with the wall-clock rule never helping.
 */
function longestPublishGap(): number {
  let longest = 0;
  for (const lastPublishedTick of [0, 1]) {
    const waiting = [0];
    const seen = new Set(waiting);
    for (let gap = waiting.pop(); gap !== undefined; gap = waiting.pop()) {
      for (let steps = 1; steps <= MAX_CATCHUP_STEPS; steps++) {
        const next = gap + steps;
        for (const speed of SPEEDS) {
          const published = shouldPublish({
            finished: false,
            tick: lastPublishedTick + next,
            lastPublishedTick,
            speed,
            watchingForContact: false,
            msSincePublish: 0,
          });
          if (published) longest = Math.max(longest, next);
          else if (!seen.has(next)) {
            seen.add(next);
            waiting.push(next);
          }
        }
      }
    }
  }
  return longest;
}

/** The ticks a Worker at `speed` publishes on, with a pump every `pumpMs` of wall time. */
function publishTicks(speed: PlaybackSpeed, pumpMs: number): Set<number> {
  const ticks = new Set<number>();
  let [accumulator, tick, last, now, lastMs] = [0, 0, 0, 0, 0];
  while (tick < BATTLE_TICKS) {
    now += pumpMs;
    const owed = accrue(accumulator, pumpMs, speed);
    accumulator = owed.accumulator - owed.steps * STEP_MS;
    if (owed.steps === 0) continue;
    tick += owed.steps;
    const publishNow = shouldPublish({
      finished: false,
      tick,
      lastPublishedTick: last,
      speed,
      watchingForContact: false,
      msSincePublish: now - lastMs,
    });
    if (publishNow) {
      ticks.add(tick);
      [last, lastMs] = [tick, now];
    }
  }
  return ticks;
}

test(
  'every impact reaches a published frame at every speed and after the longest stall',
  { tag: '@smoke' },
  () => {
    const cadences = new Map<string, Set<number>>();
    for (const speed of SPEEDS) {
      for (const pumpMs of [20, 25]) {
        cadences.set(`${speed}× with a pump every ${pumpMs} ms`, publishTicks(speed, pumpMs));
      }
    }
    // At 4× a frame waits for 8 ticks, and a late pump then adds up to a full catch-up.
    const gap = longestPublishGap();
    expect(gap).toBe(7 + MAX_CATCHUP_STEPS);
    const stalled = new Set<number>();
    for (let tick = gap; tick <= BATTLE_TICKS; tick += gap) stalled.add(tick);
    cadences.set(`every ${gap} ticks`, stalled);

    const { all, readers } = runBattle(cadences);
    for (const { name, sent } of readers) expect(sent, name).toEqual(all);
  },
);

test('a blast is drawn out to the radius the simulation harms within', () => {
  const { scenario } = catalog.scenarios.find((s) => s.id === 'bois-le-comte-1914')!;
  const candidate = structuredClone(scenario);
  const center = { x: candidate.map.width / 2, y: candidate.map.height / 2 };
  // A battery on a schedule waits for an enemy; one an officer directs fires where he points.
  candidate.officerMode = { playerFaction: 0, allowAllSeeingViewer: true };
  const radii = (['he', 'shrapnel'] as const).map((shell) => {
    candidate.map.battlefield = {
      rooms: [],
      batteries: [
        {
          faction: 0,
          gun: 'canon-75',
          target: center,
          shell,
          rounds: 1,
          startSeconds: 1,
          intervalSeconds: 5,
          liftForFriendlies: false,
          holdForOrders: true,
        },
      ],
    };
    const battle = new WasmBattle(JSON.stringify(candidate));
    battle.issue_order_json(
      JSON.stringify({
        target: { kind: 'commanderSelf' },
        payload: { kind: 'requestFire', center },
        plan: null,
      }),
    );
    let blast: ImpactEvent | undefined;
    for (let tick = 0; tick < 200 && !blast; tick++) {
      battle.advance(1);
      blast = publish(battle, tick).find((e) => e.source === 'blast');
    }
    battle.free();
    return blast?.blastRadius;
  });
  expect(radii).toEqual([7, 12]);
  // Full size while the ring is still more than half bright, and never beyond the harm radius.
  expect(blastRingRadius(7, 0.4)).toBeCloseTo(7);
  expect(blastRingRadius(7, 1)).toBeCloseTo(7);
  expect(blastRingRadius(7, 0)).toBeLessThan(2);
});
