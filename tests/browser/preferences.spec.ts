// Player preferences (UI_IMPROVEMENTS U1): parsing with per-field fallback, persistence across a
// reload, the preferences a battle screen opens with, remembered docks, malformed and blocked
// storage, and the Home screen's featured 1914 scenario and roadmap line.
import { expect, test, type Page } from '@playwright/test';
import {
  defaultPreferences,
  parsePreferences,
  PREFERENCES_KEY,
} from '../../apps/web/src/lib/preferences';
import { observeWorkers } from './helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

test('parsePreferences keeps valid fields and defaults the rest', { tag: '@smoke' }, () => {
  expect(parsePreferences(null)).toEqual(defaultPreferences());
  expect(parsePreferences('{not json')).toEqual(defaultPreferences());
  expect(parsePreferences('[1, 2]')).toEqual(defaultPreferences());
  const parsed = parsePreferences(
    JSON.stringify({
      showHp: 'yes',
      exactEnemyHp: false,
      defaultSpeed: 3,
      pauseOnContact: true,
      layers: { terrainOverlay: false },
      docks: { left: false, right: 'open' },
      unknownLaterField: 1,
    }),
  );
  expect(parsed).toEqual({
    ...defaultPreferences(),
    exactEnemyHp: false,
    pauseOnContact: true,
    layers: { ...defaultPreferences().layers, terrainOverlay: false },
    docks: { left: false, right: true },
  });
  expect(parsePreferences(JSON.stringify({ defaultSpeed: 0.5 })).defaultSpeed).toBe(0.5);
});

async function openOptions(page: Page) {
  await page.getByRole('button', { name: /Options/ }).click();
  await expect(page.getByRole('heading', { name: /Options/ })).toBeVisible();
}

test('preferences survive a reload and set up Skirmish and Officer Mode', async ({ page }) => {
  await page.goto('/');
  await openOptions(page);
  await page.getByRole('checkbox', { name: 'Show' }).uncheck();
  await page.getByTestId('pref-default-speed').selectOption('2');
  await page.getByRole('checkbox', { name: 'Pause on first contact' }).check();
  await page.getByRole('checkbox', { name: 'Terrain grid on battle maps' }).uncheck();
  await page.getByRole('checkbox', { name: 'Left panel open' }).uncheck();

  await page.reload();
  await openOptions(page);
  await expect(page.getByRole('checkbox', { name: 'Show' })).not.toBeChecked();
  await expect(page.getByTestId('pref-default-speed')).toHaveValue('2');
  await expect(page.getByRole('checkbox', { name: 'Pause on first contact' })).toBeChecked();
  await expect(
    page.getByRole('checkbox', { name: 'Terrain grid on battle maps' }),
  ).not.toBeChecked();
  await expect(page.getByRole('checkbox', { name: 'Left panel open' })).not.toBeChecked();
  const stored = await page.evaluate((key) => localStorage.getItem(key), PREFERENCES_KEY);
  expect(JSON.parse(stored ?? '{}')).toMatchObject({ showHp: false, defaultSpeed: 2 });

  await page.getByRole('button', { name: /Back/ }).click();
  await page.getByRole('button', { name: /01 Skirmish/ }).click();
  await expect(page.getByTestId('battle-status')).toHaveText('SETUP');
  await expect(page.getByTestId('speed-2')).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByTestId('pause-on-contact')).toBeChecked();
  await page.getByTestId('layers-button').click();
  await expect(page.getByRole('checkbox', { name: 'Terrain grid' })).not.toBeChecked();
  await expect(page.getByRole('button', { name: 'Show left panel' })).toHaveAttribute(
    'aria-pressed',
    'false',
  );

  await page.getByRole('button', { name: /Main menu/ }).click();
  await page.getByTestId('open-officer-mode').click();
  await expect(page.getByTestId('speed-2')).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByTestId('pause-on-contact')).toBeChecked();
  await page.getByTestId('layers-button').click();
  await expect(page.getByRole('checkbox', { name: 'Terrain grid' })).not.toBeChecked();
});

test('a battle screen remembers the docks the player leaves', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('button', { name: /01 Skirmish/ }).click();
  await expect(page.getByTestId('battle-status')).toHaveText('SETUP');
  await page.getByRole('button', { name: 'Hide right panel' }).click();
  await page.reload();
  await page.getByTestId('open-officer-mode').click();
  await expect(page.getByRole('button', { name: 'Show right panel' })).toHaveAttribute(
    'aria-pressed',
    'false',
  );
  await page.getByRole('button', { name: /Main menu/ }).click();
  await openOptions(page);
  await expect(page.getByRole('checkbox', { name: 'Right panel open' })).not.toBeChecked();
  await page.getByTestId('reset-preferences').click();
  await expect(page.getByRole('checkbox', { name: 'Right panel open' })).toBeChecked();
});

test('malformed saved preferences fall back to defaults without errors', async ({ page }) => {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await page.addInitScript((key) => localStorage.setItem(key, '{"showHp": fal'), PREFERENCES_KEY);
  await page.goto('/');
  await openOptions(page);
  await expect(page.getByRole('checkbox', { name: 'Show' })).toBeChecked();
  await expect(page.getByTestId('pref-default-speed')).toHaveValue('1');
  // A change replaces the malformed record with a valid one.
  await page.getByRole('checkbox', { name: 'Exact enemy health' }).uncheck();
  const stored = await page.evaluate((key) => localStorage.getItem(key), PREFERENCES_KEY);
  expect(JSON.parse(stored ?? '{}')).toMatchObject({ exactEnemyHp: false, showHp: true });
  expect(errors).toEqual([]);
});

test('blocked storage keeps defaults and says changes are not saved', async ({ page }) => {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await page.addInitScript(() => {
    Object.defineProperty(window, 'localStorage', {
      get() {
        throw new DOMException('Storage is blocked', 'SecurityError');
      },
    });
  });
  await page.goto('/');
  await openOptions(page);
  await expect(page.getByTestId('preferences-unsaved')).toHaveCount(0);
  await page.getByRole('checkbox', { name: 'Pause on first contact' }).check();
  await expect(page.getByTestId('preferences-unsaved')).toBeVisible();
  // The change still applies for this visit.
  await page.getByRole('button', { name: /Back/ }).click();
  await page.getByRole('button', { name: /01 Skirmish/ }).click();
  await expect(page.getByTestId('pause-on-contact')).toBeChecked();
  expect(errors).toEqual([]);
});

test('Home features a 1914 scenario and lists future modes as roadmap text', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByTestId('roadmap-modes')).toContainText('Campaign');
  await expect(page.getByRole('button', { name: /Campaign|Puzzles/ })).toHaveCount(0);

  await page.getByTestId('featured-skirmish').click();
  await expect(page.getByTestId('battle-status')).toHaveText('SETUP');
  await expect(page.getByTestId('map-preset')).toHaveValue('scenario:bois-le-comte-1914');
  await expect(page.getByTestId('start-battle')).toBeEnabled();

  await page.getByRole('button', { name: /Main menu/ }).click();
  await page.getByTestId('featured-officer').click();
  await expect(page.getByTestId('officer-scenario-select')).toHaveValue(
    'scenario:bois-le-comte-1914',
  );
});
