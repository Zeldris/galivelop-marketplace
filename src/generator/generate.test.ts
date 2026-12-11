import { describe, expect, it } from 'vitest';
import type { CatalogProduct } from '../data/types.ts';
import { downloadUrl, fakeGitHub, manifest, release, REPO, text, type FakeRepo } from './fake-github.ts';
import { generateCatalog } from './generate.ts';
import { createGitHub } from './github.ts';

const old: CatalogProduct = {
  repo: REPO,
  id: 'product',
  name: 'Old product',
  description: text,
  icon: 'https://example.com/icon.png',
  license: 'MIT',
  website: 'https://example.com/product',
  version: '0.9.0',
  tag: 'v0.9.0',
  publishedAt: '2025-01-01T00:00:00Z',
  releaseUrl: 'https://example.com/release',
  platforms: {},
};

const good: FakeRepo = { releases: [release('v1.0.0')], manifest: manifest() };

async function generate(
  repos: Record<string, FakeRepo>,
  { previous = [] as CatalogProduct[], list = Object.keys(repos), routes = {} as Record<string, () => Response> } = {},
) {
  const warnings: string[] = [];
  const notices: string[] = [];
  const { fetch, calls } = fakeGitHub(repos, routes);
  const catalog = await generateCatalog({
    repos: list,
    previous,
    github: createGitHub(fetch),
    now: new Date('2026-12-11T10:00:00Z'),
    warn: (message) => warnings.push(message),
    notice: (message) => notices.push(message),
  });
  return { catalog, products: catalog.products, warnings: warnings.join('\n'), notices: notices.join('\n'), calls };
}

const one = (repo: FakeRepo, options: Parameters<typeof generate>[1] = {}) => generate({ [REPO]: repo }, options);

const api = `https://api.github.com/repos/${REPO}`;
const releasesUrl = `${api}/releases?per_page=100&page=1`;

describe('catalog entry', () => {
  it('resolves the manifest and the release', async () => {
    const { catalog, calls, warnings, notices } = await one(good);
    expect(catalog).toEqual({
      schemaVersion: 1,
      beta: true,
      generatedAt: '2026-12-11T10:00:00.000Z',
      products: [
        {
          repo: REPO,
          id: 'product',
          name: 'Product',
          description: text,
          icon: `https://raw.githubusercontent.com/${REPO}/v1.0.0/docs/icon.png`,
          license: 'MIT',
          website: 'https://example.com/product',
          version: '1.0.0',
          tag: 'v1.0.0',
          publishedAt: '2026-01-01T00:00:00Z',
          releaseUrl: `https://github.com/${REPO}/releases/tag/v1.0.0`,
          platforms: {
            'linux-x64': [
              {
                type: 'appimage',
                asset: { name: 'product-1.AppImage', url: downloadUrl('v1.0.0', 'product-1.AppImage'), size: 10 },
              },
            ],
          },
        },
      ],
    });
    expect(calls.map((call) => call.url)).toContain(`${api}/contents/galivelop-product.json?ref=v1.0.0`);
    expect(warnings + notices).toBe('');
  });

  it('encodes each segment of the icon URL', async () => {
    const { products } = await one({ ...good, manifest: manifest({ icon: 'my icons/logo #1?.png' }) });
    expect(products[0].icon).toBe(`https://raw.githubusercontent.com/${REPO}/v1.0.0/my%20icons/logo%20%231%3F.png`);
  });

  it('keeps type and instructions of a download without asset', async () => {
    const platforms = { 'windows-x64': [{ type: 'plugin', instructions: text }] };
    const { products } = await one({ ...good, manifest: manifest({ platforms }) });
    expect(products[0].platforms).toEqual(platforms);
  });

  it('follows the order of the list', async () => {
    const { products } = await generate(
      { 'a/one': { ...good, manifest: manifest({ id: 'one' }) }, 'a/two': { ...good, manifest: manifest({ id: 'two' }) } },
      { list: ['a/two', 'a/one'] },
    );
    expect(products.map((product) => product.id)).toEqual(['two', 'one']);
  });

  it('lists only the first of two products with the same id', async () => {
    const { products, warnings } = await generate({ 'a/one': good, 'a/two': good });
    expect(products.map((product) => product.repo)).toEqual(['a/one']);
    expect(warnings).toContain("a/two: id 'product' is already used by a/one");
  });
});

describe('repository', () => {
  it.each([
    ['private', { [REPO]: { ...good, private: true } }, 'private repository'],
    ['missing', {}, 'repository not found'],
  ] as [string, Record<string, FakeRepo>, string][])(
    'never lists a %s one and drops its previous entry',
    async (_, repos, reason) => {
      const { products, warnings } = await generate(repos, { list: [REPO], previous: [old] });
      expect(products).toEqual([]);
      expect(warnings).toContain(reason);
    },
  );
});

describe('stable release', () => {
  const versionOf = async (releases: FakeRepo['releases']) => (await one({ ...good, releases })).products[0]?.version;

  it.each(['v1.0.1b', 'v2.0.0b', '2.0.0-rc.1', 'v2.0.0a1', '2.0.0-alpha', 'v2.0.0-beta.2', '2.0.0rc1'])(
    'ignores the tag %s',
    async (tag) => {
      expect(await versionOf([release(tag), release('v1.0.0')])).toBe('1.0.0');
    },
  );

  it('ignores drafts and prereleases', async () => {
    const releases = [release('v3.0.0', { draft: true }), release('v2.0.0', { prerelease: true }), release('v1.0.0')];
    expect(await versionOf(releases)).toBe('1.0.0');
  });

  it('picks the highest version, not the latest date', async () => {
    const later = { published_at: '2026-06-01T00:00:00Z' };
    expect(await versionOf([release('v1.9.0', later), release('v1.10.0'), release('v1.2.0', later)])).toBe('1.10.0');
  });

  it('falls back to the publication date for non-numeric tags', async () => {
    const releases = [release('first'), release('second', { published_at: '2026-06-01T00:00:00Z' })];
    expect(await versionOf(releases)).toBe('second');
  });

  it('reads every page of releases', async () => {
    const releases = [...Array.from({ length: 100 }, (_, i) => release(`v1.0.${i}`)), release('v2.0.0')];
    expect(await versionOf(releases)).toBe('2.0.0');
  });

  it('does not list a repository without one, with only a notice', async () => {
    const { products, warnings, notices } = await one({ ...good, releases: [release('v1.0.0b')] });
    expect(products).toEqual([]);
    expect(warnings).toBe('');
    expect(notices).toContain('no stable release');
  });

  it('drops the previous entry with a warning', async () => {
    const { products, warnings } = await one({ ...good, releases: [] }, { previous: [old] });
    expect(products).toEqual([]);
    expect(warnings).toContain('Previous entry removed');
  });
});

describe('manifest', () => {
  const noManifest: FakeRepo = { releases: good.releases };

  it('missing without previous entry: not listed, notice', async () => {
    const { products, warnings, notices } = await one(noManifest);
    expect(products).toEqual([]);
    expect(warnings).toBe('');
    expect(notices).toContain('no galivelop-product.json at v1.0.0');
  });

  it.each([
    ['missing', noManifest, 'no galivelop-product.json at v1.0.0'],
    ['not JSON', { ...good, manifest: '{' }, 'is not valid JSON'],
    ['against the schema', { ...good, manifest: manifest({ license: '' }) }, 'invalid galivelop-product.json: /license'],
  ] as [string, FakeRepo, string][])('%s with previous entry: kept, warning', async (_, repo, reason) => {
    const { products, warnings } = await one(repo, { previous: [old] });
    expect(products).toEqual([old]);
    expect(warnings).toContain(reason);
  });

  it('invalid without previous entry: not listed, warning', async () => {
    const { products, warnings } = await one({ ...good, manifest: '{' });
    expect(products).toEqual([]);
    expect(warnings).toContain('is not valid JSON. Not listed');
  });
});

describe('entries the client would refuse', () => {
  // The schema only asks for a non-blank name; gvmarket refuses control characters there, and with them the catalog.
  const escape = { ...good, manifest: manifest({ name: `Bad${String.fromCodePoint(0x1b)}[2J` }) };
  const refused = 'gvmarket would refuse the entry: entry.name: has control characters';

  it('are not listed without a previous entry', async () => {
    const { products, warnings } = await one(escape);
    expect(products).toEqual([]);
    expect(warnings).toContain(`${refused}. Not listed.`);
  });

  it('keep a previous entry that passes', async () => {
    const { products, warnings } = await one(escape, { previous: [old] });
    expect(products).toEqual([old]);
    expect(warnings).toContain(`${refused}. Keeping the previous entry.`);
  });

  it('drop a previous entry that fails too, whatever made the new one fail', async () => {
    const bad = { ...old, website: 'http://example.com/product' };
    const { products, warnings } = await one({ ...good, manifest: '{' }, { previous: [bad] });
    expect(products).toEqual([]);
    expect(warnings).toContain('Not listed: the previous entry fails too (entry.website: not an https URL).');
  });
});

describe('assets', () => {
  const withAssets = (pattern: string, names: string[]) => ({
    releases: [release('v1.0.0', {}, names)],
    manifest: manifest({ platforms: { 'linux-x64': [{ type: 'appimage', asset: pattern }] } }),
  });

  it.each([
    ['app_*_x86_64.AppImage', 'app_1.0_x86_64.AppImage'],
    ['app.AppImage', 'app.AppImage'],
    ['*-linux-*', 'app-linux-x64'],
  ])('%s matches %s', async (pattern, name) => {
    const { products } = await one(withAssets(pattern, [name, 'other.txt']));
    expect(products[0].platforms['linux-x64']?.[0].asset?.name).toBe(name);
  });

  it.each([
    ['no asset', 'app-*.AppImage', ['app.deb']],
    ['another case', 'app-*.AppImage', ['App-1.AppImage']],
    ['only part of the name', 'app-*.AppImage', ['app-1.AppImage.sig']],
    ['overlapping ends', 'ab*bc', ['abc']],
    ['several assets', 'app-*', ['app-1', 'app-2']],
    ['a dot taken as wildcard', 'app.bin', ['appxbin']],
  ])('keeps the previous entry on %s', async (_, pattern, names) => {
    const { products, warnings } = await one(withAssets(pattern, names), { previous: [old] });
    expect(products).toEqual([old]);
    expect(warnings).toContain('must match exactly one release asset');
  });
});

describe('SHA256SUMS', () => {
  const hash = 'AB'.repeat(32);
  const url = downloadUrl('v1.0.0', 'SHA256SUMS');
  const repo = { ...good, releases: [release('v1.0.0', {}, ['product-1.AppImage', 'SHA256SUMS'])] };
  const sha256 = async (body: string) => {
    const { products } = await one(repo, { routes: { [url]: () => new Response(body) } });
    return products[0].platforms['linux-x64']?.[0].asset?.sha256;
  };

  it.each([
    ['text mode', `${hash}  product-1.AppImage\n`],
    ['binary mode and CRLF', `${'0'.repeat(64)}  other\r\n${hash} *product-1.AppImage\r\n`],
  ])('gives the lowercase hash (%s)', async (_, body) => {
    expect(await sha256(body)).toBe(hash.toLowerCase());
  });

  it('omits the hash of a file that is not in it', async () => {
    expect(await sha256(`${hash}  another-file\n`)).toBeUndefined();
  });

  it('keeps the previous entry when it cannot be downloaded', async () => {
    const routes = { [url]: () => new Response('', { status: 500 }) };
    const { products, warnings } = await one(repo, { previous: [old], routes });
    expect(products).toEqual([old]);
    expect(warnings).toContain('SHA256SUMS: HTTP 500');
  });
});

describe('errors of one repository', () => {
  const fail = (): Response => {
    throw new TypeError('fetch failed');
  };

  it.each([
    ['network', api, fail, 'fetch failed'],
    ['rate limit', api, () => new Response('', { status: 403, headers: { 'x-ratelimit-remaining': '0' } }), 'rate limit'],
    ['server error', releasesUrl, () => new Response('', { status: 502 }), 'releases: HTTP 502'],
    ['body that is not JSON', releasesUrl, () => new Response('<html>'), 'JSON'],
    ['unexpected body', releasesUrl, () => Response.json({}), 'releases: unexpected response'],
  ] as [string, string, () => Response, string][])(
    '%s: keeps the previous entry and goes on',
    async (_, url, response, reason) => {
      const other = { ...good, manifest: manifest({ id: 'other' }) };
      const { products, warnings } = await generate(
        { [REPO]: good, 'a/other': other },
        { previous: [old], routes: { [url]: response } },
      );
      expect(products[0]).toEqual(old);
      expect(products[1].id).toBe('other');
      expect(warnings).toContain(reason);
    },
  );
});
