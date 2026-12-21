import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import type { Catalog, CatalogProduct } from '../data/types.ts';
import { catalog as fixture, product as fixtureProduct } from '../test/fixtures.ts';
import { DEFAULT_SITE } from '../seo/pages.ts';
import { CONTROL, MAX_CATALOG_BYTES, validateProduct, chooseDownload, DEFAULT_CATALOG_URL, ID_PATTERN, isValidId, loadCatalog, parseCatalog, RESERVED_IDS } from './catalog.ts';

const clone = <T>(value: T): T => structuredClone(value);
const char = (code: number) => String.fromCodePoint(code);

/** The fixture catalog with one product changed by `edit` (which works on a copy as plain JSON). */
function withProduct(edit: (product: Record<string, any>) => void): unknown {
  const catalog = clone(fixture) as unknown as Record<string, any>;
  edit(catalog.products[0]);
  return catalog;
}
const appimage = (product: Record<string, any>) => product.platforms['linux-x64'][0];

describe('parseCatalog', () => {
  it('accepts the fixture catalog and the empty published one', () => {
    expect(parseCatalog(clone(fixture))).toEqual(fixture);
    // The shape published today, with no product yet (public/catalog.json is generated and not in git).
    const published = { schemaVersion: 1, beta: true, generatedAt: '2026-12-11T11:25:23.562Z', products: [] };
    expect(parseCatalog(published).products).toEqual([]);
  });

  it('accepts tabs and line breaks in translated texts, and .. inside an asset name', () => {
    const value = withProduct((product) => {
      product.description.es = 'Línea uno.\r\nLínea\tdos.';
      product.platforms['linux-x64'][1].instructions.gl = 'Paso 1\nPaso 2';
      appimage(product).asset.name = 'tool..AppImage';
    });
    expect(() => parseCatalog(value)).not.toThrow();
  });

  it('accepts a script without asset but with instructions, and an asset without sha256', () => {
    const value = withProduct((product) => {
      delete appimage(product).asset.sha256;
    });
    expect(() => parseCatalog(value)).not.toThrow();
  });

  it('mirrors the id rule of the manifest schema', () => {
    const schema = JSON.parse(readFileSync('schema/galivelop-product.schema.json', 'utf8'));
    expect(ID_PATTERN.source).toBe(schema.properties.id.pattern);
    expect([...RESERVED_IDS]).toEqual(schema.properties.id.not.enum);
  });

  it.each([
    ['not an object', [], 'not a catalog of schema version 1'],
    ['another schema version', { ...clone(fixture), schemaVersion: 2 }, 'not a catalog of schema version 1'],
    ['beta missing', { ...clone(fixture), beta: undefined }, 'catalog.beta: not true'],
    ['products not a list', { ...clone(fixture), products: {} }, 'catalog.products: not a list'],
    ['generatedAt missing', { ...clone(fixture), generatedAt: undefined }, 'catalog.generatedAt: not a text'],
    ['a product not an object', { ...clone(fixture), products: ['demo'] }, 'products[0]: not an object'],
    ['an id with capitals', withProduct((p) => (p.id = 'Demo')), 'products[0].id: not a valid product id'],
    ['an id with a double hyphen', withProduct((p) => (p.id = 'a--b')), 'products[0].id: not a valid product id'],
    ['a reserved id', withProduct((p) => (p.id = 'assets')), 'products[0].id: not a valid product id'],
    ['an id with a path', withProduct((p) => (p.id = '../x')), 'products[0].id: not a valid product id'],
    ['a repo that is not owner/name', withProduct((p) => (p.repo = 'demo')), 'products[0].repo: not owner/name'],
    ['a blank name', withProduct((p) => (p.name = ' ')), 'products[0].name: not a text'],
    ['a name with an escape sequence', withProduct((p) => (p.name = `Demo${char(0x1b)}[2J`)), 'products[0].name: has control characters'],
    ['a name with DEL', withProduct((p) => (p.name = `Demo${char(0x7f)}`)), 'products[0].name: has control characters'],
    ['a C1 control', withProduct((p) => (p.license = `MIT${char(0x9b)}`)), 'products[0].license: has control characters'],
    ['a bidi override', withProduct((p) => (p.version = `1${char(0x202e)}2`)), 'products[0].version: has control characters'],
    ['an escape in a description', withProduct((p) => (p.description.gl = `a${char(0x1b)}[2Jb`)), 'products[0].description.gl: has control characters'],
    ['a newline in a name', withProduct((p) => (p.name = 'De\nmo')), 'products[0].name: has control characters'],
    ['a tab in a license', withProduct((p) => (p.license = 'MIT\tOR')), 'products[0].license: has control characters'],
    ['a carriage return in a tag', withProduct((p) => (p.tag = 'v1\r')), 'products[0].tag: has control characters'],
    ['an asset name that is .', withProduct((p) => (appimage(p).asset.name = '.')), 'asset.name: not a plain file name'],
    ['an asset name starting with -', withProduct((p) => (appimage(p).asset.name = '-rf.AppImage')), 'asset.name: not a plain file name'],
    ['a description missing a language', withProduct((p) => delete p.description.en), 'products[0].description.en: not a text'],
    ['a tag that is a number', withProduct((p) => (p.tag = 1)), 'products[0].tag: not a text'],
    ['an http icon', withProduct((p) => (p.icon = 'http://example.test/i.svg')), 'products[0].icon: not an https URL'],
    ['a javascript website', withProduct((p) => (p.website = 'javascript:alert(1)')), 'products[0].website: not an https URL'],
    ['a releaseUrl that is not a URL', withProduct((p) => (p.releaseUrl = 'releases')), 'products[0].releaseUrl: not a URL'],
    ['platforms not an object', withProduct((p) => (p.platforms = [])), 'products[0].platforms: not an object'],
    ['an unknown platform', withProduct((p) => (p.platforms['macos-arm64'] = [])), "products[0].platforms.macos-arm64: unknown platform"],
    ['downloads not a list', withProduct((p) => (p.platforms['linux-x64'] = {})), "products[0].platforms.linux-x64: not a list"],
    ['an unknown install type', withProduct((p) => (appimage(p).type = 'flatpak')), "products[0].platforms.linux-x64[0].type: unknown install type"],
    ['a package type without asset', withProduct((p) => delete appimage(p).asset), 'linux-x64[0]: a package type without asset'],
    ['a script with neither asset nor instructions', withProduct((p) => delete p.platforms['linux-x64'][1].instructions), 'linux-x64[1]: neither asset nor instructions'],
    ['instructions with a control character', withProduct((p) => (p.platforms['linux-x64'][1].instructions.en = `x${char(0)}`)), 'linux-x64[1].instructions.en: has control characters'],
    ['an asset name with a slash', withProduct((p) => (appimage(p).asset.name = 'bin/demo')), 'asset.name: not a plain file name'],
    ['an asset name with a backslash', withProduct((p) => (appimage(p).asset.name = 'bin\\demo')), 'asset.name: not a plain file name'],
    ['an asset name with ..', withProduct((p) => (appimage(p).asset.name = '..')), 'asset.name: not a plain file name'],
    ['an empty asset name', withProduct((p) => (appimage(p).asset.name = '')), 'asset.name: not a text'],
    ['an http asset URL', withProduct((p) => (appimage(p).asset.url = 'http://example.test/demo')), 'asset.url: not an https URL'],
    ['a fractional size', withProduct((p) => (appimage(p).asset.size = 1.5)), 'asset.size: not a whole number of bytes'],
    ['a negative size', withProduct((p) => (appimage(p).asset.size = -1)), 'asset.size: not a whole number of bytes'],
    ['a size as text', withProduct((p) => (appimage(p).asset.size = '10')), 'asset.size: not a whole number of bytes'],
    ['a short sha256', withProduct((p) => (appimage(p).asset.sha256 = 'ab'.repeat(31))), 'asset.sha256: not 64 lowercase hexadecimal digits'],
    ['an uppercase sha256', withProduct((p) => (appimage(p).asset.sha256 = 'AB'.repeat(32))), 'asset.sha256: not 64 lowercase hexadecimal digits'],
    ['a sha256 with a non-hex digit', withProduct((p) => (appimage(p).asset.sha256 = 'g'.repeat(64))), 'asset.sha256: not 64 lowercase hexadecimal digits'],
  ])('rejects %s', (_, value, message) => {
    expect(() => parseCatalog(value)).toThrow(message);
  });

  it('rejects a repeated id', () => {
    const value = { ...clone(fixture), products: [clone(fixtureProduct), clone(fixtureProduct)] };
    expect(() => parseCatalog(value)).toThrow("products[1].id: 'demo' is repeated");
  });
});

describe('validateProduct', () => {
  it('checks one entry with the same rules, naming the field', () => {
    expect(() => validateProduct(clone(fixtureProduct))).not.toThrow();
    expect(() => validateProduct({ ...clone(fixtureProduct), license: 'MIT\nX' })).toThrow('entry.license: has control characters');
    expect(() => validateProduct(clone(fixtureProduct), 'products[3]')).not.toThrow();
    expect(() => validateProduct({ ...clone(fixtureProduct), id: 'en' }, 'products[3]')).toThrow('products[3].id: not a valid product id');
  });
});

describe('catalog hardening', () => {
  it('the default catalog URL is the default site plus catalog.json', () => {
    expect(DEFAULT_CATALOG_URL).toBe(`${DEFAULT_SITE}catalog.json`);
  });

  it.each([0x200b, 0xfeff, 0x061c, 0x2028, 0x2029])('refuses U+%s in a text', (code) => {
    expect(() => parseCatalog(withProduct((p) => (p.name = `a${char(code)}b`)))).toThrow('has control characters');
  });

  it.each(['./demo', '../demo', 'owner/.', 'owner/..'])('refuses the repo %s', (repo) => {
    expect(() => parseCatalog(withProduct((p) => (p.repo = repo)))).toThrow('not owner/name');
  });

  it('refuses a body over the size limit', async () => {
    const big = new Response('x'.repeat(MAX_CATALOG_BYTES + 1));
    Object.defineProperty(big, 'url', { value: DEFAULT_CATALOG_URL });
    await expect(loadCatalog(DEFAULT_CATALOG_URL, () => Promise.resolve(big))).rejects.toThrow('larger than');
  });
});

describe('size and joiners', () => {
  it('refuses by content-length without reading the body', async () => {
    const response = new Response('{}', { headers: { 'content-length': String(MAX_CATALOG_BYTES + 1) } });
    Object.defineProperty(response, 'url', { value: DEFAULT_CATALOG_URL });
    await expect(loadCatalog(DEFAULT_CATALOG_URL, () => Promise.resolve(response))).rejects.toThrow('larger than');
  });

  it('keeps accepting ZWJ and ZWNJ (emoji, Persian) but refuses the zero-width space', () => {
    expect(CONTROL.test('a\u200db\u200cc')).toBe(false);
    expect(CONTROL.test('a\u200bb')).toBe(true);
  });
});

describe('isValidId', () => {
  it.each(['demo', 'a1', 'galivelop-terminal'])('accepts %s', (id) => expect(isValidId(id)).toBe(true));
  it.each(['', 'gl', 'en', 'brand', '-a', 'a-', 'a_b', 'a.b', 5])('rejects %s', (id) => expect(isValidId(id)).toBe(false));
});

describe('loadCatalog', () => {
  let folder: string | undefined;
  afterEach(() => {
    if (folder) rmSync(folder, { recursive: true, force: true });
    folder = undefined;
  });
  const file = (name: string, content: string) => {
    folder ??= mkdtempSync(join(tmpdir(), 'gvmarket-catalog-'));
    const path = join(folder, name);
    writeFileSync(path, content);
    return path;
  };
  const noFetch = () => Promise.reject(new Error('no network in this test'));
  const answer = (response: Response, url = DEFAULT_CATALOG_URL) => {
    Object.defineProperty(response, 'url', { value: url });
    return () => Promise.resolve(response);
  };

  it('reads a file', async () => {
    expect(await loadCatalog(file('c.json', JSON.stringify(fixture)), noFetch)).toEqual(fixture);
  });

  it('reads an https URL', async () => {
    const urls: string[] = [];
    const fetch = (url: string) => {
      urls.push(url);
      return answer(Response.json(fixture))();
    };
    expect(await loadCatalog(DEFAULT_CATALOG_URL, fetch)).toEqual(fixture);
    expect(urls).toEqual(['https://zeldris.github.io/galivelop-marketplace/catalog.json']);
  });

  it.each([
    ['an http URL', 'http://example.test/catalog.json', 'not a file or an https URL'],
    ['a file URL', 'file:///tmp/catalog.json', 'not a file or an https URL'],
    ['an empty source', '', 'not a file or an https URL'],
  ])('rejects %s without reading it', async (_, source, message) => {
    await expect(loadCatalog(source, noFetch)).rejects.toThrow(message);
  });

  it('fails on a missing file, not as an empty catalog', async () => {
    await expect(loadCatalog('/nonexistent/gvmarket/catalog.json', noFetch)).rejects.toThrow('cannot read the file (ENOENT)');
  });

  it('fails on an HTTP error, 404 included', async () => {
    await expect(loadCatalog(DEFAULT_CATALOG_URL, answer(new Response('', { status: 404 })))).rejects.toThrow('HTTP 404');
  });

  it('fails when a redirect goes through plain http, even if it ends on https', async () => {
    const hops: Record<string, Response> = {
      [DEFAULT_CATALOG_URL]: new Response(null, { status: 302, headers: { Location: 'http://evil.test/c.json' } }),
      'http://evil.test/c.json': new Response(null, { status: 302, headers: { Location: DEFAULT_CATALOG_URL } }),
    };
    const fetch = (url: string) => Promise.resolve(hops[url] ?? Response.json(fixture));
    await expect(loadCatalog(DEFAULT_CATALOG_URL, fetch)).rejects.toThrow('redirected to a URL that is not https');
  });

  it('fails on text that is not JSON, naming the source', async () => {
    const path = file('c.json', '<html>');
    await expect(loadCatalog(path, noFetch)).rejects.toThrow(`catalog ${path}: not valid JSON`);
  });

  it('fails on an invalid catalog, naming the source and the field', async () => {
    const path = file('c.json', JSON.stringify(withProduct((p) => (p.id = 'brand'))));
    await expect(loadCatalog(path, noFetch)).rejects.toThrow(`catalog ${path}: products[0].id: not a valid product id`);
  });
});

describe('chooseDownload', () => {
  const product = (linux?: unknown[]): CatalogProduct =>
    ({ ...clone(fixtureProduct), platforms: linux ? { 'linux-x64': linux } : {} }) as CatalogProduct;
  const [appimageDownload, scriptDownload] = (fixture as Catalog).products[0].platforms['linux-x64']!;
  const deb = { type: 'deb', asset: { name: 'demo.deb', url: 'https://example.test/demo.deb', size: 1 } };

  it('prefers the AppImage', () => {
    expect(chooseDownload(product([scriptDownload, appimageDownload]))).toEqual({ kind: 'appimage', download: appimageDownload });
  });

  it('with two scripts, takes the first one that has an asset', () => {
    const bare = { type: 'script', instructions: scriptDownload.instructions };
    expect(chooseDownload(product([bare, scriptDownload]))).toEqual({ kind: 'script', download: scriptDownload });
  });

  it('falls back to a script that has a file', () => {
    const withFile = { type: 'script', asset: { name: 'i.sh', url: 'https://example.test/i.sh', size: 1 } };
    expect(chooseDownload(product([deb, withFile]))).toEqual({ kind: 'script', download: withFile });
  });

  it('without the deb tools, a script with only instructions does not beat the instructions of the deb', () => {
    const bare = { type: 'script', instructions: scriptDownload.instructions };
    expect(chooseDownload(product([bare, deb]))).toEqual({ kind: 'debInstructions', download: deb });
    expect(chooseDownload(product([bare]))).toEqual({ kind: 'script', download: bare });
  });

  it('without the deb tools, a deb alone is only its instructions', () => {
    expect(chooseDownload(product([deb]))).toEqual({ kind: 'debInstructions', download: deb });
  });

  it('with the deb tools, prefers appimage, then deb, then script', () => {
    const tools = { debTools: true };
    expect(chooseDownload(product([scriptDownload, deb, appimageDownload]), tools)).toEqual({ kind: 'appimage', download: appimageDownload });
    expect(chooseDownload(product([scriptDownload, deb]), tools)).toEqual({ kind: 'deb', download: deb });
    expect(chooseDownload(product([scriptDownload]), tools)).toEqual({ kind: 'script', download: scriptDownload });
  });

  it('a plugin is only instructions, after every other kind', () => {
    const plugin = { type: 'plugin', instructions: { es: 'p', gl: 'p', en: 'p' } };
    expect(chooseDownload(product([plugin]))).toEqual({ kind: 'plugin', download: plugin });
    expect(chooseDownload(product([plugin, deb]))).toEqual({ kind: 'debInstructions', download: deb });
    expect(chooseDownload(product([plugin, scriptDownload]))).toEqual({ kind: 'script', download: scriptDownload });
  });

  it('is unsupported without linux-x64 downloads', () => {
    expect(chooseDownload(product())).toEqual({ kind: 'unsupported', downloads: [] });
  });
});
