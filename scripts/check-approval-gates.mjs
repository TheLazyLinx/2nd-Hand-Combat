// `npm run check:gates`: the human-approval checkpoints of ADR 0007, read from the diff against the
// merge base with `main`. Locally it compares the working tree, so any checkpoint a branch touches
// fails `verify:fast`; in CI (`.github/workflows/checkpoints.yml`, job "Checkpoint guard") it
// compares the pull request head and passes a checkpoint the PR carries the label `approved:cp<N>`
// for. CHECKPOINT_BASE, CHECKPOINT_HEAD and CHECKPOINT_LABELS (a JSON array) select CI mode.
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
};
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
    if (status === 'A' && path.startsWith('assets/')) add(6, `new asset ${path}`);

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
  return gateFindings(changes, before, after).map((finding) => ({
    ...finding,
    approved: labels.has(`approved:cp${finding.checkpoint}`),
  }));
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const results = checkGates(root);
  for (const { checkpoint, detail, approved } of results) {
    const line = `Checkpoint ${checkpoint} (${CHECKPOINTS[checkpoint]}, ADR 0007): ${detail}.`;
    if (approved) console.log(`${line} Approved by label approved:cp${checkpoint}.`);
    else
      console.error(
        `${line} Needs owner approval; CI accepts it with the PR label approved:cp${checkpoint}.`,
      );
  }
  if (results.some((result) => !result.approved)) process.exit(1);
  console.log('check:gates passed.');
}
