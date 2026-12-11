import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { BRAND_FILES, readStamp, sha256 } from './files.ts';
import { gitEnv, sync } from './sync.ts';

let dir: string;
let portal: string;
let root: string;

const git = (...args: string[]) =>
  execFileSync(
    'git',
    ['-C', portal, '-c', 'user.name=t', '-c', 'user.email=t@example.com', '-c', 'core.hooksPath=', ...args],
    { env: gitEnv() },
  )
    .toString()
    .trim();

/** Bytes that a line-ending or encoding conversion would change. */
const bytes = (source: string) => Buffer.from(`${source}\r\nline\n\u0000é`);
const sources = BRAND_FILES.map((file) => file.source);

function commit(files: readonly string[]): string {
  for (const source of files) {
    mkdirSync(dirname(join(portal, source)), { recursive: true });
    writeFileSync(join(portal, source), bytes(source));
  }
  git('add', '-A');
  git('commit', '-q', '--no-gpg-sign', '-m', 'brand');
  return git('rev-parse', 'HEAD');
}

const run = (...argv: string[]) => sync(['--portal', portal, '--ref', 'HEAD', ...argv], root, () => {});

beforeEach(() => {
  dir = mkdtempSync(join(tmpdir(), 'brand-'));
  portal = join(dir, 'portal');
  root = join(dir, 'marketplace');
  mkdirSync(portal);
  mkdirSync(root);
  git('init', '-q');
  git('config', 'core.autocrlf', 'false');
});
afterEach(() => rmSync(dir, { recursive: true, force: true }));

describe('brand sync', () => {
  it('copies the files of the ref byte for byte and stamps the commit', async () => {
    const sha = commit(sources);
    writeFileSync(join(portal, sources[0]), 'not committed');

    await run();

    const stamp = await readStamp(root);
    expect(stamp.commit).toBe(sha);
    for (const [i, { source, path }] of BRAND_FILES.entries()) {
      expect(readFileSync(join(root, path))).toEqual(bytes(source));
      expect(stamp.files[i]).toEqual({ source, path, sha256: sha256(bytes(source)) });
    }
  });

  it('fails clearly without a checkout and writes nothing', async () => {
    await expect(run('--portal', join(dir, 'missing'))).rejects.toThrow(/no git checkout of the Portal at .*missing/);
    expect(readdirSync(root)).toEqual([]);
  });

  it('fails clearly on an unknown ref and writes nothing', async () => {
    commit(sources);
    await expect(run('--ref', 'origin/nope')).rejects.toThrow(/unknown ref "origin\/nope"/);
    expect(readdirSync(root)).toEqual([]);
  });

  it('writes nothing when a source file is missing at the ref', async () => {
    const last = sources.at(-1)!;
    commit(sources.slice(0, -1));
    await expect(run()).rejects.toThrow(`${last} does not exist at HEAD`);
    expect(readdirSync(root)).toEqual([]);
  });
});
