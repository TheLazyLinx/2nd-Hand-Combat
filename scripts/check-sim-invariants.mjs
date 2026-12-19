// Source invariants of `crates/sim-core/src` that the Rust compiler does not enforce: production
// code never branches on `cfg(test)` (a `cfg` naming `test` only gates whole items), and the
// decision layers (`decisions/`, `item_actions/`) never draw from the battle RNG.

import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { isTestFile } from './check-file-shape.mjs';

const SIM_SRC = 'crates/sim-core/src/';
const DECISION_DIRS = ['decisions/', 'item_actions/'];
const TEST_CFG_ATTR = /^\s*#\[cfg\(.*\btest\b.*\]\s*$/;
const TEST_CFG_MACRO = /\bcfg!\(.*\btest\b/;
const ITEM =
  /^\s*(?:#\[|(?:pub(?:\([^)]*\))?\s+)?(?:const|static|fn|mod|use|impl|struct|enum|type|trait|unsafe|extern)\b)/;
const RNG = /\b(?:rng|next_uniform)\b/;

function codeLines(text) {
  return text
    .replace(/^\uFEFF/, '')
    .split(/\r?\n/)
    .map((line) => (line.trimStart().startsWith('//') ? '' : line));
}

/** Findings for one sim-core source file; `path` is relative to the repository root. */
export function inspectSimFile(path, text) {
  if (!path.startsWith(SIM_SRC) || !path.endsWith('.rs') || isTestFile(path)) return [];
  const findings = [];
  const lines = codeLines(text);
  const decision = DECISION_DIRS.some((dir) => path.startsWith(SIM_SRC + dir));
  lines.forEach((line, index) => {
    const at = `${path}:${index + 1}`;
    if (TEST_CFG_MACRO.test(line))
      findings.push(
        `${at}: production code branches on cfg!(test); tests must run the code that ships.`,
      );
    if (TEST_CFG_ATTR.test(line)) {
      const next = lines.slice(index + 1).find((candidate) => candidate.trim() !== '') ?? '';
      if (!ITEM.test(next))
        findings.push(
          `${at}: a cfg naming test gates a statement, not an item; test-only code must be whole items.`,
        );
    }
    if (decision && RNG.test(line))
      findings.push(
        `${at}: decision code reads the battle RNG; chance belongs in execution (movement, combat), not in decisions.`,
      );
  });
  return findings;
}

export function checkSimInvariants(directory, paths) {
  return paths
    .filter((path) => path.startsWith(SIM_SRC) && path.endsWith('.rs'))
    .flatMap((path) => inspectSimFile(path, readFileSync(join(directory, path), 'utf8')));
}
