// Input that is interrupted or arrives late, over the real Worker/WASM path: a press the browser
// cancels (as it does with a touch it takes over) leaves the Skirmish deployment and the Map Maker
// document as they were, and a Resume pressed just after End battle does not fail the screen.
import { expect, test, type Locator, type Page } from '@playwright/test';
import { analyzed, latestFrame, mapPosition, observeWorkers, openSkirmish, place } from './helpers';
import { openMaker } from './library-helpers';

test.beforeEach(async ({ page }) => {
  await observeWorkers(page);
  await page.emulateMedia({ reducedMotion: 'reduce' });
});

type At = { x: number; y: number };

/** Presses at page point `from` and drags to `to`; then the browser cancels the pointer. */
async function interruptedDrag(page: Page, canvas: Locator, from: At, to: At) {
  // The mouse is pointer 1 in Chromium; the drag itself is a real one.
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(to.x, to.y, { steps: 6 });
  await canvas.evaluate((element, at) => {
    element.dispatchEvent(
      new PointerEvent('pointercancel', {
        pointerId: 1,
        clientX: at.x,
        clientY: at.y,
        bubbles: true,
      }),
    );
  }, to);
  await page.mouse.up();
}

test('an interrupted drag leaves the soldier where he stood, and the next drag moves him', async ({
  page,
}) => {
  await openSkirmish(page);
  await place(page, 0, 20, 20);
  const soldier = async () => (await analyzed(page))?.units[0].position;
  const stood = await soldier();
  expect(stood).toBeDefined();
  const canvas = page.getByTestId('battlefield').locator('canvas');
  const from = (await mapPosition(page, stood!.x, stood!.y)).page;
  const to = (await mapPosition(page, 40, 30)).page;
  const elsewhere = (await mapPosition(page, 60, 30)).page;

  await interruptedDrag(page, canvas, from, to);
  // Had the first drag moved him, this one would start from empty ground.
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(elsewhere.x, elsewhere.y, { steps: 6 });
  await page.mouse.up();
  await expect.poll(async () => (await soldier())?.x).toBeGreaterThan(55);
  const positions = await page.evaluate(() =>
    (window.observedWorkers.at(-1)?.sent ?? []).flatMap((m) =>
      m.type === 'analyze' && m.scenario.units.length ? [m.scenario.units[0].position.x] : [],
    ),
  );
  expect(new Set(positions).size).toBe(2);
});

for (const tool of ['soldier', 'surface'] as const) {
  test(`an interrupted ${tool} press in Map Maker leaves the document as it was`, async ({
    page,
  }) => {
    await openMaker(page);
    const before = await analyzed(page);
    await page.getByTestId(`maker-tool-${tool}`).click();
    if (tool === 'surface') {
      await page.locator('.tool-settings select').first().selectOption({ index: 3 });
    }
    const canvas = page.locator('.maker canvas');
    const at = async (x: number, y: number) =>
      (await mapPosition(page, x, y, canvas, before!.map)).page;
    const [from, to, elsewhere] = [await at(40, 40), await at(48, 44), await at(90, 60)];

    await interruptedDrag(page, canvas, from, to);
    // The next, finished press is the only step on the undo history.
    await page.mouse.click(elsewhere.x, elsewhere.y);
    await expect
      .poll(async () => JSON.stringify(await analyzed(page)))
      .not.toBe(JSON.stringify(before));
    const undo = page.getByRole('button', { name: 'Undo', exact: true });
    await undo.click();
    await expect(undo).toBeDisabled();
    await expect.poll(async () => await analyzed(page)).toEqual(before);
  });
}

test('Resume pressed just after End battle leaves the battle finished', async ({ page }) => {
  await openSkirmish(page);
  await page.getByTestId('map-preset').selectOption('scenario:bois-le-comte-1914');
  await page.getByTestId('start-battle').click();
  await expect.poll(async () => (await latestFrame(page))?.tick ?? 0).toBeGreaterThan(2);
  await page.getByTestId('pause-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('PAUSED');
  // Both presses reach the Worker before its result comes back.
  await page.evaluate(() => {
    for (const id of ['end-battle', 'resume-battle']) {
      document.querySelector<HTMLElement>(`[data-testid="${id}"]`)!.click();
    }
  });
  await expect(page.getByTestId('battle-status')).toHaveText('FINISHED');
  const sent = await page.evaluate(() =>
    window.observedWorkers
      .at(-1)!
      .sent.filter((m) => m.type === 'stop' || m.type === 'resume')
      .map((m) => m.type),
  );
  expect(sent).toEqual(['stop', 'resume']);
  // The Worker answers in order: a reply to a later request proves the resume was dealt with.
  const errors = await page.evaluate(async () => {
    const { worker, received } = window.observedWorkers.at(-1)!;
    worker.postMessage({ type: 'initialize' });
    while (received.filter((m) => m.type === 'ready').length < 2) {
      await new Promise((resolve) => requestAnimationFrame(resolve));
    }
    return received.filter((m) => m.type === 'error');
  });
  expect(errors).toEqual([]);
});
