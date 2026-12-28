// Two small linked battles for the browser specs, over in seconds: Frenchmen hold a post for ten
// seconds against a German close by, then against three more. `cottages.spec.ts` plays the real ones.

import { expect, type Page } from '@playwright/test';
import type {
  Catalog,
  OperationPlan,
  OperationPreset,
  OperationSetup,
  OrderPlan,
  Scenario,
  UnitPlacement,
  WorkerReply,
} from '../../apps/web/src/lib/types';

/** The Germans of the second battle, whom nothing in the break may give away. */
export const RESERVE = { group: 7001, name: 'Hidden reserve', men: [7101, 7102, 7103] };
/** The first battle's German. */
export const OUTPOST = 901;

const FRENCH = [1, 2, 3, 4, 5, 6, 7, 8];
type Factions = Catalog['defaultFactions'];
type Squad = { id: number; name: string; faction: number };

function man(id: number, faction: number, group: number, x: number, y: number): UnitPlacement {
  return {
    id,
    faction,
    group,
    position: { x, y },
    definitionId: faction === 0 ? 'fr-infantry-1914' : 'de-infantry-1914',
    doctrine: {},
  } as UnitPlacement;
}

function battle(factions: Factions, squads: Squad[], units: UnitPlacement[]): Scenario {
  return {
    seed: 42,
    timeLimit: 10,
    factions,
    groups: squads.map((squad) => ({ ...squad, parent: null, leader: null, doctrine: {} })),
    loadouts: [],
    objectiveZones: [
      {
        id: 1,
        name: 'The post',
        shape: { kind: 'rect', x: 10, y: 20, width: 15, height: 30 },
        holdSeconds: 60,
        initialOwner: 0,
      },
    ],
    map: {
      width: 120,
      height: 60,
      surfaces: Array(120 * 60).fill('open'),
      elevations: Array(121 * 61).fill(0),
      obstacles: [],
      patrol: [
        { x: 20.5, y: 30.5 },
        { x: 100.5, y: 30.5 },
      ],
    },
    units,
  } as unknown as Scenario;
}

/** Eight men in one squad. */
export function operation(factions: Factions): OperationSetup {
  const section = { id: 1, name: 'Section', faction: 0 };
  const french = FRENCH.map((id) => man(id, 0, 1, 20.5, 20.5 + 3 * id));
  const outpost = { id: 91, name: 'Outpost', faction: 1 };
  const reserve = { id: RESERVE.group, name: RESERVE.name, faction: 1 };
  const reserves = RESERVE.men.map((id, i) => man(id, 1, RESERVE.group, 110.5, 20.5 + 8 * i));
  return {
    faction: 0,
    startAreas: [],
    first: battle(factions, [section, outpost], [...french, man(OUTPOST, 1, 91, 32.5, 32.5)]),
    second: battle(factions, [section, reserve], [...french, ...reserves]),
    lateGroups: [],
    mapShift: 0,
    deploymentAreas: [
      { name: 'Post', shape: { kind: 'rect', x: 0, y: 0, width: 40, height: 60 }, places: [] },
    ],
  };
}

const column = (x: number, y: number, count: number) =>
  Array.from({ length: count }, (_, i) => ({ x, y: y + 2 * i }));

/**
 * The same men in two squads, a third that joins them for the second battle, ten metres of map
 * shift, and three areas. The rear holds two squads and the north side one.
 */
export function twoSquads(factions: Factions): OperationSetup {
  const setup = operation(factions);
  const split = (u: UnitPlacement) => (u.id > 4 && u.id < 9 ? { ...u, group: 2 } : u);
  const squads = [
    { id: 1, name: '1re section', faction: 0 },
    { id: 2, name: '2e section', faction: 0 },
  ].map((squad) => ({ ...squad, parent: null, leader: null, doctrine: {} }) as never);
  const fresh = { id: 3, name: 'Renfort', faction: 0, parent: null, leader: null, doctrine: {} };
  for (const stage of [setup.first, setup.second]) {
    stage.groups = [...squads, ...stage.groups.filter((g) => g.faction === 1)];
    stage.units = stage.units.map(split);
  }
  setup.second.groups.push(fresh as never);
  setup.second.units.push(...[31, 32, 33].map((id, i) => man(id, 0, 3, 5.5, 25.5 + 3 * i)));
  setup.mapShift = 10;
  setup.lateGroups = [RESERVE.group];
  // Somebody must come however short the first battle was.
  setup.second.groups.push({ ...fresh, id: 7002, name: 'Vanguard', faction: 1 } as never);
  setup.second.units.push(man(7201, 1, 7002, 112.5, 50.5));
  const rect = (x: number, y: number, width: number, height: number) =>
    ({ kind: 'rect', x, y, width, height }) as const;
  setup.deploymentAreas = [
    { name: 'Post', shape: rect(15, 18, 12, 32), places: [] },
    { name: 'North side', shape: rect(15, 1, 12, 16), places: column(20.5, 3.5, 5) },
    { name: 'Rear', shape: rect(1, 1, 10, 50), places: column(8.5, 5.5, 8) },
  ];
  return setup;
}

/**
 * `twoSquads` with a choice of plan, and room for one squad to start further north. The first plan
 * holds still and the second sends 1re section there.
 */
export function withChoices(factions: Factions): { setup: OperationSetup; plans: OperationPlan[] } {
  const setup = twoSquads(factions);
  const all = { kind: 'rect', x: 10, y: 1, width: 20, height: 50 } as const;
  setup.startAreas = [
    { name: 'The line', shape: all, places: [] },
    { name: 'North start', shape: { ...all, height: 16 }, places: column(20.5, 3.5, 4) },
  ];
  const plan = (payload: OrderPlan['steps'][number]['payload']): OrderPlan => ({
    steps: [{ payload, advanceWhen: { kind: 'immediate' } }],
    contingencies: [],
  });
  const north = plan({ kind: 'moveAdvance', destination: { x: 20.5, y: 10.5 } });
  const plans = [
    { name: 'Stay', description: 'Nobody moves.', squads: [] },
    {
      name: 'Spread out',
      description: 'One squad goes north.',
      squads: [{ group: 1, plan: north }],
    },
  ];
  return { setup, plans };
}

/**
 * `twoSquads` in which 2e section is one man, far out in front of his friends and beside three
 * Germans. He does not come through the first battle, and the others win it.
 */
export function lostSquad(factions: Factions): OperationSetup {
  const setup = twoSquads(factions);
  for (const stage of [setup.first, setup.second])
    stage.units = stage.units.map((u) => (u.group === 2 && u.id !== 8 ? { ...u, group: 1 } : u));
  setup.first.units.find((u) => u.id === 8)!.position = { x: 50.5, y: 32.5 };
  setup.first.units.find((u) => u.id === OUTPOST)!.position = { x: 53.5, y: 32.5 };
  setup.first.units.push(man(902, 1, 91, 53.5, 30.5), man(903, 1, 91, 53.5, 34.5));
  return setup;
}

/**
 * Pauses the battle that was just begun, so that it cannot end while a test looks at it: the first
 * one lasts ten seconds, which a slow machine needs for a few clicks. `reachBreak` lets it go on.
 */
export async function pauseBattle(page: Page) {
  const status = page.locator('[data-testid$="battle-status"]');
  await expect(status).toHaveText('RUNNING');
  await page.keyboard.press('Space');
  await expect(status).toHaveText('PAUSED');
}

/** Fights the first battle, running or paused, to its end at 4×. */
export async function reachBreak(page: Page) {
  const status = page.locator('[data-testid$="battle-status"]');
  await expect(status).toHaveText(/RUNNING|PAUSED|REGROUP/);
  // By keyboard: a button may be gone with the battle before it is clicked.
  await page.keyboard.press('Shift+Digit4');
  if ((await status.textContent())?.trim() === 'PAUSED') await page.keyboard.press('Space');
  await expect(status).toHaveText('REGROUP', { timeout: 20_000 });
  await expect(page.getByTestId('regroup-outcome')).toBeVisible();
}

/**
 * Lists `setup` in every catalog the page gets, as the Worker of a game with linked battles would.
 * Call it after `observeWorkers`. Battles run in the real Worker.
 */
export async function offerOperation(
  page: Page,
  setup: OperationSetup,
  plans: OperationPlan[] = [],
) {
  const preset: OperationPreset = {
    id: 'fixture',
    name: 'The post',
    description: 'Hold the post, then hold it again.',
    setup,
    plans,
  };
  await offerOnly(page, [preset]);
}

/** Lists `presets` and no other linked battles in every catalog the page gets. */
export async function offerOnly(page: Page, presets: OperationPreset[]) {
  await page.addInitScript((offered: OperationPreset[]) => {
    const RealWorker = window.Worker;
    window.Worker = class extends RealWorker {
      constructor(url: string | URL, options?: WorkerOptions) {
        super(url, options);
        // Added before the client's own handler, so it sees the catalog first.
        this.addEventListener('message', ({ data }: MessageEvent<WorkerReply>) => {
          if (data.type !== 'ready') return;
          for (const stage of offered.flatMap(({ setup }) => [setup.first, setup.second]))
            stage.factions = data.catalog.defaultFactions;
          data.catalog.operations = offered;
        });
      }
    };
  }, presets);
}
