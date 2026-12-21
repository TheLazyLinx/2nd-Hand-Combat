// Tests for `npm run check:gates`: each human-approval checkpoint of ADR 0007 is reported from a
// seeded change in a throwaway git repository, an `approved:cp<N>` label passes only its own
// checkpoint in CI mode, and changes outside the checkpoints pass. The licence and new-prose gates
// are seeded the same way, each with its own approval label, and so is an existing test file
// changed without being listed under "Test edits" in the PR description.

import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, dirname, join, resolve } from 'node:path';
import { after, before, test } from 'node:test';
import {
  cargoDependencies,
  checkGates,
  lockPackages,
  npmDependencies,
  testEditMessage,
} from '../scripts/check-approval-gates.mjs';

const LIB = '//! C.\n#[test]\nfn one() {}\n#[test]\nfn two() {}\n';
const BASE_FILES = {
  'Cargo.toml': '[workspace]\nmembers = ["core"]\n\n[workspace.dependencies]\nserde = "1"\n',
  'Cargo.lock': '[[package]]\nname = "serde"\nversion = "1.0.0"\n',
  'package.json': JSON.stringify({ scripts: { a: 'x' }, dependencies: { svelte: '5.0.0' } }),
  'apps/web/src/lib/types.ts': '// T.\nexport interface D {\n  schemaVersion: 9;\n}\n',
  'apps/web/src/lib/scenario-document.ts': '// S.\nexport const SCENARIO_SCHEMA_VERSION = 9;\n',
  'crates/sim-bench/fingerprints.json': '{"a": 1}\n',
  'crates/core/src/lib.rs': LIB,
  'tests/a.test.mjs': "// A.\ntest('one', () => {});\ntest('two', () => {});\n",
  'crates/core/src/geo_tests.rs': '//! Geometry tests.\nfn geometry_fixture() -> u32 {\n    7\n}\n',
  'SCOPE.md': '# Scope\n',
  'assets/sprites/a.png': 'png',
};
/** One change that reaches every checkpoint. */
const EVERY_CHECKPOINT = {
  'Cargo.toml': BASE_FILES['Cargo.toml'] + 'rand = "0.9"\n',
  'apps/web/src/lib/types.ts': '// T.\nexport interface D {\n  schemaVersion: 10;\n}\n',
  'crates/sim-bench/fingerprints.json': '{"a": 2}\n',
  'crates/core/src/lib.rs': '//! C.\n#[test]\n#[ignore]\nfn one() {}\n',
  'SCOPE.md': '# Scope\nMore.\n',
  'assets/audio/shot.ogg': 'ogg',
};
let repo;
const commits = {};

function git(...args) {
  const run = spawnSync('git', args, { cwd: repo, encoding: 'utf8', windowsHide: true });
  assert.equal(run.status, 0, run.stderr);
  return run.stdout.trim();
}

function write(files) {
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(repo, path)), { recursive: true });
    writeFileSync(join(repo, path), text);
  }
}

function commitOnBranch(branch, change) {
  git('switch', '-q', '-c', branch, 'main');
  change();
  git('add', '-A');
  git('commit', '-q', '-m', branch);
  return git('rev-parse', 'HEAD');
}

function ci(head, labels = [], body) {
  const env = { CHECKPOINT_BASE: commits.main, CHECKPOINT_HEAD: head };
  if (body !== undefined) env.CHECKPOINT_BODY = body;
  return checkGates(repo, { ...env, CHECKPOINT_LABELS: JSON.stringify(labels) });
}

before(() => {
  repo = mkdtempSync(join(tmpdir(), 'combat-gates-'));
  git('init', '-q', '-b', 'main');
  git('config', 'user.email', 'test@example.com');
  git('config', 'user.name', 'Test');
  git('config', 'core.autocrlf', 'false');
  write(BASE_FILES);
  git('add', '-A');
  git('commit', '-q', '-m', 'base');
  commits.main = git('rev-parse', 'HEAD');
  commits.neutral = commitOnBranch('neutral', () =>
    write({
      'package.json': JSON.stringify({ scripts: { b: 'y' }, dependencies: { svelte: '5.0.0' } }),
      'crates/core/src/lib.rs': LIB + '#[test]\nfn three() {}\n',
      'README.md': '# Readme\n',
    }),
  );
  commits.every = commitOnBranch('every', () => {
    write(EVERY_CHECKPOINT);
    rmSync(join(repo, 'tests/a.test.mjs'));
  });
  commits.licence = commitOnBranch('licence', () =>
    write({
      'LICENSE-MIT': 'MIT License\n',
      'crates/core/Cargo.toml': '[package]\nname = "core"\nlicense = "MIT"\n',
      'package.json': JSON.stringify({
        license: 'MIT',
        scripts: { a: 'x' },
        dependencies: { svelte: '5.0.0' },
      }),
      // Third-party and asset licences are not the project declaring one.
      'node_modules/dep/LICENSE': 'third party\n',
      'target/release/COPYING': 'third party\n',
      'deny.toml': '[licenses]\nallow = ["MIT"]\n',
      'ASSETS.md': '# Assets\nsprite.png: CC-BY 4.0\n',
    }),
  );
  commits.assets = commitOnBranch('assets', () =>
    write({
      'assets/fonts/readme.txt': 'any new file here counts\n',
      'apps/web/public/logo.SVG': '<svg/>\n',
      'apps/web/src/lib/shot.mp3': 'mp3',
      'apps/web/src/fonts/face.woff2': 'woff2',
      'docs/screenshots/menu.png': 'png',
      'docs/decisions/figure.png': 'png',
      'apps/web/src/lib/png.ts': '// Not a picture.\n',
    }),
  );
  commits.docs = commitOnBranch('docs', () =>
    write({
      'notes/review.md': '# Review\n',
      'docs/reviews/r1.md': '# R1\n',
      'crates/core/README.md': '# Core\n',
      'docs/decisions/0099-new.md': '# ADR\n',
      'docs/sprints/SPRINT_Z.md': '# Plan\n',
      'apps/web/AGENTS.md': '# Web\n',
      'CLAUDE.md': '# Claude\n',
      '.github/ISSUE_TEMPLATE/bug.md': '# Bug\n',
    }),
  );
  commits.testEdits = commitOnBranch('test-edits', () => {
    write({
      'tests/a.test.mjs': BASE_FILES['tests/a.test.mjs'] + '// Both cases share a fixture.\n',
      'crates/core/src/shape_tests.rs': BASE_FILES['crates/core/src/geo_tests.rs'],
      'tests/b.test.mjs': "// B.\ntest('new', () => {});\n",
    });
    rmSync(join(repo, 'crates/core/src/geo_tests.rs'));
  });
});

after(() => {
  const target = resolve(repo);
  assert.equal(dirname(target), resolve(tmpdir()));
  assert.match(basename(target), /^combat-gates-/);
  rmSync(target, { recursive: true, force: true });
});

test('a change outside the checkpoints reports nothing', () => {
  assert.deepEqual(ci(commits.neutral), []);
});

test('each checkpoint is reported from its seeded change', () => {
  assert.deepEqual(
    ci(commits.every).map(({ checkpoint, detail }) => [checkpoint, detail]),
    [
      [1, 'Cargo.toml dependency entries changed: +workspace.dependencies rand = "0.9"'],
      [2, 'apps/web/src/lib/types.ts schema version 9 -> 10'],
      [3, 'crates/sim-bench/fingerprints.json changed'],
      [4, 'Rust #[test] count in the changed files fell from 2 to 1'],
      [4, 'JS/TS test count in the changed files fell from 2 to 0'],
      [4, 'ignored or skipped tests in the changed files rose from 0 to 1'],
      [5, 'SCOPE.md changed'],
      [6, 'new asset assets/audio/shot.ogg'],
    ],
  );
});

test('new art, audio and fonts are flagged wherever they are added, except README screenshots', () => {
  assert.deepEqual(
    ci(commits.assets)
      .map(({ checkpoint, detail }) => [checkpoint, detail])
      .sort(),
    [
      [6, 'new asset apps/web/public/logo.SVG'],
      [6, 'new asset apps/web/src/fonts/face.woff2'],
      [6, 'new asset apps/web/src/lib/shot.mp3'],
      [6, 'new asset assets/fonts/readme.txt'],
      [6, 'new asset docs/decisions/figure.png'],
    ],
  );
  assert.ok(ci(commits.assets, ['approved:cp6']).every((result) => result.approved));
});

test('in CI an approved:cp<N> label passes only its own checkpoint', () => {
  const results = ci(commits.every, ['approved:cp5', 'approved:cp3', 'ui']);
  const approved = results.filter((result) => result.approved).map((r) => r.checkpoint);
  assert.deepEqual(approved, [3, 5]);
  assert.equal(results.filter((result) => !result.approved).length, 6);
});

test('declaring a licence fails unless the PR has approved:licence', () => {
  const results = ci(commits.licence);
  assert.deepEqual(
    results.map(({ checkpoint, detail, approved }) => [checkpoint, detail, approved]),
    [
      ['licence', 'new licence file LICENSE-MIT', false],
      ['licence', 'crates/core/Cargo.toml declares license = "MIT"', false],
      ['licence', 'package.json declares "license": "MIT"', false],
    ],
  );
  assert.ok(ci(commits.licence, ['approved:licence']).every((result) => result.approved));
  assert.ok(ci(commits.licence, ['approved:docs', 'approved:cp1']).every((r) => !r.approved));
});

test('a new Markdown file outside the allowed docs fails unless the PR has approved:docs', () => {
  assert.deepEqual(
    ci(commits.docs).map(({ checkpoint, detail, approved }) => [checkpoint, detail, approved]),
    [
      ['docs', 'new Markdown file crates/core/README.md', false],
      ['docs', 'new Markdown file docs/reviews/r1.md', false],
      ['docs', 'new Markdown file notes/review.md', false],
    ],
  );
  assert.ok(ci(commits.docs, ['approved:docs']).every((result) => result.approved));
  assert.ok(ci(commits.docs, ['approved:licence']).every((result) => !result.approved));
});

test('a changed existing test file must be listed under Test edits in the PR description', () => {
  const unlisted = (body, labels) =>
    ci(commits.testEdits, labels, body)
      .filter((result) => result.checkpoint === 'test-edits')
      .map((result) => [result.detail, result.approved]);
  const both = [
    ['crates/core/src/geo_tests.rs', false],
    ['tests/a.test.mjs', false],
  ];
  // The modified file and the renamed one fail; the new tests/b.test.mjs is exempt.
  assert.deepEqual(unlisted('## Changed\nTidied the tests.\n'), both);
  // Listed under another heading only still fails, and no label passes it.
  const elsewhere =
    '## Changed\n- tests/a.test.mjs\n- crates/core/src/geo_tests.rs\n## Test edits\nNone.\n';
  assert.deepEqual(unlisted(elsewhere, ['approved:test-edits', 'approved:cp4']), both);
  // Listed under Test edits passes; a rename may be listed under its new path.
  const listed =
    '## Test edits\n- `tests/a.test.mjs`: comment.\n- `crates/core/src/shape_tests.rs`: renamed.\n## Remaining\n';
  assert.deepEqual(unlisted(listed), []);
  // Without a PR description (local runs), the rule does not apply.
  assert.deepEqual(
    ci(commits.testEdits).filter((r) => r.checkpoint === 'test-edits'),
    [],
  );
  assert.equal(
    testEditMessage('tests/a.test.mjs'),
    'tests/a.test.mjs is an existing test file changed by this PR but not listed under Test edits in the PR description.',
  );
});

test('locally the working tree is compared, untracked files included', () => {
  git('switch', '-q', 'main');
  write({ 'assets/new.png': 'png', 'SCOPE.md': '# Changed\n' });
  try {
    const results = checkGates(repo, {});
    assert.deepEqual(results.map((r) => [r.checkpoint, r.approved]).sort(), [
      [5, false],
      [6, false],
    ]);
  } finally {
    git('checkout', '-q', '--', 'SCOPE.md');
    rmSync(join(repo, 'assets/new.png'));
  }
});

test('only dependency entries count: script edits and features are not checkpoint 1', () => {
  const manifest = '[package]\nname = "a"\n[dependencies]\nserde = "1"\n[features]\nx = []\n';
  assert.deepEqual([...cargoDependencies(manifest)], ['dependencies serde = "1"']);
  const target = '[target.\'cfg(unix)\'.dev-dependencies]\nlibc = "0.2"\n';
  assert.equal(cargoDependencies(target).size, 1);
  const npm = (scripts) =>
    npmDependencies(JSON.stringify({ scripts, devDependencies: { a: '1' } }));
  assert.deepEqual([...npm({ x: '1' })], [...npm({ y: '2' })]);
  const lock = JSON.stringify({ packages: { '': {}, 'node_modules/a': { version: '1.0.0' } } });
  assert.deepEqual([...lockPackages('package-lock.json', lock)], ['node_modules/a@1.0.0']);
});
