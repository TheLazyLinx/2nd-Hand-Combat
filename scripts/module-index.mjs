// `npm run index [-- <path prefix>…]`: prints each source file's module-header comment, the single
// source of module ownership, as `path: header`. Writes no file. Header rules live in
// check-file-shape.mjs.

import { readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { isSourceFile, isTestFile } from './check-file-shape.mjs';
import { listFiles } from './check-repo.mjs';
import { root } from './tooling.mjs';

function stripComment(line) {
  return line
    .trim()
    .replace(/^(?:\/\/!?|\/\*\*?|\*\/|\*|<!--)/, '')
    .replace(/(?:\*\/|-->)$/, '')
    .trim();
}

/** The header comment of a source file as one line of text ('' when it has none). */
export function headerText(path, text) {
  const lines = text.replace(/^\uFEFF/, '').split(/\r?\n/);
  let start = lines.findIndex((line) => line.trim() !== '' && !line.startsWith('#!'));
  if (path.endsWith('.svelte') && !lines[start]?.trim().startsWith('<!--')) {
    const script = lines.findIndex((line) => line.trim().startsWith('<script'));
    start = lines.findIndex((line, index) => index > script && line.trim() !== '');
  }
  const first = lines[start]?.trim() ?? '';
  const header = [];
  if (first.startsWith('/*') || first.startsWith('<!--')) {
    const close = first.startsWith('<!--') ? '-->' : '*/';
    for (const line of lines.slice(start)) {
      header.push(stripComment(line));
      if (line.includes(close)) break;
    }
  } else {
    const marker = path.endsWith('.rs') ? '//!' : '//';
    for (const line of lines.slice(start)) {
      if (!line.trim().startsWith(marker)) break;
      header.push(stripComment(line));
    }
  }
  return header.filter(Boolean).join(' ');
}

export function moduleIndex(directory, prefixes = []) {
  return listFiles(directory)
    .filter((path) => isSourceFile(path) && !isTestFile(path))
    .filter((path) => prefixes.length === 0 || prefixes.some((prefix) => path.startsWith(prefix)))
    .sort()
    .map((path) => `${path}: ${headerText(path, readFileSync(join(directory, path), 'utf8'))}`);
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  console.log(moduleIndex(root, process.argv.slice(2)).join('\n'));
}
