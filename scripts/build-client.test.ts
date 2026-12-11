import { execFileSync, spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

// The executable is built for linux x64 only (scripts/build-client.ts); elsewhere there is nothing to run.
describe.skipIf(process.platform !== 'linux' || process.arch !== 'x64')('gvmarket executable', () => {
  it('builds and prints its usage', () => {
    execFileSync(process.execPath, ['scripts/build-client.ts'], { stdio: 'pipe' });
    expect(existsSync('dist-client/gvmarket')).toBe(true);
    // The usage goes out with exit code 2, the same as any unknown command.
    const run = spawnSync('dist-client/gvmarket', ['--help'], { encoding: 'utf8' });
    expect(run.status).toBe(2);
    expect(run.stdout + run.stderr).toContain('gvmarket install <id>');
  }, 120_000);
});
