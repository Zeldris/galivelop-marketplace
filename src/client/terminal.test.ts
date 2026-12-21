import { PassThrough } from 'node:stream';
import { describe, expect, it } from 'vitest';
import { capture, confirm, hasCommand, runScript } from './terminal.ts';

describe('confirm', () => {
  it('reads yes and no from a stream that is not a terminal', async () => {
    const yes = new PassThrough();
    const no = new PassThrough();
    const pending = [confirm('q', yes), confirm('q', no)];
    yes.end('y\n');
    no.end('n\n');
    expect(await Promise.all(pending)).toEqual([true, false]);
  });

  it('resolves false at EOF instead of hanging', async () => {
    const input = new PassThrough();
    const pending = confirm('q', input);
    input.end();
    expect(await pending).toBe(false);
  });
});

describe('runScript', () => {
  it('resolves with the exit code', async () => {
    expect(await runScript('sh', ['-c', 'exit 3'])).toBe(3);
    expect(await runScript('sh', ['-c', 'exit 0'])).toBe(0);
  });
});

describe('hasCommand', () => {
  it('finds sh on PATH and not a missing name; ignores relative folders', async () => {
    expect(await hasCommand('sh')).toBe(true);
    expect(await hasCommand('gvmarket-no-such-command')).toBe(false);
    expect(await hasCommand('sh', 'bin:.')).toBe(false);
  });
});

describe('capture', () => {
  it('returns the output and the exit code, with arguments not read by a shell', async () => {
    expect(await capture('printf', ['%s', '$HOME;x'])).toEqual({ code: 0, stdout: '$HOME;x' });
    expect((await capture('sh', ['-c', 'exit 4'])).code).toBe(4);
  });
});
