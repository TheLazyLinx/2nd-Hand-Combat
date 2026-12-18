// File shape for source files (ADR 0007): a line limit of 400, 500 for Rust `mod.rs` roots and
// 800 for test files, and a module-header comment at the top. Files already over their limit are
// listed in `file-shape-baseline.json` and may reach their recorded count plus `HEADROOM`. The
// recorded counts only go down: `lowerBaseline` lowers an entry to a shrunk file's size and drops
// it once the file is back within its limit.

import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { basename, join } from 'node:path';

const SOURCE = /\.(?:rs|ts|svelte|mjs|js)$/;
const baselineUrl = new URL('./file-shape-baseline.json', import.meta.url);
export const HEADROOM = 10;

export function isSourceFile(path) {
  return SOURCE.test(path) && !path.endsWith('.d.ts') && !path.includes('/generated/');
}

export function isTestFile(path) {
  const name = basename(path);
  return (
    name.endsWith('_tests.rs') ||
    name === 'tests.rs' ||
    path.startsWith('tests/') ||
    path.includes('/tests/') ||
    name.endsWith('.spec.ts') ||
    ['oracles.rs', 'test_support.rs', 'test_specs.rs'].includes(name) ||
    (name.startsWith('test_') && name.endsWith('.rs'))
  );
}

export function lineLimit(path) {
  if (isTestFile(path)) return 800;
  if (basename(path) === 'mod.rs') return 500;
  return 400;
}

function firstContent(lines, from = 0) {
  return (
    lines
      .slice(from)
      .find((line) => line.trim() !== '')
      ?.trim() ?? ''
  );
}

export function hasHeader(path, lines) {
  if (path.endsWith('.rs')) return firstContent(lines).startsWith('//!');
  if (path.endsWith('.svelte')) {
    if (firstContent(lines).startsWith('<!--')) return true;
    const script = lines.findIndex((line) => line.trim().startsWith('<script'));
    return script >= 0 && /^(?:\/\/|\/\*)/.test(firstContent(lines, script + 1));
  }
  const content = lines.map((line) => line.trim()).filter(Boolean);
  const first = content[0]?.startsWith('#!') ? content[1] : content[0];
  return /^(?:\/\/|\/\*)/.test(first ?? '');
}

export function loadBaseline() {
  return JSON.parse(readFileSync(baselineUrl, 'utf8'));
}

export function saveBaseline(baseline) {
  const eol = readFileSync(baselineUrl, 'utf8').includes('\r\n') ? '\r\n' : '\n';
  writeFileSync(baselineUrl, (JSON.stringify(baseline, null, 2) + '\n').replaceAll('\n', eol));
}

function splitLines(text) {
  const lines = text.replace(/^\uFEFF/, '').split(/\r?\n/);
  if (lines.at(-1) === '') lines.pop();
  return lines;
}

/**
 * The baseline lowered to the files as they are: `lineCount(path)` gives a file's lines, or null
 * when it no longer exists. Returns the new baseline and one `{ path, from, to }` per change
 * (`to` null when the entry leaves the baseline; `count` the file's lines, null if it is gone).
 */
export function lowerBaseline(baseline, lineCount) {
  const lowered = {};
  const changes = [];
  for (const [path, recorded] of Object.entries(baseline)) {
    const count = lineCount(path);
    if (count === null || count <= lineLimit(path))
      changes.push({ path, from: recorded, to: null, count });
    else if (count < recorded) {
      lowered[path] = count;
      changes.push({ path, from: recorded, to: count, count });
    } else lowered[path] = recorded;
  }
  return { baseline: lowered, changes };
}

/** Findings for one file: `text` is its contents, `baseline` maps paths to their recorded count. */
export function inspectFile(path, text, baseline) {
  const lines = splitLines(text);
  const findings = [];
  const limit = lineLimit(path);
  const recorded = baseline[path];
  const newCode = isTestFile(path)
    ? 'New tests belong in a new focused file next to the module (as with formations/halt_tests.rs)'
    : 'New code belongs in a new module';
  if (recorded !== undefined && lines.length > recorded + HEADROOM)
    findings.push(
      `${path} is ${lines.length} lines, over its limit with no headroom left (baseline ${recorded} + ${HEADROOM}). ${newCode}; splitting this file is a separate task.`,
    );
  else if (recorded === undefined && lines.length > limit)
    findings.push(
      `${path} is ${lines.length} lines, over the ${limit}-line limit (ADR 0007).` +
        (isTestFile(path) ? ` ${newCode}.` : ''),
    );
  if (!hasHeader(path, lines))
    findings.push(`${path}: no module-header comment at the top of the file (ADR 0007).`);
  return findings;
}

export function countFileLines(directory, path) {
  return existsSync(join(directory, path))
    ? splitLines(readFileSync(join(directory, path), 'utf8')).length
    : null;
}

export function checkFileShape(directory, paths, baseline = loadBaseline()) {
  return paths
    .filter(isSourceFile)
    .flatMap((path) => inspectFile(path, readFileSync(join(directory, path), 'utf8'), baseline));
}
