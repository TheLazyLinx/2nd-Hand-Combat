// The built-in linked battles, *The cottages*, as Skirmish offers them (#243).
import { expect, test, type Page } from '@playwright/test';
import { openSkirmish } from './helpers';

const status = (page: Page) => page.getByTestId('battle-status');

async function openBriefing(page: Page) {
  await openSkirmish(page);
  await page.getByTestId('map-preset').selectOption({ label: 'The cottages, September 1914' });
  await expect(status(page)).toHaveText('BRIEFING');
}

test('the cottages open on a briefing with two plans and start either way', async ({ page }) => {
  await openBriefing(page);
  const briefing = page.getByTestId('operation-briefing');
  await expect(briefing).toContainText('within ten minutes');
  await expect(briefing).toContainText('About an hour later the Germans');
  await expect(page.getByTestId('faction-0').locator('.roster-unit')).toHaveCount(46);
  await expect(page.getByTestId('plan-0')).toBeChecked();
  await page.getByTestId('plan-1').check();
  await page.getByTestId('begin-operation').click();
  await expect(status(page)).toHaveText('RUNNING');
});

test('the cottages are taken and held from start to finish @stress', async ({ page }) => {
  test.setTimeout(360_000);
  await openBriefing(page);
  await page.getByTestId('plan-1').check();
  await page.getByTestId('begin-operation').click();
  await page.getByTestId('speed-4').click();
  await expect(status(page)).toHaveText('REGROUP', { timeout: 150_000 });
  await expect(page.getByTestId('battlefield')).toHaveAttribute(
    'data-posting-areas',
    'North cottage;South cottage;Rear',
  );
  await expect(page.getByTestId('map-shift')).toContainText('100 m east');
  await expect(page.getByTestId('men-fit')).toContainText('15 fresh men joining them');
  await page.getByTestId('start-second').click();
  await expect(status(page)).toHaveText('RUNNING');
  await expect(page.getByTestId('aar-modal')).toBeVisible({ timeout: 200_000 });
  await expect(page.getByTestId('summary-second')).toBeVisible();
});
