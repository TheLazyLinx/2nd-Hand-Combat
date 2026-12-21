// `npm run check:gates`: the human-approval checkpoints of ADR 0007, read from the diff against the
// merge base with `main`. Locally it compares the working tree, so any checkpoint a branch touches
// fails `verify:fast`; in CI (`.github/workflows/checkpoints.yml`, job "Checkpoint guard") it
// compares the pull request head and passes a checkpoint the PR carries the label `approved:cp<N>`
// for. Two owner gates outside ADR 0007 work the same way with their own labels: declaring a
// licence (`approved:licence`) and adding a Markdown file outside the allowed docs
// (`approved:docs`). With CHECKPOINT_BODY (the PR description, set in CI), an existing test file
// the PR modifies or renames must be listed under the description's "Test edits" heading; no label
// passes that one. CHECKPOINT_BASE and CHECKPOINT_HEAD select CI mode; CHECKPOINT_LABELS (a JSON
// array) holds the PR's labels in either mode.
// Only changed files are read, so test counts are compared as a change over those files.

import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { root } from './tooling.mjs';

export const CHECKPOINTS = {
  1: 'dependencies',
  2: 'scenario schemaVersion',
  3: 'doctrine meaning or outcome fingerprints',
  4: 'loosening or deleting tests',
  5: 'scope documents',
  6: 'art or audio assets',
  licence: 'project licence',
  docs: 'new prose files',
  'test-edits': 'test edits listed in the PR description',
};
/** Failure text for the owner gates that are not numbered checkpoints. */
export const GATE_MESSAGES = {
  licence:
    'No licence has been chosen for this project (see README, Licensing status); adding or declaring one needs owner approval.',
  docs: 'New markdown file outside the allowed docs list; review findings and notes go to a fix, a check, an ADR or an issue, not a new file in the repo.',
};
/** Where third-party and asset licences live: they are not the project declaring one. */
const LICENCE_IGNORED =
  /(?:^|\/)(?:node_modules|target)\/|(?:^|\/)(?:Cargo\.lock|deny\.toml|ASSETS\.md)$/;
const LICENCE_FILE = /(?:^|\/)(?:LICEN[SC]E|COPYING)[^/]*$/i;
const CARGO_LICENCE = /^\s*license(?:-file)?\s*=.*$/gm;
/** Test files by name: a changed one must be listed under "Test edits" in the PR description. */
const TEST_FILE = /(?:^|\/)(?:[^/]+_tests\.rs|tests\.rs)$|(?:^|\/)tests\/|\.spec\.ts$|\.test\.mjs$/;
/** Markdown files a branch may add without `approved:docs`. */
const ALLOWED_DOCS =
  /^(?:README\.md|ASSETS\.md|(?:.*\/)?(?:AGENTS|CLAUDE)\.md|docs\/(?:decisions|sprints)\/[^/]+\.md|\.github\/.+\.md)$/;
/** Art, audio, video and font files by extension; anything under `assets/` counts whatever its type. */
const ASSET_FILE =
  /\.(?:png|jpe?g|gif|webp|avif|svg|ico|bmp|tiff?|psd|aseprite|mp3|wav|ogg|oga|opus|flac|m4a|aac|midi?|mp4|webm|mov|woff2?|ttf|otf|eot)$/i;
/** Pictures of the game for the README: not assets of the game. */
const ASSET_IGNORED = /^docs\/screenshots\//;
const FINGERPRINTS = 'crates/sim-bench/fingerprints.json';
const SCHEMA_FILES = {
  'apps/web/src/lib/scenario-document.ts': /SCENARIO_SCHEMA_VERSION\b[^=]*=\s*(\d+)/,
  'apps/web/src/lib/types.ts': /\bschemaVersion:\s*(\d+)/,
};
const MANIFESTS = /(?:^|\/)(?:Cargo\.toml|Cargo\.lock|package\.json|package-lock\.json)$/;
const CODE = /\.(?:rs|ts|mjs|js)$/;
const TEST_COUNTS = {
  'Rust #[test]': [/\.rs$/, /^\s*#\[test\]/gm],
  'JS/TS test': [/\.(?:ts|mjs|js)$/, /^\s*(?:test|it)(?:\.(?:only|serial))?\(/gm],
};
const SKIPPED = /^\s*(?:#\[ignore\b|(?:test|it|describe)(?:\.describe)?\.(?:skip|fixme)\()/gm;
const DEP_SECTION = /^(?:(?:workspace|target\..+)\.)?(?:dev-|build-)?dependencies(?:\.[\w-]+)?$/;

function git(args, directory, input) {
  const run = spawnSync('git', args, {
    cwd: directory,
    input,
    maxBuffer: 256 * 1024 * 1024,
    windowsHide: true,
  });
  if (run.error) throw run.error;
  if (run.status !== 0)
    throw new Error(`git ${args.join(' ')} failed: ${run.stderr.toString().trim()}`);
  return run.stdout;
}

/** Contents of `paths` at commit `rev` (null where a path does not exist), in one git call. */
export function readAt(directory, rev, paths) {
  const contents = new Map();
  if (paths.length === 0) return contents;
  const out = git(['cat-file', '--batch'], directory, paths.map((p) => `${rev}:${p}\n`).join(''));
  let offset = 0;
  for (const path of paths) {
    const end = out.indexOf(10, offset);
    const header = out.subarray(offset, end).toString();
    offset = end + 1;
    if (header.endsWith(' missing')) {
      contents.set(path, null);
      continue;
    }
    const size = Number(header.split(' ')[2]);
    contents.set(path, out.subarray(offset, offset + size).toString('utf8'));
    offset += size + 1;
  }
  return contents;
}

function readWorkingTree(directory, paths) {
  return new Map(
    paths.map((path) => {
      const file = join(directory, path);
      return [path, existsSync(file) ? readFileSync(file, 'utf8') : null];
    }),
  );
}

/** Dependency entries of a Cargo manifest as `section name = value` strings. */
export function cargoDependencies(text) {
  const entries = new Set();
  let section = '';
  for (const raw of (text ?? '').split(/\r?\n/)) {
    const line = raw.replace(/#.*/, '').trim();
    const header = /^\[([^\]]+)\]$/.exec(line);
    if (header) section = header[1];
    else if (line && DEP_SECTION.test(section))
      entries.add(`${section} ${line.replace(/\s+/g, ' ')}`);
  }
  return entries;
}

export function npmDependencies(text) {
  if (!text) return new Set();
  const manifest = JSON.parse(text);
  const kinds = ['dependencies', 'devDependencies', 'optionalDependencies', 'peerDependencies'];
  return new Set(
    kinds.flatMap((kind) =>
      Object.entries(manifest[kind] ?? {}).map(([name, version]) => `${kind} ${name}@${version}`),
    ),
  );
}

export function lockPackages(path, text) {
  if (!text) return new Set();
  if (path.endsWith('package-lock.json'))
    return new Set(
      Object.entries(JSON.parse(text).packages ?? {})
        .filter(([key]) => key !== '')
        .map(([key, entry]) => `${key}@${entry.version}`),
    );
  return new Set(
    [...text.matchAll(/^\[\[package\]\]\r?\nname = "([^"]+)"\r?\nversion = "([^"]+)"/gm)].map(
      ([, name, version]) => `${name}@${version}`,
    ),
  );
}

function dependencyEntries(path, text) {
  if (path.endsWith('Cargo.toml')) return cargoDependencies(text);
  if (path.endsWith('package.json')) return npmDependencies(text);
  return lockPackages(path, text);
}

function setDiff(before, after) {
  const added = [...after].filter((entry) => !before.has(entry)).map((entry) => `+${entry}`);
  const removed = [...before].filter((entry) => !after.has(entry)).map((entry) => `-${entry}`);
  return [...added, ...removed];
}

export function testEditMessage(path) {
  return `${path} is an existing test file changed by this PR but not listed under Test edits in the PR description.`;
}

/** The text under the PR description's "Test edits" heading, up to the next heading. */
export function testEditsSection(body) {
  const lines = (body ?? '').split(/\r?\n/);
  const start = lines.findIndex((line) => /^#{1,6}\s*Test edits\b/i.test(line));
  if (start < 0) return '';
  const rest = lines.slice(start + 1);
  const end = rest.findIndex((line) => /^#{1,6}\s/.test(line));
  return (end < 0 ? rest : rest.slice(0, end)).join('\n');
}

/**
 * Existing test files modified (`M`) or renamed (`{ from, to }`) but not named in the "Test edits"
 * section of `body`; a rename counts as listed under either path. New test files are exempt.
 */
export function unlistedTestEdits(changes, renames, body) {
  const section = testEditsSection(body);
  const modified = changes
    .filter(({ status, path }) => status === 'M' && TEST_FILE.test(path))
    .filter(({ path }) => !section.includes(path))
    .map(({ path }) => path);
  const renamed = renames
    .filter(({ from }) => TEST_FILE.test(from))
    .filter(({ from, to }) => !section.includes(from) && !section.includes(to))
    .map(({ from }) => from);
  return [...modified, ...renamed].sort();
}

function packageLicence(text) {
  if (!text) return undefined;
  return JSON.parse(text).license;
}

function count(text, pattern) {
  return (text ?? '').match(pattern)?.length ?? 0;
}

/**
 * The checkpoints a change reaches, as `{ checkpoint, detail }`. `changes` lists `{ status, path }`
 * (git status letters, `A` for added); `before` and `after` map the changed paths to contents.
 */
export function gateFindings(changes, before, after) {
  const findings = [];
  const add = (checkpoint, detail) => findings.push({ checkpoint, detail });
  const changed = changes.map((change) => change.path);

  for (const path of changed.filter((p) => MANIFESTS.test(p))) {
    const delta = setDiff(
      dependencyEntries(path, before.get(path)),
      dependencyEntries(path, after.get(path)),
    );
    const shown = delta.slice(0, 6).join(', ') + (delta.length > 6 ? ', …' : '');
    if (delta.length) add(1, `${path} dependency entries changed: ${shown}`);
  }

  for (const [path, pattern] of Object.entries(SCHEMA_FILES)) {
    if (!changed.includes(path)) continue;
    const was = pattern.exec(before.get(path) ?? '')?.[1];
    const now = pattern.exec(after.get(path) ?? '')?.[1];
    if (was !== now) add(2, `${path} schema version ${was} -> ${now}`);
  }

  if (changed.includes(FINGERPRINTS)) add(3, `${FINGERPRINTS} changed`);

  const code = changed.filter((path) => CODE.test(path));
  const total = (contents, filter, pattern) =>
    code
      .filter((path) => filter.test(path))
      .reduce((sum, p) => sum + count(contents.get(p), pattern), 0);
  for (const [label, [filter, pattern]] of Object.entries(TEST_COUNTS)) {
    const [was, now] = [before, after].map((contents) => total(contents, filter, pattern));
    if (now < was) add(4, `${label} count in the changed files fell from ${was} to ${now}`);
  }
  const [skipsWas, skipsNow] = [before, after].map((contents) => total(contents, CODE, SKIPPED));
  if (skipsNow > skipsWas)
    add(4, `ignored or skipped tests in the changed files rose from ${skipsWas} to ${skipsNow}`);

  if (changed.includes('SCOPE.md')) add(5, 'SCOPE.md changed');

  for (const { status, path } of changes)
    if (
      status === 'A' &&
      !ASSET_IGNORED.test(path) &&
      (path.startsWith('assets/') || ASSET_FILE.test(path))
    )
      add(6, `new asset ${path}`);

  for (const { status, path } of changes) {
    if (LICENCE_IGNORED.test(path)) continue;
    if (status === 'A' && LICENCE_FILE.test(path)) add('licence', `new licence file ${path}`);
    if (path.endsWith('Cargo.toml')) {
      const was = new Set(before.get(path)?.match(CARGO_LICENCE) ?? []);
      for (const line of after.get(path)?.match(CARGO_LICENCE) ?? [])
        if (!was.has(line)) add('licence', `${path} declares ${line.trim()}`);
    }
    if (/(?:^|\/)package\.json$/.test(path)) {
      const now = packageLicence(after.get(path));
      if (now !== undefined && now !== packageLicence(before.get(path)))
        add('licence', `${path} declares "license": ${JSON.stringify(now)}`);
    }
  }

  for (const { status, path } of changes)
    if (status === 'A' && path.endsWith('.md') && !ALLOWED_DOCS.test(path))
      add('docs', `new Markdown file ${path}`);

  return findings;
}

/** `{ status, path }` changes from `base` to `head`, or to the working tree when `head` is null. */
export function changesSince(directory, base, head) {
  const fields = git(
    ['diff', '--name-status', '--no-renames', '-z', base, ...(head ? [head] : [])],
    directory,
  )
    .toString()
    .split('\0')
    .filter(Boolean);
  const changes = [];
  for (let index = 0; index + 1 < fields.length; index += 2)
    changes.push({ status: fields[index][0], path: fields[index + 1] });
  if (!head) {
    const untracked = git(['ls-files', '--others', '--exclude-standard', '-z'], directory);
    for (const path of untracked.toString().split('\0').filter(Boolean))
      changes.push({ status: 'A', path });
  }
  return changes;
}

/** Renamed files `{ from, to }` between `base` and `head` (or the working tree). */
export function renamesSince(directory, base, head) {
  const fields = git(
    ['diff', '--name-status', '-M', '-z', base, ...(head ? [head] : [])],
    directory,
  )
    .toString()
    .split('\0')
    .filter(Boolean);
  const renames = [];
  for (let index = 0; index < fields.length;) {
    const status = fields[index];
    if (status.startsWith('R') || status.startsWith('C')) {
      if (status.startsWith('R')) renames.push({ from: fields[index + 1], to: fields[index + 2] });
      index += 3;
    } else index += 2;
  }
  return renames;
}

function mergeBase(directory, head, target) {
  const candidates = target ? [target] : ['origin/main', 'main'];
  for (const candidate of candidates) {
    try {
      return git(['merge-base', head, candidate], directory).toString().trim();
    } catch {
      // Try the next candidate: a clone without `origin/main` still has `main`.
    }
  }
  throw new Error(`Cannot find the merge base of ${head} with ${candidates.join(' or ')}.`);
}

export function checkGates(directory, env = process.env) {
  const head = env.CHECKPOINT_HEAD || null;
  const base = mergeBase(directory, head ?? 'HEAD', env.CHECKPOINT_BASE);
  const labels = new Set(env.CHECKPOINT_LABELS ? JSON.parse(env.CHECKPOINT_LABELS) : []);
  const changes = changesSince(directory, base, head);
  const wanted = changes
    .map((change) => change.path)
    .filter((path) => MANIFESTS.test(path) || CODE.test(path) || path in SCHEMA_FILES);
  const before = readAt(directory, base, wanted);
  const after = head ? readAt(directory, head, wanted) : readWorkingTree(directory, wanted);
  const findings = gateFindings(changes, before, after).map((finding) => ({
    ...finding,
    approved: labels.has(approvalLabel(finding.checkpoint)),
  }));
  if (env.CHECKPOINT_BODY !== undefined)
    for (const path of unlistedTestEdits(
      changes,
      renamesSince(directory, base, head),
      env.CHECKPOINT_BODY,
    ))
      findings.push({ checkpoint: 'test-edits', detail: path, approved: false });
  return findings;
}

/** The PR label that approves a gate: `approved:cp<N>` for ADR 0007 checkpoints. */
export function approvalLabel(gate) {
  return typeof gate === 'number' ? `approved:cp${gate}` : `approved:${gate}`;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const results = checkGates(root);
  for (const { checkpoint, detail, approved } of results) {
    if (checkpoint === 'test-edits') {
      console.error(testEditMessage(detail));
      continue;
    }
    const label = approvalLabel(checkpoint);
    const line =
      typeof checkpoint === 'number'
        ? `Checkpoint ${checkpoint} (${CHECKPOINTS[checkpoint]}, ADR 0007): ${detail}.`
        : `${GATE_MESSAGES[checkpoint]} (${detail})`;
    if (approved) console.log(`${line} Approved by label ${label}.`);
    else if (typeof checkpoint === 'number')
      console.error(`${line} Needs owner approval; CI accepts it with the PR label ${label}.`);
    else console.error(`${line} CI accepts it with the PR label ${label}.`);
  }
  if (results.some((result) => !result.approved)) process.exit(1);
  console.log('check:gates passed.');
}
