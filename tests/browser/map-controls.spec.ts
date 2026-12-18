// Map controls over the real Worker/WASM path: keyboard camera panning (by key position,
// so ZQSD on AZERTY), fit, Space pause/resume (never a start), Shift+1–4 speeds, letter-matched
// undo on AZERTY in Map Maker, quiet shortcuts while typing, the reduced-motion jump of a roster
// double-click, the Layers popover's toggles (dataset counters) and the Symbol Key dialog.
//
// Playwright's keyboard always types a US layout, so AZERTY cases dispatch `KeyboardEvent`s with
// AZERTY's real `key`/`code` pairs.
import { expect, test, type Page } from '@playwright/test';
import { latestFrame, observeWorkers, openSkirmish } from './helpers';
import { PREFERENCES_KEY } from '../../apps/web/src/lib/preferences';

test.beforeEach(async ({ page }) => observeWorkers(page));

const field = (page: Page) => page.getByTestId('battlefield');

async function camera(page: Page, host = field(page)) {
  const value = await host.getAttribute('data-camera');
  const [x, y, zoom] = (value ?? '').split(',').map(Number);
  return { x, y, zoom };
}

async function blur(page: Page) {
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
}

/** Dispatches keydown, then after `holdMs` keyup, as a layout's real `key`/`code` pair. */
async function dispatchKey(page: Page, init: KeyboardEventInit, holdMs = 0) {
  await page.evaluate(
    async ({ init, holdMs }) => {
      const event = (type: string) =>
        new KeyboardEvent(type, { ...init, bubbles: true, cancelable: true });
      document.body.dispatchEvent(event('keydown'));
      if (holdMs > 0) await new Promise((resolve) => setTimeout(resolve, holdMs));
      document.body.dispatchEvent(event('keyup'));
    },
    { init, holdMs },
  );
}

async function zoomIn(page: Page, times = 3) {
  for (let i = 0; i < times; i++) {
    await page.getByRole('button', { name: 'Zoom in', exact: true }).click();
  }
  await blur(page);
  await expect.poll(async () => (await camera(page)).zoom).toBeGreaterThan(1.5);
}

async function startPaused(page: Page, preset: string) {
  await openSkirmish(page);
  await page.getByTestId('map-preset').selectOption(`scenario:${preset}`);
  await expect(page.getByTestId('start-battle')).toBeEnabled();
  await page.getByTestId('start-battle').click();
  await expect.poll(async () => (await latestFrame(page))?.tick ?? 0).toBeGreaterThan(2);
  await page.getByTestId('pause-battle').click();
  await expect(page.getByTestId('battle-status')).toHaveText('PAUSED');
  await blur(page);
}

test('held WASD and arrow keys pan the map, AZERTY Z pans by position, 0 fits it', async ({
  page,
}) => {
  await openSkirmish(page);
  await zoomIn(page);
  const start = await camera(page);

  await page.keyboard.down('d');
  await expect.poll(async () => (await camera(page)).x).toBeGreaterThan(start.x + 1);
  await page.keyboard.up('d');
  // Released, the camera stays put.
  const stopped = await camera(page);
  // Nothing signals that a pan has stopped: re-sample after a window in which a pan still running
  // at 720 px/s would have moved the camera.
  // eslint-disable-next-line no-restricted-properties -- proving an absence of movement
  await page.waitForTimeout(250);
  expect(await camera(page)).toEqual(stopped);

  await page.keyboard.down('ArrowDown');
  await expect.poll(async () => (await camera(page)).y).toBeGreaterThan(stopped.y + 1);
  await page.keyboard.up('ArrowDown');

  // AZERTY's Z sits where QWERTY's W does: it pans up.
  const before = await camera(page);
  await dispatchKey(page, { code: 'KeyW', key: 'z' }, 300);
  expect((await camera(page)).y).toBeLessThan(before.y - 1);

  await page.keyboard.press('0');
  await expect.poll(async () => (await camera(page)).zoom).toBe(1);
});

test('no shortcut fires while typing in a field', async ({ page }) => {
  await openSkirmish(page);
  await zoomIn(page);
  const start = await camera(page);
  await page.getByTestId('time-limit-minutes').focus();
  await page.keyboard.down('d');
  // eslint-disable-next-line no-restricted-properties -- holds D down for as long as a player would
  await page.waitForTimeout(300);
  await page.keyboard.up('d');
  await page.keyboard.press('0');
  await page.keyboard.press('Home');
  expect(await camera(page)).toEqual(start);
});

test('Space pauses and resumes a live battle but never starts one', async ({ page }) => {
  await openSkirmish(page);
  await page.getByTestId('map-preset').selectOption('scenario:bois-le-comte-1914');
  await expect(page.getByTestId('start-battle')).toBeEnabled();
  await blur(page);
  await page.keyboard.press('Space');
  // A battle wrongly started by Space would publish a frame within this window.
  // eslint-disable-next-line no-restricted-properties -- proving that nothing starts
  await page.waitForTimeout(300);
  await expect(page.getByTestId('battle-status')).toHaveText('SETUP');
  expect(await latestFrame(page)).toBeNull();

  await page.getByTestId('start-battle').click();
  await expect.poll(async () => (await latestFrame(page))?.tick ?? 0).toBeGreaterThan(2);
  await blur(page);
  await page.keyboard.press('Space');
  await expect(page.getByTestId('battle-status')).toHaveText('PAUSED');
  // A focused button is not pressed by the same Space.
  await page.getByTestId('resume-battle').focus();
  await page.keyboard.press('Space');
  await expect(page.getByTestId('battle-status')).toHaveText('RUNNING');
});

test('Shift+1–4 set the speed by digit position; AZERTY 1 alone does not', async ({ page }) => {
  await startPaused(page, 'bois-le-comte-1914');
  for (const [digit, speed] of [
    ['Digit4', '4'],
    ['Digit1', '0.5'],
    ['Digit3', '2'],
    ['Digit2', '1'],
  ]) {
    await page.keyboard.press(`Shift+${digit}`);
    await expect(page.getByTestId(`speed-${speed}`)).toHaveAttribute('aria-pressed', 'true');
  }

  await page.keyboard.press('Shift+Digit4');
  // AZERTY's unshifted digit row types `&`: a tool key (Officer Mode), not a speed.
  await dispatchKey(page, { code: 'Digit1', key: '&' });
  await expect(page.getByTestId('speed-4')).toHaveAttribute('aria-pressed', 'true');
  // AZERTY's Shift+& types `1`: still the 0.5× speed.
  await dispatchKey(page, { code: 'Digit1', key: '1', shiftKey: true });
  await expect(page.getByTestId('speed-0.5')).toHaveAttribute('aria-pressed', 'true');
});

test('Ctrl+Z undoes by letter in Map Maker on AZERTY, rather than panning', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('button', { name: /02 Map\s?Maker/i }).click();
  await expect(page.getByText(/Draft can be saved|Ready to test/)).toBeVisible();
  await page.getByLabel('Width', { exact: true }).fill('4');
  await page.getByLabel('Height', { exact: true }).fill('3');
  await page.getByRole('button', { name: 'Preview resize' }).click();
  await page.getByRole('button', { name: 'Apply resize' }).click();
  await expect(page.getByText('4 × 3', { exact: true })).toBeVisible();
  await blur(page);
  // AZERTY's Z is at QWERTY's W position.
  await dispatchKey(page, { code: 'KeyW', key: 'z', ctrlKey: true });
  await expect(page.getByText('128 × 80', { exact: true })).toBeVisible();
});

/** Every `data-camera` value the battlefield shows while `action` runs and settles. */
async function cameraTrail(page: Page, action: () => Promise<void>): Promise<string[]> {
  await field(page).evaluate((el) => {
    const trail: string[] = [];
    (window as unknown as { cameraTrail: string[] }).cameraTrail = trail;
    new MutationObserver(() => trail.push(el.dataset.camera ?? '')).observe(el, {
      attributes: true,
      attributeFilter: ['data-camera'],
    });
  });
  await action();
  // Covers the whole 320 ms glide (GLIDE_MS in camera-motion.ts), and under reduced motion the
  // window in which a stray glide would add camera values.
  // eslint-disable-next-line no-restricted-properties -- records a time-based animation
  await page.waitForTimeout(700);
  const trail = await page.evaluate(
    () => (window as unknown as { cameraTrail: string[] }).cameraTrail,
  );
  return [...new Set(trail)];
}

for (const reducedMotion of ['no-preference', 'reduce'] as const) {
  test(`a roster double-click centres the map (${reducedMotion} motion)`, async ({ page }) => {
    await page.emulateMedia({ reducedMotion });
    await openSkirmish(page);
    await page.getByTestId('map-preset').selectOption('scenario:bois-le-comte-1914');
    const row = page.getByTestId('faction-0').locator('.roster-unit').first();
    await expect(row).toBeVisible();
    const trail = await cameraTrail(page, () => row.dblclick());
    expect(Number(trail.at(-1)?.split(',')[2])).toBe(2);
    if (reducedMotion === 'reduce') expect(trail).toHaveLength(1);
    else expect(trail.length).toBeGreaterThan(3);
  });
}

test('the Layers popover hides and shows overlays and remembers them', async ({ page }) => {
  test.setTimeout(60_000);
  await startPaused(page, 'la-ferte-1914');
  const count = async (name: string) => Number(await field(page).getAttribute(`data-${name}`));
  for (const name of ['rendered-group-links', 'rendered-mg-arcs', 'rendered-hp-bars']) {
    await expect.poll(() => count(name)).toBeGreaterThan(0);
  }
  const units = await field(page).getAttribute('data-rendered-unit-ids');

  await page.getByTestId('layers-button').click();
  await expect(page.getByTestId('layers-button')).toHaveAttribute('aria-expanded', 'true');
  for (const toggle of ['layer-squad-cues', 'layer-mg-arcs', 'layer-hp', 'layer-terrain']) {
    await page.getByTestId(toggle).uncheck();
  }
  await expect.poll(() => count('rendered-group-links')).toBe(0);
  await expect.poll(() => count('rendered-formation-cues')).toBe(0);
  await expect.poll(() => count('rendered-mg-arcs')).toBe(0);
  await expect.poll(() => count('rendered-hp-bars')).toBe(0);
  // Only the overlays go: the soldiers and guns are all still drawn.
  await expect(field(page)).toHaveAttribute('data-rendered-unit-ids', units ?? '');
  expect(await count('rendered-mounts')).toBeGreaterThan(0);

  const stored = await page.evaluate((key) => localStorage.getItem(key), PREFERENCES_KEY);
  expect(JSON.parse(stored ?? '{}')).toMatchObject({
    showHp: false,
    layers: { terrainOverlay: false, showSquadCues: false, showMgArcs: false, showContacts: true },
  });

  await page.keyboard.press('Escape');
  await expect(page.getByTestId('layers-button')).toHaveAttribute('aria-expanded', 'false');
  await expect(page.getByTestId('layers-button')).toBeFocused();
  await page.getByTestId('layers-button').click();
  for (const toggle of ['layer-squad-cues', 'layer-mg-arcs', 'layer-hp']) {
    await page.getByTestId(toggle).check();
  }
  for (const name of ['rendered-group-links', 'rendered-mg-arcs', 'rendered-hp-bars']) {
    await expect.poll(() => count(name)).toBeGreaterThan(0);
  }
});

test('the Symbol Key opens from the map header and returns focus on close', async ({ page }) => {
  await openSkirmish(page);
  const open = page.getByTestId('open-symbol-key');
  await open.click();
  const key = page.getByRole('dialog', { name: 'Symbol key' });
  await expect(key).toBeVisible();
  await expect(key).toHaveAttribute('aria-modal', 'true');
  for (const entry of ['NCO (chevron)', 'Prone or down (flat)', 'Pinned', 'Jammed']) {
    await expect(key.getByText(entry, { exact: true })).toBeVisible();
  }
  const close = key.getByRole('button', { name: 'Close' });
  await expect(close).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(close).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(key).toBeHidden();
  await expect(open).toBeFocused();
  // Esc went to the dialog only: the Skirmish screen is unchanged.
  await expect(page.getByTestId('battle-status')).toHaveText('SETUP');

  await page.getByRole('button', { name: /Main menu/ }).click();
  await page.getByTestId('open-officer-mode').click();
  await page.getByTestId('open-symbol-key').click();
  await page.getByRole('dialog', { name: 'Symbol key' }).getByRole('button').click();
  await expect(page.getByTestId('open-symbol-key')).toBeFocused();
});

for (const layout of ['azerty', 'unavailable'] as const) {
  test(`the shortcut sheet labels position keys for the layout (${layout})`, async ({ page }) => {
    await page.addInitScript((layout) => {
      const azerty = new Map([
        ['KeyW', 'z'],
        ['KeyA', 'q'],
        ['KeyS', 's'],
        ['KeyD', 'd'],
        ['Digit0', 'à'],
        ['Digit1', '&'],
        ['Digit2', 'é'],
        ['Digit3', '"'],
        ['Digit4', "'"],
      ]);
      Object.defineProperty(navigator, 'keyboard', {
        configurable: true,
        value: {
          getLayoutMap: () =>
            layout === 'azerty'
              ? Promise.resolve(azerty)
              : Promise.reject(new DOMException('Blocked', 'SecurityError')),
        },
      });
    }, layout);
    await openSkirmish(page);
    await page.getByTestId('open-shortcuts').click();
    const sheet = page.getByTestId('shortcut-sheet');
    if (layout === 'azerty') {
      await expect(sheet).toContainText('Z Q S D · arrows');
      await expect(sheet).toContainText(`Shift + & É " '`);
      await expect(sheet).toContainText('À · Home');
    } else {
      await expect(sheet).toContainText('W A S D · arrows');
      await expect(sheet).toContainText('Shift + 1 2 3 4');
      await expect(sheet).toContainText('0 · Home');
    }
  });
}
