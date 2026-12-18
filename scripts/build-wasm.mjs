// Builds `crates/sim-wasm` with wasm-pack into `apps/web/src/generated/wasm` (release, or a
// debug build with `--dev`).

import { join } from 'node:path';
import { root, runTool } from './tooling.mjs';
runTool('wasm-pack', [
  'build',
  'crates/sim-wasm',
  '--target',
  'web',
  '--out-dir',
  join(root, 'apps/web/src/generated/wasm'),
  '--out-name',
  'sim_wasm',
  '--no-pack',
  process.argv.includes('--dev') ? '--dev' : '--release',
]);
