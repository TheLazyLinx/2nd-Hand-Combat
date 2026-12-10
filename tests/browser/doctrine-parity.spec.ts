// The browser's optimistic doctrine resolution (`lib/doctrine.ts`, shown while Worker analysis is
// in flight) must match Rust's authoritative analysis (review 2026-12-09 N4). Runs in Node
// against the real generated WASM bindings: `analyze_scenario_json` is the same call the Worker
// makes for an `analyze` command.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { expect, test } from '@playwright/test';
import {
  analyze_scenario_json,
  catalog_json,
  initSync,
} from '../../apps/web/src/generated/wasm/sim_wasm.js';
import {
  resolveGroupDoctrineLocal,
  resolveUnitDoctrineLocal,
} from '../../apps/web/src/lib/doctrine';
import type { Catalog, Scenario, ScenarioAnalysis } from '../../apps/web/src/lib/types';

initSync({
  module: readFileSync(
    fileURLToPath(new URL('../../apps/web/src/generated/wasm/sim_wasm_bg.wasm', import.meta.url)),
  ),
});
const catalog = JSON.parse(catalog_json()) as Catalog;

/**
 * Bois-le-Comte with a third group level (group 6 under section 2 under platoon 1) and one
 * override at each level: the French faction, groups 1, 2 and 6, and soldier `unitId`.
 */
function nestedFixture(): { scenario: Scenario; unitId: number } {
  const builtIn = catalog.scenarios.find((s) => s.id === 'bois-le-comte-1914');
  if (!builtIn) throw new Error('Built-in scenario bois-le-comte-1914 is missing.');
  const scenario = structuredClone(builtIn.scenario);
  const group = (id: number) => {
    const found = scenario.groups.find((g) => g.id === id);
    if (!found) throw new Error(`Group ${id} is missing.`);
    return found;
  };
  scenario.factions[0]!.doctrine = { ...scenario.factions[0]!.doctrine, fallbackHp: 40 };
  // Replace (not merge) the overrides on the chain under test so each level owns its fields;
  // the other groups keep their built-in overrides for the parity check.
  group(1).doctrine = {
    engagementDistance: 120,
    grenades: structuredClone(catalog.defaultDoctrine.grenades),
  };
  group(2).doctrine = { formation: 'column' };
  scenario.groups.push({ ...structuredClone(group(2)), id: 6, name: 'Half-section', parent: 2 });
  group(6).doctrine = { firePosture: 'prone' };
  const unit = scenario.units.find((u) => u.group === 2);
  if (!unit) throw new Error('Section 2 has no soldiers.');
  unit.group = 6;
  unit.doctrine = { fireTempo: 'deliberate' };
  return { scenario, unitId: unit.id };
}

test('local doctrine resolution matches Rust analysis for every unit and group', () => {
  const { scenario, unitId } = nestedFixture();
  const analysis = JSON.parse(analyze_scenario_json(JSON.stringify(scenario))) as ScenarioAnalysis;
  expect(analysis.unitDoctrines).toHaveLength(scenario.units.length);
  expect(analysis.groupDoctrines).toHaveLength(scenario.groups.length);

  for (const fromRust of analysis.unitDoctrines) {
    const unit = scenario.units.find((u) => u.id === fromRust.unitId)!;
    const local = resolveUnitDoctrineLocal(scenario, unit, catalog.defaultDoctrine);
    expect(local, `unit ${unit.id}`).toEqual({
      effective: fromRust.effective,
      provenance: fromRust.provenance,
    });
  }
  for (const fromRust of analysis.groupDoctrines) {
    const local = resolveGroupDoctrineLocal(scenario, fromRust.groupId, catalog.defaultDoctrine);
    expect(local, `group ${fromRust.groupId}`).toEqual({
      effective: fromRust.effective,
      provenance: fromRust.provenance,
    });
  }

  // The fixture reaches every level: each override shows up in the soldier's provenance.
  const { provenance } = analysis.unitDoctrines.find((d) => d.unitId === unitId)!;
  expect(provenance.fallbackHp).toMatchObject({ kind: 'faction', factionId: 0 });
  expect(provenance.engagementDistance).toEqual({
    kind: 'group',
    groupId: 1,
    name: expect.any(String),
  });
  expect(provenance.grenades).toMatchObject({ kind: 'group', groupId: 1 });
  expect(provenance.formation).toMatchObject({ kind: 'group', groupId: 2 });
  expect(provenance.firePosture).toMatchObject({ kind: 'group', groupId: 6 });
  expect(provenance.fireTempo).toEqual({ kind: 'unit', unitId });
});
