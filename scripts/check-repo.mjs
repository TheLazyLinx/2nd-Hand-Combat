// `npm run check:repo`: file shape, simulation source invariants and documentation pointers over
// the files git lists (tracked and new, not ignored), in one process. Tests in tests/checks.test.mjs.
// Locally it lowers `file-shape-baseline.json` to shrunk files and says so; in CI (`CI` set), where
// nothing is written back, a recorded count above a file's size is a finding.

import { spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { checkDocLinks } from './check-doc-links.mjs';
import {
  checkFileShape,
  countFileLines,
  lineLimit,
  loadBaseline,
  lowerBaseline,
  saveBaseline,
} from './check-file-shape.mjs';
import { checkSimInvariants } from './check-sim-invariants.mjs';
import { root } from './tooling.mjs';

export function listFiles(directory) {
  const listed = spawnSync(
    'git',
    ['ls-files', '--cached', '--others', '--exclude-standard', '-z'],
    { cwd: directory, encoding: 'utf8', maxBuffer: 16 * 1024 * 1024, windowsHide: true },
  );
  if (listed.error) throw listed.error;
  if (listed.status !== 0) throw new Error('Cannot enumerate project files with git ls-files.');
  // An unstaged deletion is still listed by git but has nothing to check.
  return [...new Set(listed.stdout.split('\0').filter(Boolean))].filter((path) =>
    existsSync(join(directory, path)),
  );
}

function describeChange({ path, from, to, count }) {
  if (count === null) return `${path} is gone, so its recorded ${from} leaves the baseline`;
  if (to === null)
    return `${path} is ${count} lines, within its ${lineLimit(path)}-line limit, so its recorded ${from} leaves the baseline`;
  return `${path} is ${count} lines, so its recorded ${from} is lowered to ${to}`;
}

/**
 * The baseline as the files in `directory` stand. When `writeBaseline`, a shrunk file lowers it
 * and the change is a note (the caller saves `baseline`); otherwise the recorded counts stay and
 * each one above its file's size is a finding.
 */
export function reconcileBaseline(directory, recorded, writeBaseline) {
  const lowered = lowerBaseline(recorded, (path) => countFileLines(directory, path));
  const facts = lowered.changes.map(
    (change) => `scripts/file-shape-baseline.json: ${describeChange(change)}`,
  );
  if (writeBaseline)
    return {
      baseline: lowered.baseline,
      changed: facts.length > 0,
      notes: facts.map((fact) => `${fact}.`),
      findings: [],
    };
  return {
    baseline: recorded,
    changed: false,
    notes: [],
    findings: facts.map((fact) => `${fact}; the recorded counts only go down.`),
  };
}

/** `{ findings, notes }`; `writeBaseline` saves a lowered baseline instead of reporting it. */
export function checkRepo(directory, { writeBaseline = !process.env.CI } = {}) {
  const paths = listFiles(directory);
  const { baseline, changed, notes, findings } = reconcileBaseline(
    directory,
    loadBaseline(),
    writeBaseline,
  );
  if (changed) saveBaseline(baseline);
  findings.push(
    ...checkFileShape(directory, paths, baseline),
    ...checkSimInvariants(directory, paths),
    ...checkDocLinks(directory, paths),
  );
  return { findings, notes };
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const { findings, notes } = checkRepo(root);
  for (const note of notes) console.log(note);
  for (const finding of findings) console.error(finding);
  if (findings.length > 0) {
    console.error(`\ncheck:repo found ${findings.length} problem(s).`);
    process.exit(1);
  }
  console.log('check:repo passed.');
}
