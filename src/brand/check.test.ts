import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import type { Fetch } from '../generator/github.ts';
import { check } from './check.ts';
import { sha256, STAMP_PATH } from './files.ts';

const BASE = 'https://raw.githubusercontent.com/owner/portal/main/';
const sources = ['a.css', 'b.png'];
let root: string;

beforeEach(() => {
  root = mkdtempSync(join(tmpdir(), 'brand-check-'));
  mkdirSync(dirname(join(root, STAMP_PATH)), { recursive: true });
  const files = sources.map((source) => ({ source, path: source, sha256: sha256(Buffer.from(source)) }));
  writeFileSync(join(root, STAMP_PATH), JSON.stringify({ repo: 'owner/portal', commit: 'abcdef0123', files }));
});
afterEach(() => rmSync(root, { recursive: true, force: true }));

/** Serves each source with its own name as content, unless `b` says otherwise for `b.png`. */
async function output(b?: () => Response): Promise<string[]> {
  const lines: string[] = [];
  const asked: string[] = [];
  const fetch: Fetch = async (url, init) => {
    asked.push(url);
    expect(init?.signal).toBeInstanceOf(AbortSignal);
    const source = url.slice(BASE.length);
    return source === 'b.png' && b ? b() : new Response(source);
  };
  await check(root, fetch, (line) => lines.push(line));
  if (asked.length) expect(asked).toEqual(sources.map((source) => BASE + source));
  return lines;
}

describe('brand check', () => {
  it('reports no drift when main matches the stamp', async () => {
    expect(await output()).toEqual(['brand check: 2 files match owner/portal main.']);
  });

  it('warns about the file that drifted', async () => {
    expect(await output(() => new Response('new'))).toEqual([
      '::warning::brand drift: b.png changed in owner/portal since abcdef0. Run npm run brand:sync.',
    ]);
  });

  it('warns on an HTTP error', async () => {
    expect(await output(() => new Response('', { status: 404 }))).toEqual([
      '::warning::brand check: b.png: HTTP 404. Drift unknown.',
    ]);
  });

  it('warns on a network error, with its cause', async () => {
    const down = (): Response => {
      throw new TypeError('fetch failed', { cause: new Error('ENOTFOUND\n100%') });
    };
    expect(await output(down)).toEqual(['::warning::brand check: b.png: fetch failed: ENOTFOUND%0A100%25. Drift unknown.']);
  });

  it('warns, without throwing, when there is no stamp', async () => {
    rmSync(join(root, STAMP_PATH));
    const lines = await output();
    expect(lines).toHaveLength(1);
    expect(lines[0]).toMatch(/^::warning::brand check: ENOENT/);
  });
});
