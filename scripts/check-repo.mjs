// `npm run check:repo`: file shape, simulation source invariants and documentation pointers over
// the files git lists (tracked and new, not ignored), in one process. Tests in tests/checks.test.mjs.

import { spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { checkDocLinks } from './check-doc-links.mjs';
import { checkFileShape } from './check-file-shape.mjs';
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

export function checkRepo(directory) {
  const paths = listFiles(directory);
  return [
    ...checkFileShape(directory, paths),
    ...checkSimInvariants(directory, paths),
    ...checkDocLinks(directory, paths),
  ];
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const findings = checkRepo(root);
  for (const finding of findings) console.error(finding);
  if (findings.length > 0) {
    console.error(`\ncheck:repo found ${findings.length} problem(s).`);
    process.exit(1);
  }
  console.log('check:repo passed.');
}
