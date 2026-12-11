import { describe, expect, it } from 'vitest';
import { loadCatalog } from './catalog';
import { catalog } from './test/fixtures';

const answering =
  (body: string, status = 200) =>
  async () =>
    new Response(body, { status });

describe('loadCatalog', () => {
  it('reads the catalog', async () => {
    await expect(loadCatalog('c.json', answering(JSON.stringify(catalog)))).resolves.toEqual(
      catalog,
    );
  });

  it('fails on an HTTP error, on something that is not JSON and on another shape', async () => {
    await expect(loadCatalog('c.json', answering('', 404))).rejects.toThrow('HTTP 404');
    await expect(loadCatalog('c.json', answering('<!doctype html>'))).rejects.toThrow(SyntaxError);
    await expect(
      loadCatalog('c.json', answering('{"schemaVersion":2,"products":[]}')),
    ).rejects.toThrow('unknown shape');
  });

  const product = catalog.products[0];
  const download = { type: 'script', asset: { name: 'a', url: 'https://x/a', size: 1 } };
  const withDownload = (changes: object) => ({
    ...product,
    platforms: { 'linux-x64': [{ ...download, ...changes }] },
  });

  it.each([
    ['null', null],
    ['an empty object', {}],
    ['a missing name', { ...product, name: undefined }],
    ['a description without gl', { ...product, description: { es: 'a', en: 'c' } }],
    ['an unreadable date', { ...product, publishedAt: 'soon' }],
    ['no platforms', { ...product, platforms: undefined }],
    ['downloads that are not a list', { ...product, platforms: { 'linux-x64': {} } }],
    ['a null download', { ...product, platforms: { 'windows-x64': [null] } }],
    ['an unknown type', withDownload({ type: 'msi' })],
    ['instructions without en', withDownload({ instructions: { es: 'a', gl: 'b' } })],
    ['a null asset', withDownload({ asset: null })],
    ['an asset without url', withDownload({ asset: { name: 'a', size: 1 } })],
    ['an asset without size', withDownload({ asset: { name: 'a', url: 'u' } })],
    ['a sha256 that is not text', withDownload({ asset: { ...download.asset, sha256: 1 } })],
  ])('fails on a product with %s', async (_, bad) => {
    const body = JSON.stringify({ ...catalog, products: [product, bad] });
    await expect(loadCatalog('c.json', answering(body))).rejects.toThrow('unknown shape');
  });
});
