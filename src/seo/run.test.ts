import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { catalog } from '../test/fixtures.ts';
import { run } from './run.ts';

let dir: string;
const path = (name: string) => join(dir, name);
beforeEach(() => {
  dir = mkdtempSync(join(tmpdir(), 'seo-'));
  writeFileSync(
    path('index.html'),
    '<html lang="es"><head><title>x</title></head><body><div id="root"></div></body></html>',
  );
});
afterEach(() => rmSync(dir, { recursive: true, force: true }));

describe('run', () => {
  it('writes the product pages of the built catalog for the given site', async () => {
    writeFileSync(path('catalog.json'), JSON.stringify(catalog));
    await run(dir, { SITE_URL: 'https://example.test' });
    expect(readFileSync(path('en/demo/index.html'), 'utf8')).toContain(
      'href="https://example.test/en/demo/"',
    );
    expect(existsSync(path('sitemap.xml'))).toBe(true);
  });

  it('writes no product pages without a catalog', async () => {
    expect(await run(dir, {})).toContain('with 0 products');
    expect(existsSync(path('gl/index.html'))).toBe(true);
    expect(existsSync(path('demo'))).toBe(false);
  });

  it.each([
    ['{', 'JSON'],
    ['{"schemaVersion":2,"products":[]}', 'unknown shape'],
  ])('fails on the catalog %s and writes nothing', async (content, reason) => {
    writeFileSync(path('catalog.json'), content);
    await expect(run(dir, {})).rejects.toThrow(reason);
    expect(existsSync(path('sitemap.xml'))).toBe(false);
  });
});
