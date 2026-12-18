// File shape for source files (ADR 0007): a line limit of 400, 500 for Rust `mod.rs` roots and
// 800 for test files, and a module-header comment at the top. Files already over their limit are
// listed in `file-shape-baseline.json` and may not grow past the recorded count.

import { readFileSync } from 'node:fs';
import { basename, join } from 'node:path';

const SOURCE = /\.(?:rs|ts|svelte|mjs|js)$/;
const baselineUrl = new URL('./file-shape-baseline.json', import.meta.url);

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

/** Findings for one file: `text` is its contents, `baseline` maps paths to their allowed count. */
export function inspectFile(path, text, baseline) {
  const lines = text.replace(/^\uFEFF/, '').split(/\r?\n/);
  if (lines.at(-1) === '') lines.pop();
  const findings = [];
  const limit = lineLimit(path);
  const allowed = Math.max(limit, baseline[path] ?? 0);
  if (lines.length > allowed) {
    const over =
      allowed > limit
        ? `${lines.length} lines, more than the ${allowed} recorded for it in scripts/file-shape-baseline.json (limit ${limit})`
        : `${lines.length} lines, over the ${limit}-line limit`;
    const advice = isTestFile(path)
      ? ' Put new tests in a new focused file next to the module (as with formations/halt_tests.rs), not by splitting this one.'
      : '';
    findings.push(`${path}: ${over} (ADR 0007).${advice}`);
  }
  if (!hasHeader(path, lines))
    findings.push(`${path}: no module-header comment at the top of the file (ADR 0007).`);
  return findings;
}

export function checkFileShape(directory, paths, baseline = loadBaseline()) {
  return paths
    .filter(isSourceFile)
    .flatMap((path) => inspectFile(path, readFileSync(join(directory, path), 'utf8'), baseline));
}
