// Writes Officer Mode events into the newest real frame, so a spec can show the event log and the
// handover banner what Rust would report (#318). The events themselves are Rust's, and are tested in
// `orders/squad_nerve_tests.rs`.
import type { Page } from '@playwright/test';
import type { HandoverEvent, OfficerSnapshot, SquadNerveEvent } from '../../apps/web/src/lib/types';

/** A change of commander at `tick`, from `from` to `to`. */
export const handover = (tick: number, from: number, to: number): HandoverEvent => ({
  tick,
  previousCommanderId: from,
  newCommanderId: to,
  disruptionUntilTick: tick + 80,
});

/** Who the newest frame says commands, and the ids of the other men of his side in the battle. */
export async function commandAndMen(page: Page): Promise<{ commander: number; men: number[] }> {
  return page.evaluate(() => {
    const { received } = window.observedWorkers.at(-1)!;
    const frame = received.findLast((m) => m.type === 'compactSnapshot');
    if (frame?.type !== 'compactSnapshot' || !frame.officer) {
      throw new Error('No Officer Mode battle is running.');
    }
    const decoded = window.decodeFrame(frame)!;
    const side = frame.officer.playerFaction;
    const commander = frame.officer.activeCommanderId!;
    const own = decoded.units.filter((u) => u.faction === side && u.id !== commander);
    return { commander, men: own.map((u) => u.id) };
  });
}

/**
 * Shows the newest frame again at `tick`, its officer snapshot with these handovers (the newest
 * one in command) and squad nerve events.
 */
export async function showEvents(
  page: Page,
  tick: number,
  handovers: HandoverEvent[],
  nerve: SquadNerveEvent[] = [],
) {
  const officer: Partial<OfficerSnapshot> = {
    recentHandovers: handovers,
    lastHandover: handovers.at(-1) ?? null,
    recentSquadNerve: nerve,
    ...(handovers.length > 0 ? { activeCommanderId: handovers.at(-1)!.newCommanderId } : {}),
  };
  await page.evaluate(
    ({ tick, officer }) => {
      const { worker, received } = window.observedWorkers.at(-1)!;
      const frame = received.findLast((m) => m.type === 'compactSnapshot');
      if (frame?.type !== 'compactSnapshot' || !frame.officer) {
        throw new Error('No Officer Mode battle is running.');
      }
      const data = { ...frame, tick, officer: { ...frame.officer, ...officer } };
      worker.dispatchEvent(new MessageEvent('message', { data }));
    },
    { tick, officer },
  );
}
