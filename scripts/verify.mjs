// Local tiered verification (ADR 0006). `--fast` runs once, before a handoff; the full run
// adds `deny:rust` and the whole Playwright suite including @stress. CI runs the same npm
// scripts split across parallel jobs in .github/workflows/verify.yml, with the wall-clock checks
// (`bench:rust:check`, @stress) in performance.yml and the approval checkpoints (`check:gates`)
// in checkpoints.yml. The `bench:rust` sweep only reports, so it is not a verification step.
//
// The first failing step ends the run, except for `approvals`: those come last and all run,
// because what they find waits for the owner, not for a fix.
import { spawnSync } from 'node:child_process';
import { performance } from 'node:perf_hooks';
import { root } from './tooling.mjs';

const fast = process.argv.includes('--fast');

const steps = fast
  ? [
      'fmt:check',
      'lint:rust',
      'test:rust',
      'check:types-sync',
      'fmt:web:check',
      'lint:web',
      'test:boundaries',
      'check:privacy',
      'test:privacy',
      'check:repo',
      'test:checks',
      'build',
      'check',
      'test:browser:smoke',
    ]
  : [
      'fmt:check',
      'lint:rust',
      'test:rust',
      'deny:rust',
      'check:types-sync',
      'fmt:web:check',
      'lint:web',
      'test:boundaries',
      'check:privacy',
      'test:privacy',
      'check:repo',
      'test:checks',
      'build',
      'check',
      'test:browser',
    ];

const approvals = ['check:fingerprints', 'check:gates'];

const npm = process.platform === 'win32' ? 'npm.cmd' : 'npm';
const totalStart = performance.now();
const summary = [];
const waiting = [];

for (const step of [...steps, ...approvals]) {
  const start = performance.now();
  console.log(`\n=== verify (${fast ? 'fast' : 'full'}): npm run ${step} ===`);
  const result = spawnSync(npm, ['run', step], {
    cwd: root,
    stdio: 'inherit',
    shell: process.platform === 'win32',
    windowsHide: true,
  });
  const seconds = (performance.now() - start) / 1000;
  if (result.error) {
    console.error(`Step "${step}" failed to launch: ${result.error.message}`);
    process.exit(1);
  }
  if (result.status !== 0 && approvals.includes(step)) {
    waiting.push(step);
  } else if (result.status !== 0) {
    console.error(
      `\nverify (${fast ? 'fast' : 'full'}) failed at "${step}" after ${seconds.toFixed(1)}s.`,
    );
    process.exit(result.status ?? 1);
  }
  summary.push({ step, seconds });
}

const totalSeconds = (performance.now() - totalStart) / 1000;
const outcome = waiting.length
  ? `needs the owner's approval: ${waiting.join(', ')} failed, all else passed,`
  : 'passed';
console.log(
  `\n=== verify (${fast ? 'fast' : 'full'}) ${outcome} in ${totalSeconds.toFixed(1)}s ===`,
);
for (const item of summary) {
  console.log(`  ${item.step.padEnd(20)} ${item.seconds.toFixed(1)}s`);
}
if (waiting.length) process.exit(1);
