// Shared Playwright steps for the browser specs: Worker message observation, opening Skirmish,
// map coordinates, clicks and drags, placing soldiers, and reading frames and inspected state.

import { expect, type Page } from '@playwright/test';
import { COMPACT_LAYOUT } from '../../apps/web/src/generated/sim-types';
import type {
  InventorySnapshot,
  Scenario,
  Snapshot,
  UnitContactsUpdate,
  UnitSnapshot,
  WorkerCommand,
  WorkerReply,
} from '../../apps/web/src/lib/types';

/** One soldier's per-frame fields, decoded from his compact record. */
export type FrameUnit = Pick<
  UnitSnapshot,
  'id' | 'faction' | 'position' | 'hp' | 'behavior' | 'targetId' | 'shotsFired'
>;
/** A `compactSnapshot` reply with its unit records decoded. */
export type Frame = Omit<Snapshot, 'units'> & { units: FrameUnit[] };

declare global {
  interface Window {
    observedWorkers: {
      worker: Worker;
      url: string;
      received: WorkerReply[];
      times: number[];
      sent: WorkerCommand[];
      terminated: boolean;
    }[];
    /** Decodes a `compactSnapshot` reply in the page; `null` for any other message. */
    decodeFrame: (message: WorkerReply) => Frame | null;
  }
}

/**
 * Observe actual browser Workers without replacing their execution or messages, and install
 * `window.decodeFrame`, which reads compact records with the generated `COMPACT_LAYOUT`.
 */
export async function observeWorkers(page: Page) {
  await page.addInitScript((layout: typeof COMPACT_LAYOUT) => {
    window.decodeFrame = (message) => {
      if (message.type !== 'compactSnapshot') return null;
      const view = new DataView(message.buffer);
      const O = layout.offset;
      const units: FrameUnit[] = [];
      for (let i = 0; i < message.unitCount; i++) {
        const base = i * layout.unitBytes;
        const flags = view.getUint8(base + O.flags);
        units.push({
          id: view.getUint32(base + O.id, true),
          faction: view.getUint32(base + O.faction, true),
          position: { x: view.getFloat64(base + O.x, true), y: view.getFloat64(base + O.y, true) },
          hp: flags & layout.flag.hpWithheld ? null : view.getFloat64(base + O.hp, true),
          behavior: layout.behaviors[view.getUint8(base + O.behavior)] ?? 'dead',
          targetId: flags & layout.flag.hasTarget ? view.getUint32(base + O.targetId, true) : null,
          shotsFired: view.getUint32(base + O.shotsFired, true),
        });
      }
      return {
        tick: message.tick,
        elapsed: message.elapsed,
        result: message.result,
        impacts: message.impacts,
        viewerContacts: message.viewerContacts,
        groups: message.groups,
        objectives: message.objectives,
        emplacedWeapons: message.emplacedWeapons,
        officer: message.officer ?? undefined,
        units,
      };
    };
    window.observedWorkers = [];
    const RealWorker = window.Worker;
    window.Worker = class extends RealWorker {
      record: Window['observedWorkers'][number];
      constructor(url: string | URL, options?: WorkerOptions) {
        super(url, options);
        this.record = {
          worker: this,
          url: String(url),
          received: [],
          times: [],
          sent: [],
          terminated: false,
        };
        window.observedWorkers.push(this.record);
        this.addEventListener('message', (event) => {
          this.record.received.push(event.data);
          this.record.times.push(performance.now());
        });
      }
      override postMessage(message: WorkerCommand) {
        this.record.sent.push(structuredClone(message));
        super.postMessage(message);
      }
      override terminate() {
        this.record.terminated = true;
        super.terminate();
      }
    };
  }, COMPACT_LAYOUT);
}

export async function openSkirmish(page: Page) {
  await page.goto('/');
  await page.getByRole('button', { name: /01 Skirmish/ }).click();
  await expect(page.getByTestId('battle-status')).toHaveText('SETUP');
  await expect(page.getByTestId('battlefield').locator('canvas')).toBeVisible();
}

/** Position of map point (`x`, `y`) on the fitted battlefield canvas, relative to the canvas and
 * to the page. The map's size is read from the battlefield's data attributes unless `size` is
 * given (Map Maker's canvas, `.maker canvas`, has none). */
export async function mapPosition(
  page: Page,
  x: number,
  y: number,
  canvas = page.getByTestId('battlefield').locator('canvas'),
  size?: { width: number; height: number },
) {
  const box = await canvas.boundingBox();
  if (!box) throw new Error('Battlefield canvas has no visible bounds.');
  const dimensions =
    size ??
    (await page.getByTestId('battlefield').evaluate((element) => ({
      width: Number(element.dataset.mapWidth),
      height: Number(element.dataset.mapHeight),
    })));
  const scale = Math.min(box.width / dimensions.width, box.height / dimensions.height);
  const position = {
    x: (box.width - dimensions.width * scale) / 2 + scale * x,
    y: (box.height - dimensions.height * scale) / 2 + scale * y,
  };
  return { position, page: { x: box.x + position.x, y: box.y + position.y } };
}

export async function clickMap(
  page: Page,
  x: number,
  y: number,
  modifiers: ('Shift' | 'Control')[] = [],
) {
  const canvas = page.getByTestId('battlefield').locator('canvas');
  const { position } = await mapPosition(page, x, y, canvas);
  await canvas.click({ position, modifiers });
}

export async function place(page: Page, faction: number, x: number, y: number) {
  await page.getByTestId(`add-soldier-${faction}`).click();
  await page.getByTestId('choose-infantry').click();
  await clickMap(page, x, y);
  await expect(page.getByTestId('selected-unit')).toBeVisible();
}

/** The newest frame from the newest Worker, decoded. */
export async function latestFrame(page: Page): Promise<Frame | null> {
  return page.evaluate(() => {
    const messages = window.observedWorkers.at(-1)?.received ?? [];
    const latest = messages.findLast((message) => message.type === 'compactSnapshot');
    return latest ? window.decodeFrame(latest) : null;
  });
}

/** A frame with the inspected soldier's latest inventory and inspection replies. */
export interface InspectedState {
  frame: Frame;
  inventory: InventorySnapshot;
  inspection: UnitContactsUpdate;
}

/**
 * Soldier `unitId`'s state in the newest Worker's messages, or `null` until it is complete:
 * - by default, the latest frame with his latest inventory and inspection replies;
 * - with `battleId`, the first frame of that battle at or after `minTick` (default 0) that itself
 *   carries his inspection, so frame and inspection describe the same tick, with his inventory as
 *   known by then.
 */
export async function inspectedState(
  page: Page,
  unitId: number,
  first?: { battleId: number; minTick?: number },
): Promise<InspectedState | null> {
  return page.evaluate(
    ({ unitId, first }) => {
      let frame: Frame | null = null;
      let inventory: InventorySnapshot | null = null;
      let inspection: UnitContactsUpdate | null = null;
      for (const m of window.observedWorkers.at(-1)?.received ?? []) {
        if (first && 'battleId' in m && m.battleId !== first.battleId) continue;
        if (m.type === 'compactSnapshot') {
          frame = window.decodeFrame(m);
          if (m.inspectedInventory?.unitId === unitId) inventory = m.inspectedInventory.inventory;
          if (m.inspectedContacts?.unitId === unitId) inspection = m.inspectedContacts;
          const carriesInspection = m.inspectedContacts?.unitId === unitId;
          if (first && frame && inventory && carriesInspection && m.tick >= (first.minTick ?? 0)) {
            return { frame, inventory, inspection: m.inspectedContacts! };
          }
        } else if (m.type === 'unitInventory' && m.update.unitId === unitId) {
          inventory = m.update.inventory;
        } else if (m.type === 'unitContacts' && m.update.unitId === unitId) {
          inspection = m.update;
        }
      }
      if (first || !frame || !inventory || !inspection) return null;
      return { frame, inventory, inspection };
    },
    { unitId, first },
  );
}

/** Frames the page has received from the newest Worker. */
async function receivedFrames(page: Page): Promise<number> {
  return page.evaluate(
    () =>
      (window.observedWorkers.at(-1)?.received ?? []).filter((m) => m.type === 'compactSnapshot')
        .length,
  );
}

/**
 * Asserts a paused battle stays frozen: the Worker sends no new frame while the page renders
 * `frames` animation frames. Proving that nothing happens needs a window; counting the page's
 * own frames, instead of sleeping a fixed time, stretches the window on a slow runner.
 */
export async function expectNoFramesWhilePaused(page: Page, frames = 20) {
  const before = await receivedFrames(page);
  await page.evaluate(
    (count) =>
      new Promise<void>((resolve) => {
        let left = count;
        const next = () => (--left <= 0 ? resolve() : requestAnimationFrame(next));
        requestAnimationFrame(next);
      }),
    frames,
  );
  expect(await receivedFrames(page)).toBe(before);
}

/** The scenario most recently sent to the Worker for analysis: the screen's current setup. */
export function analyzed(page: Page): Promise<Scenario | null> {
  return page.evaluate(() => {
    const sent = window.observedWorkers.at(-1)?.sent ?? [];
    const last = sent.findLast((message) => message.type === 'analyze');
    return last?.type === 'analyze' ? last.scenario : null;
  });
}

/** Units of `scenario`'s first squad named `name`, with the squad. */
export function squadNamed(scenario: Scenario | null, name: string) {
  const group = scenario?.groups.find((g) => g.name === name);
  if (!scenario || !group) return null;
  return { group, units: scenario.units.filter((u) => u.group === group.id) };
}

/** Presses at map point `from`, drags to `to` in steps, and releases. */
export async function dragOnMap(page: Page, from: [number, number], to: [number, number]) {
  const start = (await mapPosition(page, ...from)).page;
  const end = (await mapPosition(page, ...to)).page;
  await page.mouse.move(start.x, start.y);
  await page.mouse.down();
  await page.mouse.move(end.x, end.y, { steps: 8 });
  await page.mouse.up();
}

/** Opens Doctrine Editor section `id` of the editor with test-id `prefix`, if closed. */
export async function openDoctrineSection(
  page: Page,
  id: 'engagement' | 'fire' | 'formation' | 'supplies',
  prefix = '',
) {
  const section = page.getByTestId(`${prefix}${id}-section`);
  if (!(await section.evaluate((d) => (d as HTMLDetailsElement).open)))
    await section.locator(':scope > summary').click();
}
