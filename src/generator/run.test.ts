import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { fakeGitHub, manifest, release, REPO, text, type FakeRepo } from './fake-github.ts';
import { run } from './run.ts';

const good: FakeRepo = { releases: [release('v1.0.0')], manifest: manifest() };
const published = 'https://example.com/catalog.json';
const repoUrl = `https://api.github.com/repos/${REPO}`;

let dir: string;
const path = (name: string) => join(dir, name);
beforeEach(() => {
  dir = mkdtempSync(join(tmpdir(), 'catalog-'));
  writeFileSync(path('products.json'), JSON.stringify({ repos: [REPO] }));
});
afterEach(() => rmSync(dir, { recursive: true, force: true }));

async function cli({
  previous = undefined as string | undefined,
  repo = good,
  env = {} as Record<string, string>,
  routes = {} as Record<string, () => Response>,
  smoke = false,
} = {}) {
  const lines: string[] = [];
  const { fetch, calls } = fakeGitHub({ [REPO]: repo }, routes);
  const argv = ['--products', path('products.json'), '--out', path('public/catalog.json')];
  if (previous !== undefined) argv.push('--previous', previous);
  if (smoke) argv.push('--smoke');
  const code = await run(argv, { fetch, env, log: (line) => lines.push(line), now: new Date() });
  const out = path('public/catalog.json');
  const catalog = existsSync(out) ? JSON.parse(readFileSync(out, 'utf8')) : undefined;
  return { code, catalog, output: lines.join('\n'), lines, calls };
}

const thrown = (message: string) => (): Response => {
  throw new Error(message);
};

describe('command line', () => {
  it('writes the catalog and ends with a summary', async () => {
    const { code, catalog, lines } = await cli();
    expect(code).toBe(0);
    expect(catalog.products).toHaveLength(1);
    expect(lines.at(-1)).toContain('1 products from 1 repositories, 0 warnings, 0 notices');
  });

  it.each([
    ['against the schema', '{"repos":["nope"]}', 'invalid '],
    ['not JSON', '{', 'JSON'],
  ])('fails on a product list %s', async (_, content, reason) => {
    writeFileSync(path('products.json'), content);
    const { code, catalog, output } = await cli();
    expect(code).toBe(1);
    expect(catalog).toBeUndefined();
    expect(output).toContain('::error::');
    expect(output).toContain(reason);
  });

  it('prints notices and warnings as escaped workflow commands', async () => {
    const notice = await cli({ repo: { releases: good.releases } });
    expect(notice.lines[0]).toMatch(/^::notice::owner\/product: no galivelop-product/);
    const warning = await cli({ routes: { [repoUrl]: thrown('50%\r\nmore') } });
    expect(warning.lines[0]).toBe('::warning::owner/product: 50%25%0D%0Amore. Not listed.');
    expect(warning.lines.at(-1)).toContain('1 warnings, 0 notices');
  });

  it('sends the token only to api.github.com and never prints it', async () => {
    const fake = ['not', 'a', 'real', 'value'].join('-');
    const releases = [release('v1.0.0', {}, ['product-1.AppImage', 'SHA256SUMS'])];
    const sums = releases[0].assets[1].browser_download_url;
    const { calls } = await cli({
      previous: published,
      repo: { releases, manifest: manifest() },
      env: { GITHUB_TOKEN: `${fake}\n` },
      routes: { [sums]: () => new Response('') },
    });
    const authorized = calls.filter((call) => call.headers.Authorization);
    expect(authorized.map((call) => call.headers.Authorization)).toContain(`Bearer ${fake}`);
    expect(authorized.every((call) => call.url.startsWith('https://api.github.com/'))).toBe(true);
    expect(calls.filter((call) => !call.headers.Authorization).map((call) => call.url)).toEqual([published, sums]);

    const failed = await cli({
      env: { GITHUB_TOKEN: fake },
      routes: { [repoUrl]: thrown(`bad header Bearer ${fake}`) },
    });
    expect(failed.output).toContain('bad header Bearer ***');
    expect(failed.output).not.toContain(fake);
  });
});

describe('--smoke', () => {
  it.each([
    ['a listed product', good],
    ['a repository without a manifest', { releases: good.releases }],
    ['a broken manifest', { releases: good.releases, manifest: '{' }],
    ['a private repository', { private: true }],
  ])('passes with %s: GitHub could be read', async (_, repo) => {
    expect((await cli({ repo, smoke: true })).code).toBe(0);
  });

  it.each([
    ['the request fails', { [repoUrl]: thrown('fetch failed') }, 'fetch failed'],
    ['the quota is spent', { [repoUrl]: () => new Response('', { status: 429 }) }, 'HTTP 429'],
    ['the answer has another shape', { [repoUrl]: () => Response.json({}) }, 'unexpected response'],
    ['the repository does not exist', { [repoUrl]: () => new Response('', { status: 404 }) }, 'repository not found'],
  ])('fails when %s', async (_, routes, reason) => {
    const { code, output } = await cli({ routes, smoke: true });
    expect(code).toBe(1);
    expect(output).toContain(reason);
    expect(output).toContain('::error::smoke test: 1 of 1 repositories could not be read from GitHub');
  });
});

describe('previous catalog', () => {
  const broken: FakeRepo = { releases: good.releases, manifest: '{' };

  /** A real catalog, written by a first run. */
  async function first() {
    const { catalog } = await cli();
    rmSync(path('public'), { recursive: true });
    return catalog;
  }

  it('keeps entries from a file', async () => {
    const catalog = await first();
    writeFileSync(path('previous.json'), JSON.stringify(catalog));
    const second = await cli({ previous: path('previous.json'), repo: broken });
    expect(second.catalog.products).toEqual(catalog.products);
  });

  it('keeps entries from an https URL', async () => {
    const catalog = await first();
    const second = await cli({ previous: published, repo: broken, routes: { [published]: () => Response.json(catalog) } });
    expect(second.catalog.products).toEqual(catalog.products);
  });

  it.each([
    ['a missing file', () => path('none.json')],
    ['a URL that answers 404', () => published],
  ])('is empty with %s', async (_, source) => {
    const { code, catalog } = await cli({ previous: source() });
    expect(code).toBe(0);
    expect(catalog.products).toHaveLength(1);
  });

  it.each([
    ['is not JSON', '<html>', 'not valid JSON'],
    ['is not a catalog', '{"products":[]}', 'not a catalog'],
    ['has another schema version', '{"schemaVersion":2,"products":[]}', 'not a catalog'],
    ['has a broken entry', '{"schemaVersion":1,"products":[{"repo":"a/b"}]}', 'not a catalog'],
  ])('stops the build when it %s', async (_, content, reason) => {
    writeFileSync(path('previous.json'), content);
    const { code, catalog, output } = await cli({ previous: path('previous.json') });
    expect(code).toBe(1);
    expect(catalog).toBeUndefined();
    expect(output).toContain(reason);
  });

  it.each([
    ['the server fails', () => published, 'HTTP 503'],
    ['the file cannot be read', () => dir, 'EISDIR'],
    ['the URL is not https', () => 'http://example.com/catalog.json', 'not a file or an https URL'],
    ['the source is empty', () => '', 'not a file or an https URL'],
  ])('stops the build when %s', async (_, source, reason) => {
    const { code, catalog, output } = await cli({
      previous: source(),
      routes: { [published]: () => new Response('', { status: 503 }) },
    });
    expect(code).toBe(1);
    expect(catalog).toBeUndefined();
    expect(output).toContain(reason);
  });
});

describe('nothing to fall back on', () => {
  const answer = (status: number, headers: Record<string, string> = {}) => () => new Response('', { status, headers });
  const manifestUrl = `${repoUrl}/contents/galivelop-product.json?ref=v1.0.0`;
  const withSums: FakeRepo = {
    releases: [release('v1.0.0', {}, ['product-1.AppImage', 'SHA256SUMS'])],
    manifest: manifest(),
  };
  const sumsUrl = withSums.releases![0].assets[1].browser_download_url;
  const cutOff = () => new Response(new ReadableStream({ start: (stream) => stream.error(new TypeError('terminated')) }));
  const emptyCatalog = (repos: string[] = []) =>
    Response.json({
      schemaVersion: 1,
      products: repos.map((repo) => ({
        ...Object.fromEntries(
          ['id', 'name', 'license', 'version', 'tag', 'publishedAt'].map((key) => [key, 'x']),
        ),
        // Valid URLs: the generator keeps a previous entry only if gvmarket would accept it.
        ...Object.fromEntries(['icon', 'website', 'releaseUrl'].map((key) => [key, `https://example.com/${key}`])),
        repo,
        description: text,
        platforms: {},
      })),
    });

  it.each([
    ['the request fails', repoUrl, thrown('fetch failed')],
    ['the quota is spent', `${repoUrl}/releases?per_page=100&page=1`, answer(429)],
    ['the rate limit answers 403', repoUrl, answer(403, { 'x-ratelimit-remaining': '0' })],
    ['a secondary rate limit answers 403', repoUrl, answer(403, { 'retry-after': '60' })],
    ['the manifest answers 503', manifestUrl, answer(503)],
    ['the manifest is cut off', manifestUrl, cutOff],
    ['SHA256SUMS answers 502', sumsUrl, answer(502)],
    ['SHA256SUMS cannot be fetched', sumsUrl, thrown('fetch failed')],
  ])('stops the build when %s', async (_, url, route) => {
    const { code, catalog, output } = await cli({ previous: published, repo: withSums, routes: { [url]: route } });
    expect(code).toBe(1);
    expect(catalog).toBeUndefined();
    expect(output).toContain('::error::no previous catalog entry for any repository of the list');
  });

  it.each([
    ['is a missing file', () => path('none.json'), {}],
    ['has no products', () => published, { [published]: () => emptyCatalog() }],
    ['only has repositories no longer listed', () => published, { [published]: () => emptyCatalog(['old/gone']) }],
  ] as [string, () => string, Record<string, () => Response>][])(
    'stops the build when the previous catalog %s',
    async (_, source, routes) => {
      const { code, catalog } = await cli({ previous: source(), routes: { ...routes, [repoUrl]: answer(503) } });
      expect(code).toBe(1);
      expect(catalog).toBeUndefined();
    },
  );

  it('publishes with the previous entry when GitHub fails temporarily', async () => {
    const { code, catalog } = await cli({
      previous: published,
      routes: { [published]: () => emptyCatalog([REPO.toUpperCase()]), [repoUrl]: answer(503) },
    });
    expect(code).toBe(0);
    expect(catalog.products.map((product: { name: string }) => product.name)).toEqual(['x']);
  });

  it.each([
    ['the repository answers 403', repoUrl, answer(403)],
    ['the repository has another shape', repoUrl, () => Response.json({})],
    ['the manifest answers 403', manifestUrl, answer(403)],
    ['SHA256SUMS answers 403', sumsUrl, answer(403)],
    ['SHA256SUMS answers 404', sumsUrl, answer(404)],
  ])('publishes without the product when %s every time', async (_, url, route) => {
    const { code, catalog } = await cli({ previous: published, repo: withSums, routes: { [url]: route } });
    expect(code).toBe(0);
    expect(catalog.products).toEqual([]);
  });

  it.each([
    ['without a release', {}],
    ['without a manifest', { releases: good.releases }],
    ['not found', undefined],
  ] as [string, FakeRepo | undefined][])('allows a first publication of a repository %s', async (_, repo) => {
    const routes: Record<string, () => Response> = repo ? {} : { [repoUrl]: answer(404) };
    const { code, catalog } = await cli({ previous: published, repo: repo ?? good, routes });
    expect(code).toBe(0);
    expect(catalog.products).toEqual([]);
  });
});
