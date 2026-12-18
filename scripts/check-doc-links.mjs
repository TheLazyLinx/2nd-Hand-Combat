// Pointers in the agent-facing documents and source comments resolve: relative Markdown links name
// an existing file, backticked repository paths match a file in the repository, and comments cite
// only `docs/` files that exist. Human records (ADRs, README.md, ASSETS.md) and plans, which name
// files still to be written (`docs/sprints/`, `docs/plans/`), are not checked. Ignored
// build-output folders and npm package names count as known names.

import { existsSync, readFileSync } from 'node:fs';
import { dirname, join, normalize } from 'node:path';
import { isSourceFile } from './check-file-shape.mjs';

const UNCHECKED = /^(?:docs\/decisions\/|docs\/(?:sprints|plans)\/|README\.md$|ASSETS\.md$)/;
const MD_LINK = /\]\(([^)\s]+)\)/g;
const BACKTICK = /`([^`\s]+)`/g;
const PATH_LIKE = /^[\w.-]+(?:\/[\w.-]+)*\/?$/;
const FILE_EXT = /\.(?:rs|ts|svelte|mjs|js|json|md|toml|ya?ml|css|html)$/;
const DOCS_CITATION = /\bdocs\/[\w./-]+\.md\b/g;
const COMMENT_LINE = /^\s*(?:\/\/|\/\*|\*|<!--)/;

function toPosix(path) {
  return normalize(path).replaceAll('\\', '/');
}

/** Every path suffix of every listed file and folder (`a/b/c.rs` gives `c.rs`, `b/c.rs`, `b/`…). */
export function pathIndex(paths) {
  const entries = new Set();
  for (const path of paths) {
    const parts = path.split('/');
    for (let end = 1; end <= parts.length; end++) {
      const folder = end < parts.length ? '/' : '';
      for (let start = 0; start < end; start++)
        entries.add(parts.slice(start, end).join('/') + folder);
    }
  }
  return entries;
}

function isRepoPath(token) {
  if (!PATH_LIKE.test(token) || token.startsWith('.') || /^\d/.test(token)) return false;
  return FILE_EXT.test(token) || (token.includes('/') && token.endsWith('/'));
}

/** Findings for one Markdown document. `exists(path)` answers for repository-relative paths. */
export function inspectMarkdown(path, text, index, exists) {
  if (UNCHECKED.test(path)) return [];
  const findings = [];
  text.split(/\r?\n/).forEach((line, lineIndex) => {
    const at = `${path}:${lineIndex + 1}`;
    for (const [, target] of line.matchAll(MD_LINK)) {
      if (/^(?:[a-z]+:|#)/i.test(target)) continue;
      const file = toPosix(join(dirname(path), decodeURI(target.split('#')[0])));
      if (!exists(file)) findings.push(`${at}: link to ${target}, which does not exist.`);
    }
    for (const [, token] of line.matchAll(BACKTICK)) {
      if (isRepoPath(token) && !index.has(token))
        findings.push(`${at}: \`${token}\` names no file or folder in the repository.`);
    }
  });
  return findings;
}

/** Findings for one source file: `docs/…` citations in its comment lines must exist. */
export function inspectSource(path, text, exists) {
  const findings = [];
  text.split(/\r?\n/).forEach((line, lineIndex) => {
    if (!COMMENT_LINE.test(line)) return;
    for (const [citation] of line.matchAll(DOCS_CITATION)) {
      if (!exists(citation))
        findings.push(`${path}:${lineIndex + 1}: cites ${citation}, which does not exist.`);
    }
  });
  return findings;
}

/** Folders `.gitignore` names and the npm packages the project depends on. */
function knownNames(directory) {
  const ignored = readFileSync(join(directory, '.gitignore'), 'utf8')
    .split(/\r?\n/)
    .filter((line) => /^[\w./-]+\/$/.test(line));
  const manifest = JSON.parse(readFileSync(join(directory, 'package.json'), 'utf8'));
  const packages = Object.keys({ ...manifest.dependencies, ...manifest.devDependencies });
  return [...pathIndex(ignored.map((folder) => folder + '.')), ...packages];
}

export function checkDocLinks(directory, paths) {
  const index = pathIndex(paths);
  for (const name of knownNames(directory)) index.add(name);
  const listed = new Set(paths);
  const exists = (path) => listed.has(path) || existsSync(join(directory, path));
  return paths.flatMap((path) => {
    if (path.endsWith('.md'))
      return inspectMarkdown(path, readFileSync(join(directory, path), 'utf8'), index, exists);
    if (isSourceFile(path))
      return inspectSource(path, readFileSync(join(directory, path), 'utf8'), exists);
    return [];
  });
}
