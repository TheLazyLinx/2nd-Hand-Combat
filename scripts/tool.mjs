// Runs a toolchain command (`cargo`, `wasm-pack`) with the repository's local `.tools` on the
// path: `node scripts/tool.mjs <tool> [arguments]`.

import { runTool } from './tooling.mjs';
const [command, ...args] = process.argv.slice(2);
if (!command) throw new Error('Usage: node scripts/tool.mjs <tool> [arguments]');
runTool(command, args);
