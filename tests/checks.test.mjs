// Tests for the repository checks run by `npm run check:repo` and for the compiler-enforced rules
// (the sim-core wall-clock lint, Svelte runes mode, the browser-test sleep lint): each fails on a
// seeded violation.

import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, dirname, join, resolve } from 'node:path';
import test from 'node:test';
import { ESLint } from 'eslint';
import { compile } from 'svelte/compiler';
import svelteConfig from '../apps/web/svelte.config.js';
import { inspectMarkdown, inspectSource, pathIndex } from '../scripts/check-doc-links.mjs';
import { inspectFile, isTestFile, lineLimit, lowerBaseline } from '../scripts/check-file-shape.mjs';
import { inspectSimFile } from '../scripts/check-sim-invariants.mjs';
import { reconcileBaseline } from '../scripts/check-repo.mjs';
import { root, toolEnvironment } from '../scripts/tooling.mjs';

const rustHeader = '//! Owns the thing.\n';
const lines = (count, header = rustHeader) => header + 'x\n'.repeat(count - 1);

function fixture() {
  return mkdtempSync(join(tmpdir(), 'combat-checks-'));
}

function removeFixture(directory) {
  const target = resolve(directory);
  assert.equal(dirname(target), resolve(tmpdir()));
  assert.match(basename(target), /^combat-checks-/);
  rmSync(target, { recursive: true, force: true });
}

test('line limits are 400, 500 for mod.rs roots and 800 for test files', () => {
  assert.equal(lineLimit('crates/sim-core/src/combat.rs'), 400);
  assert.equal(lineLimit('crates/sim-core/src/melee/mod.rs'), 500);
  for (const path of [
    'crates/sim-core/src/formations/halt_tests.rs',
    'crates/sim-core/src/map/tests.rs',
    'crates/sim-core/tests/behavior.rs',
    'tests/browser/smoke.spec.ts',
    'crates/sim-core/src/oracles.rs',
    'crates/sim-core/src/navigation/test_search.rs',
    'crates/sim-core/src/decisions/test_support.rs',
    'crates/sim-core/src/definitions/test_specs.rs',
  ])
    assert.ok(isTestFile(path), path);
});

test('a source file over its limit is reported with ADR 0007', () => {
  assert.deepEqual(inspectFile('crates/sim-core/src/a.rs', lines(400), {}), []);
  const [finding] = inspectFile('crates/sim-core/src/a.rs', lines(401), {});
  assert.equal(
    finding,
    'crates/sim-core/src/a.rs is 401 lines, over the 400-line limit (ADR 0007).',
  );
});

test('a test file over 800 lines is told to put new tests in a new focused file', () => {
  const [finding] = inspectFile('crates/sim-core/src/a_tests.rs', lines(801), {});
  assert.match(finding, /over the 800-line limit/);
  assert.match(finding, /new focused file next to the module/);
  assert.match(finding, /halt_tests\.rs/);
});

test('a baselined file may grow 10 lines past its recorded count, and no further', () => {
  const baseline = { 'crates/sim-core/src/sharing.rs': 525 };
  assert.deepEqual(inspectFile('crates/sim-core/src/sharing.rs', lines(535), baseline), []);
  assert.deepEqual(inspectFile('crates/sim-core/src/sharing.rs', lines(536), baseline), [
    'crates/sim-core/src/sharing.rs is 536 lines, over its limit with no headroom left (baseline 525 + 10). New code belongs in a new module; splitting this file is a separate task.',
  ]);
  const tests = { 'crates/sim-core/src/orders/tests.rs': 1011 };
  const [finding] = inspectFile('crates/sim-core/src/orders/tests.rs', lines(1022), tests);
  assert.match(
    finding,
    /baseline 1011 \+ 10\)\. New tests belong in a new focused file next to the module/,
  );
});

test('the baseline only goes down: shrunk files lower it, files within the limit leave it', () => {
  const baseline = {
    'crates/sim-core/src/sharing.rs': 525,
    'crates/sim-core/src/perception.rs': 511,
    'crates/sim-core/src/spatial.rs': 481,
    'crates/sim-core/src/gone.rs': 450,
  };
  const counts = {
    'crates/sim-core/src/sharing.rs': 530,
    'crates/sim-core/src/perception.rs': 505,
    'crates/sim-core/src/spatial.rs': 400,
    'crates/sim-core/src/gone.rs': null,
  };
  const lowered = lowerBaseline(baseline, (path) => counts[path]);
  assert.deepEqual(lowered.baseline, {
    'crates/sim-core/src/sharing.rs': 525,
    'crates/sim-core/src/perception.rs': 505,
  });
  assert.deepEqual(
    lowered.changes.map(({ path, to }) => [path.split('/').at(-1), to]),
    [
      ['perception.rs', 505],
      ['spatial.rs', null],
      ['gone.rs', null],
    ],
  );
});

test('a source file without a module header is reported', () => {
  const cases = [
    ['crates/sim-core/src/a.rs', 'use std::fmt;\n', '#![allow(dead_code)]\n//! Late.\n'],
    ['apps/web/src/lib/a.ts', 'export const a = 1;\n', 'import x from "y";\n// Late.\n'],
    ['apps/web/src/A.svelte', '<script lang="ts">\n  let a = 1;\n</script>\n', '<div></div>\n'],
  ];
  for (const [path, ...bodies] of cases)
    for (const body of bodies)
      assert.deepEqual(inspectFile(path, body, {}), [
        `${path}: no module-header comment at the top of the file (ADR 0007).`,
      ]);
  const headed = [
    ['crates/sim-core/src/a.rs', '\uFEFF//! Owns a.\nuse std::fmt;\n'],
    ['scripts/a.mjs', '#!/usr/bin/env node\n// Owns a.\n'],
    ['apps/web/src/lib/a.ts', '/** Owns a. */\nexport const a = 1;\n'],
    ['apps/web/src/A.svelte', '<script lang="ts">\n  // Owns A.\n</script>\n'],
    ['apps/web/src/B.svelte', '<!-- Owns B. -->\n<div></div>\n'],
  ];
  for (const [path, body] of headed) assert.deepEqual(inspectFile(path, body, {}), [], path);
});

test('in CI a recorded count above its file fails; locally it is lowered instead', () => {
  const directory = fixture();
  try {
    const path = 'crates/sim-core/src/sharing.rs';
    mkdirSync(join(directory, 'crates/sim-core/src'), { recursive: true });
    writeFileSync(join(directory, path), lines(500));
    const recorded = { [path]: 525 };
    const ci = reconcileBaseline(directory, recorded, false);
    assert.deepEqual(ci.findings, [
      `scripts/file-shape-baseline.json: ${path} is 500 lines, so its recorded 525 is lowered to 500; the recorded counts only go down.`,
    ]);
    assert.deepEqual(ci.baseline, recorded);
    assert.equal(ci.changed, false);
    const local = reconcileBaseline(directory, recorded, true);
    assert.deepEqual(local.findings, []);
    assert.deepEqual(local.baseline, { [path]: 500 });
    assert.equal(local.changed, true);
    assert.equal(local.notes.length, 1);
    assert.deepEqual(reconcileBaseline(directory, { [path]: 500 }, false).findings, []);
  } finally {
    removeFixture(directory);
  }
});

test('production sim-core code may not branch on cfg(test)', () => {
  const path = 'crates/sim-core/src/combat.rs';
  const [macro] = inspectSimFile(path, '//! C.\nfn f() {\n    if cfg!(test) { g(); }\n}\n');
  assert.match(macro, /combat\.rs:3: production code branches on cfg!\(test\)/);
  const [statement] = inspectSimFile(
    path,
    '//! C.\nfn f() {\n    #[cfg(test)]\n    let a = 1;\n}\n',
  );
  assert.match(statement, /combat\.rs:3: a cfg naming test gates a statement/);
  const items = [
    '#[cfg(test)]\nmod tests;\n',
    '#[cfg(test)]\npub(crate) use select::select_fire;\n',
    '    #[cfg(test)]\n    pub(crate) fn units_for_test(&self) {}\n',
    '#[cfg(test)]\n#[inline]\nfn helper() {}\n',
    '#[cfg(not(test))]\nconst TEST_UNITS: &[u8] = &[];\n',
    '// if cfg!(test) in a comment\n',
  ];
  for (const body of items) assert.deepEqual(inspectSimFile(path, body), [], body);
  assert.deepEqual(inspectSimFile('crates/sim-core/src/a_tests.rs', 'if cfg!(test) {}\n'), []);
});

test('decision code may not read the battle RNG; execution code may', () => {
  for (const path of [
    'crates/sim-core/src/decisions/engage.rs',
    'crates/sim-core/src/item_actions/mod.rs',
  ]) {
    const [finding] = inspectSimFile(path, '//! D.\nlet roll = next_uniform(&mut battle.rng);\n');
    assert.match(finding, /:2: decision code reads the battle RNG; chance belongs in execution/);
  }
  const roll = '//! C.\nlet roll = next_uniform(&mut self.rng);\n';
  assert.deepEqual(inspectSimFile('crates/sim-core/src/combat.rs', roll), []);
  assert.deepEqual(inspectSimFile('crates/sim-core/src/decisions/charge_tests.rs', roll), []);
});

test('broken Markdown links and unknown backticked paths are reported', () => {
  const index = pathIndex(['crates/sim-core/src/battle/step.rs', 'docs/decisions/0001-a.md']);
  const exists = (path) => ['docs/decisions/0001-a.md', 'SCOPE.md'].includes(path);
  const text = [
    'See [scope](SCOPE.md), [ADR](docs/decisions/0001-a.md#context) and [site](https://x.dev).',
    'Stages in `battle/step.rs`, `src/battle/`, `crates/sim-core/src/battle/step.rs`.',
    'Gone: [plan](IMPROVEMENT_PLAN.md) and `battle/decide.rs`; not paths: `a.b`, `foo()`.',
  ].join('\n');
  assert.deepEqual(inspectMarkdown('AGENTS.md', text, index, exists), [
    'AGENTS.md:3: link to IMPROVEMENT_PLAN.md, which does not exist.',
    'AGENTS.md:3: `battle/decide.rs` names no file or folder in the repository.',
  ]);
  for (const record of [
    'docs/decisions/0002-b.md',
    'README.md',
    'ASSETS.md',
    'docs/sprints/X.md',
    'docs/plans/Y.md',
  ])
    assert.deepEqual(inspectMarkdown(record, text, index, exists), [], record);
});

test('a source comment citing a docs/ file that does not exist is reported', () => {
  const exists = (path) => path === 'docs/decisions/0001-a.md';
  const text = [
    '// See docs/decisions/0001-a.md.',
    ' * See docs/reviews/2026-12-09-code-review.md.',
    "const fixture = 'docs/gone.md';",
  ].join('\n');
  assert.deepEqual(inspectSource('apps/web/src/a.ts', text, exists), [
    'apps/web/src/a.ts:2: cites docs/reviews/2026-12-09-code-review.md, which does not exist.',
  ]);
});

test('Svelte compiles in runes mode, so legacy export let is rejected (ADR 0005)', () => {
  const options = { ...svelteConfig.compilerOptions, filename: 'Legacy.svelte' };
  assert.throws(
    () => compile('<script>\n  export let x;\n</script>\n{x}\n', options),
    /legacy_export_invalid|Cannot use `export let` in runes mode/,
  );
  assert.ok(compile('<script>\n  let { x } = $props();\n</script>\n{x}\n', options).js.code);
});

test('sim-core clippy configuration rejects wall-clock time', () => {
  const crate = fixture();
  try {
    mkdirSync(join(crate, 'src'));
    copyFileSync(join(root, 'rust-toolchain.toml'), join(crate, 'rust-toolchain.toml'));
    writeFileSync(
      join(crate, 'Cargo.toml'),
      '[package]\nname = "seeded-clock"\nversion = "0.0.0"\nedition = "2021"\n\n[workspace]\n',
    );
    writeFileSync(
      join(crate, 'src', 'lib.rs'),
      '//! Seeded violation.\npub fn now() -> std::time::Instant {\n    std::time::Instant::now()\n}\n',
    );
    const run = spawnSync(
      'cargo',
      ['clippy', '--quiet', '--manifest-path', join(crate, 'Cargo.toml'), '--', '-D', 'warnings'],
      {
        cwd: crate,
        encoding: 'utf8',
        windowsHide: true,
        env: {
          ...toolEnvironment(),
          CLIPPY_CONF_DIR: join(root, 'crates', 'sim-core'),
          CARGO_TARGET_DIR: join(root, 'target', 'check-fixtures'),
        },
      },
    );
    assert.ifError(run.error);
    assert.notEqual(run.status, 0, run.stderr);
    assert.match(run.stderr, /disallowed method `std::time::Instant::now`/);
  } finally {
    removeFixture(crate);
  }
});

test('browser tests may not sleep for a fixed time without a stated reason', async () => {
  const eslint = new ESLint({ cwd: root });
  const lint = async (code) => {
    const filePath = join(root, 'tests/browser/seeded.spec.ts');
    const [result] = await eslint.lintText(code, { filePath });
    return result.messages.map((m) => m.ruleId ?? m.message);
  };
  const sleep = 'export async function f(page: { waitForTimeout(ms: number): Promise<void> }) {\n';
  assert.deepEqual(await lint(`${sleep}  await page.waitForTimeout(250);\n}\n`), [
    'no-restricted-properties',
  ]);
  const disable = '  // eslint-disable-next-line no-restricted-properties -- proving an absence\n';
  assert.deepEqual(await lint(`${sleep}${disable}  await page.waitForTimeout(250);\n}\n`), []);
  const unused = await lint(`${sleep}${disable}  void page;\n}\n`);
  assert.equal(unused.length, 1);
  assert.match(unused[0], /Unused eslint-disable directive/);
});

// A filter that matches no test passes, so a renamed test would switch the fingerprint gate off.
test('test:rust leaves out exactly the one test that check:fingerprints runs', () => {
  const { scripts } = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8'));
  const name = /-- (\S+)$/.exec(scripts['check:fingerprints'])[1];
  assert.equal(/--skip (\S+)$/.exec(scripts['test:rust'])[1], name);
  const listed = spawnSync('git', ['grep', '-hE', `fn \\w*${name}\\w*\\(`, '--', 'crates'], {
    cwd: root,
    encoding: 'utf8',
  });
  assert.equal(listed.stdout.trim().split('\n').length, 1);
  const suite = readFileSync(join(root, 'crates/sim-bench/tests/doctrine_suite.rs'), 'utf8');
  assert.match(suite, new RegExp(`#\\[test\\]\\s+fn \\w*${name}\\(`));
});
