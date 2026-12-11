import { createHash } from 'node:crypto';
import { mkdtempSync, readdirSync, rmSync, statSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import type { Fetch } from '../generator/github.ts';
import { downloadAsset } from './download.ts';

const body = Buffer.from('hello appimage');
const sha = createHash('sha256').update(body).digest('hex');
const asset = { name: '../evil.AppImage', url: 'https://example.com/a', size: body.length, sha256: sha };
const reply = (data: Buffer | string, status = 200): Fetch => async () => new Response(typeof data === 'string' ? data : new Uint8Array(data), { status });

let dir: string;
beforeEach(() => {
  dir = mkdtempSync(join(tmpdir(), 'gvmarket-dl-'));
});
afterEach(() => rmSync(dir, { recursive: true, force: true }));

describe('downloadAsset', () => {
  it('writes a private random-named file and reports verified', async () => {
    const result = await downloadAsset(asset, { fetch: reply(body), dir });
    expect(result.verified).toBe(true);
    expect(readFileSync(result.file)).toEqual(body);
    expect(statSync(result.file).mode & 0o777).toBe(0o600);
    expect(result.file).not.toContain('evil');
  });

  it('is not verified without a sha256', async () => {
    const result = await downloadAsset({ ...asset, sha256: undefined }, { fetch: reply(body), dir });
    expect(result.verified).toBe(false);
  });

  it('rejects a wrong sha256 and removes the file', async () => {
    await expect(downloadAsset({ ...asset, sha256: 'a'.repeat(64) }, { fetch: reply(body), dir })).rejects.toThrow('sha256 does not match');
    expect(readdirSync(dir)).toEqual([]);
  });

  it('rejects more bytes than announced', async () => {
    await expect(downloadAsset({ ...asset, size: 3 }, { fetch: reply(body), dir })).rejects.toThrow('larger than the 3 bytes');
    expect(readdirSync(dir)).toEqual([]);
  });

  it('rejects fewer bytes than announced', async () => {
    await expect(downloadAsset({ ...asset, size: 100 }, { fetch: reply(body), dir })).rejects.toThrow(`${body.length} bytes, the catalog says 100`);
    expect(readdirSync(dir)).toEqual([]);
  });

  it('rejects a redirect to http', async () => {
    const fetch: Fetch = async () => new Response(null, { status: 302, headers: { location: 'http://example.com/a' } });
    await expect(downloadAsset(asset, { fetch, dir })).rejects.toThrow('not https');
    expect(readdirSync(dir)).toEqual([]);
  });

  it('reports the HTTP status', async () => {
    await expect(downloadAsset(asset, { fetch: reply('no', 404), dir })).rejects.toThrow('HTTP 404');
    expect(readdirSync(dir)).toEqual([]);
  });

  it('aborts on inactivity', async () => {
    const fetch: Fetch = (_url, init) =>
      new Promise((_resolve, reject) => init?.signal?.addEventListener('abort', () => reject(init.signal?.reason)));
    await expect(downloadAsset(asset, { fetch, dir, inactivityMs: 20 })).rejects.toThrow('no data for 20 ms');
    expect(readdirSync(dir)).toEqual([]);
  });
});
