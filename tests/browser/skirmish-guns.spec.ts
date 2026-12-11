// Skirmish heavy MGs and Clear all: a gun set down from the deploy palette goes to the nearest
// squad in crew reach and that squad crews it in the real Worker battle; a gun out of reach waits
// for whoever reaches it and can be handed to a squad, turned, moved and removed; Clear all
// removes every soldier, squad and gun only once confirmed.
import { expect, test, type Page } from '@playwright/test';
import {
  analyzed,
  clickMap,
  dragOnMap,
  latestFrame,
  observeWorkers,
  openSkirmish,
  squadNamed,
} from './helpers';

test.beforeEach(async ({ page }) => observeWorkers(page));

const GUN = 'st-etienne-1907';

/** Deploys a French escouade facing east with its line at x = 12.5, as "Escouade 1". */
async function escouade(page: Page) {
  await page.getByTestId('deploy-squad-fr-escouade-1914').click();
  await clickMap(page, 12.5, 40);
  await expect
    .poll(async () => squadNamed(await analyzed(page), 'Escouade 1')?.units.length)
    .toBe(15);
  return squadNamed(await analyzed(page), 'Escouade 1')!;
}

async function gun(page: Page, x: number, y: number) {
  await page.getByTestId(`deploy-gun-${GUN}`).click();
  await clickMap(page, x, y);
  await expect(page.getByTestId('gun-card')).toBeVisible();
  await expect.poll(async () => (await analyzed(page))?.emplacedWeapons.length).toBe(1);
  return (await analyzed(page))!.emplacedWeapons[0];
}

test('a heavy MG set down near a rifle squad goes to that squad, which crews it in battle', async ({
  page,
}) => {
  await openSkirmish(page);
  const squad = await escouade(page);
  const placed = await gun(page, 20.5, 40.5);
  expect(placed).toMatchObject({
    definitionId: GUN,
    position: { x: 20.5, y: 40.5 },
    initialState: 'emplaced',
    initialFaction: 0,
    assignedGroup: squad.group.id,
  });
  await expect(page.getByTestId('gun-crew')).toHaveValue(String(squad.group.id));
  await expect(page.getByTestId('gun-crew-note')).toContainText('Soldiers of Escouade 1');
  await expect(page.getByTestId('roster-gun-1')).toContainText('Crew: Escouade 1');

  await page.getByTestId('add-soldier-1').click();
  await page.getByTestId('deploy-squad-de-gruppe-1914').click();
  await clickMap(page, 110.5, 40);
  await expect(page.getByTestId('start-battle')).toBeEnabled();
  await page.getByTestId('start-battle').click();
  const riflemen = squad.units.map((u) => u.id);
  await expect
    .poll(
      async () => {
        const gunner = (await latestFrame(page))?.emplacedWeapons[0]?.gunnerId;
        return gunner != null && riflemen.includes(gunner);
      },
      { timeout: 15_000 },
    )
    .toBe(true);
});

test('a gun out of reach waits for any soldier and can be handed to a squad, turned and removed', async ({
  page,
}) => {
  await openSkirmish(page);
  const squad = await escouade(page);
  const placed = await gun(page, 40.5, 64.5);
  expect(placed.assignedGroup).toBeUndefined();
  await expect(page.getByTestId('gun-crew')).toHaveValue('');
  await expect(page.getByTestId('gun-crew-note')).toContainText('first friendly soldier within');

  await page.getByTestId('gun-crew').selectOption(String(squad.group.id));
  await expect
    .poll(async () => (await analyzed(page))?.emplacedWeapons[0]?.assignedGroup)
    .toBe(squad.group.id);
  await expect(page.getByTestId('gun-crew-note')).toContainText('so none will go to it');

  const bearing = async () =>
    Number((await page.getByTestId('gun-bearing').textContent())?.match(/\d+/)?.[0]);
  const before = await bearing();
  await page.getByRole('button', { name: 'Turn right' }).click();
  await expect.poll(bearing).toBe((before + 15) % 360);

  await page.keyboard.press('Delete');
  await expect(page.getByTestId('gun-card')).toHaveCount(0);
  await expect.poll(async () => (await analyzed(page))?.emplacedWeapons.length).toBe(0);
  await expect.poll(async () => (await analyzed(page))?.units.length).toBe(15);
});

test('a dragged gun is set down at the centre of the cell it is dropped on', async ({ page }) => {
  await openSkirmish(page);
  await gun(page, 20.5, 40.5);
  await page.keyboard.press('Escape');
  await expect(page.getByTestId('gun-card')).toHaveCount(0);

  await dragOnMap(page, [20.5, 40.5], [25.3, 45.7]);
  await expect
    .poll(async () => (await analyzed(page))?.emplacedWeapons[0]?.position)
    .toEqual({ x: 25.5, y: 45.5 });
  await expect(page.getByTestId('gun-card')).toBeVisible();
});

test('Clear all removes every soldier, squad and gun once confirmed', async ({ page }) => {
  await openSkirmish(page);
  await expect(page.getByTestId('clear-forces')).toBeDisabled();
  await escouade(page);
  await gun(page, 20.5, 40.5);
  await page.getByTestId('deploy-squad-fr-mg-team-1914').click();
  await clickMap(page, 24.5, 60.5);
  await expect.poll(async () => (await analyzed(page))?.emplacedWeapons.length).toBe(2);

  await page.getByTestId('clear-forces').click();
  await page.getByRole('group', { name: 'Confirm clear all' }).getByText('Keep').click();
  await expect(page.getByTestId('confirm-clear')).toHaveCount(0);
  expect((await analyzed(page))?.units.length).toBe(18);

  await page.getByTestId('clear-forces').click();
  await page.getByTestId('confirm-clear').click();
  await expect
    .poll(async () => {
      const s = await analyzed(page);
      return s && [s.units.length, s.groups.length, s.emplacedWeapons.length];
    })
    .toEqual([0, 0, 0]);
  await expect(page.getByTestId('faction-0').locator('.roster-unit')).toHaveCount(0);
  await expect(page.getByTestId('clear-forces')).toBeDisabled();
  await expect(page.getByTestId('start-battle')).toBeDisabled();
});
