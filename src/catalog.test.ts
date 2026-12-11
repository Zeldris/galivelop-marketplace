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
});
