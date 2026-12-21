// The catalog as the client sees it: foreign data, checked field by field before anything uses it.
// Stricter than src/generator/previous.ts, which only has to keep the published entries.
import { readFile } from 'node:fs/promises';
import {
  INSTALL_TYPES,
  LANGUAGES,
  PACKAGE_TYPES,
  PLATFORMS,
  type Catalog,
  type CatalogDownload,
  type CatalogProduct,
  type Platform,
} from '../data/types.ts';
import type { Fetch } from '../generator/github.ts';
import { httpsGet } from './https.ts';

const TIMEOUT_MS = 30_000;

// Written out, not derived from DEFAULT_SITE (src/seo/pages.ts): importing it would drag the site's SEO and i18n
// code into the client executable. catalog.test.ts checks that both stay the same address.
export const DEFAULT_CATALOG_URL = 'https://zeldris.github.io/galivelop-marketplace/catalog.json';

/** Mirror of the `id` rule of schema/galivelop-product.schema.json (src/client/catalog.test.ts compares them). */
export const ID_PATTERN = /^[a-z0-9]+(-[a-z0-9]+)*$/;
export const RESERVED_IDS = ['gl', 'en', 'assets', 'brand'] as const;

export const isValidId = (id: unknown): id is string =>
  typeof id === 'string' && ID_PATTERN.test(id) && !(RESERVED_IDS as readonly string[]).includes(id);

/** C0, DEL, C1, zero-width space (not the joiners U+200C/U+200D, which emoji and some scripts need), BOM, line and paragraph separators and the bidirectional marks and overrides, which could disguise what the terminal shows. */
export const CONTROL = /[\u0000-\u001f\u007f-\u009f\u061c\u200b\u200e\u200f\u2028\u2029\u202a-\u202e\u2066-\u2069\ufeff]/;
const SHA256 = /^[0-9a-f]{64}$/;
const REPO = /^[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+$/;
const isPlainRepo = (repo: string) => REPO.test(repo) && !repo.split('/').some((part) => part === '.' || part === '..');
/** Largest catalog the client reads: far above a real one, so a hostile server cannot fill the memory (the body is read in chunks and cut at the cap). */
export const MAX_CATALOG_BYTES = 5 * 1024 * 1024;

/** Reads the catalog from a file or an https URL and validates it; throws with the reason otherwise. */
export async function loadCatalog(source: string, fetch: Fetch): Promise<Catalog> {
  const text = await read(source, fetch);
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    throw new Error(`catalog ${source}: not valid JSON`);
  }
  try {
    return parseCatalog(value);
  } catch (error) {
    throw new Error(`catalog ${source}: ${(error as Error).message}`);
  }
}

async function read(source: string, fetch: Fetch): Promise<string> {
  if (source.startsWith('https://')) {
    let response: Response;
    try {
      response = await httpsGet(source, { fetch, signal: AbortSignal.timeout(TIMEOUT_MS) });
    } catch (error) {
      throw new Error(`catalog ${(error as Error).message}`);
    }
    if (!response.ok) throw new Error(`catalog ${source}: HTTP ${response.status}`);
    const tooBig = () => new Error(`catalog ${source}: larger than ${MAX_CATALOG_BYTES} bytes`);
    if (Number(response.headers.get('content-length')) > MAX_CATALOG_BYTES) throw tooBig();
    const chunks: Uint8Array[] = [];
    let total = 0;
    for await (const chunk of response.body ?? []) {
      total += chunk.byteLength;
      if (total > MAX_CATALOG_BYTES) {
        await response.body?.cancel().catch(() => undefined);
        throw tooBig();
      }
      chunks.push(chunk);
    }
    return Buffer.concat(chunks).toString('utf8');
  }
  if (!source || source.includes('://')) throw new Error(`catalog '${source}': not a file or an https URL`);
  try {
    return await readFile(source, 'utf8');
  } catch (error) {
    throw new Error(`catalog ${source}: cannot read the file (${(error as NodeJS.ErrnoException).code ?? 'error'})`);
  }
}

const isObject = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value);

function fail(where: string, problem: string): never {
  throw new Error(`${where}: ${problem}`);
}

/**
 * A non-blank string without control characters. Translated texts (`paragraphs`) may carry tabs and line breaks:
 * the schema allows them there and refusing them would refuse the whole catalog.
 */
function text(value: unknown, where: string, paragraphs = false): string {
  if (typeof value !== 'string' || !/\S/.test(value)) fail(where, 'not a text');
  if (CONTROL.test(paragraphs ? value.replace(/[\t\n\r]/g, '') : value)) fail(where, 'has control characters');
  return value;
}

function https(value: unknown, where: string): string {
  const url = text(value, where);
  let parsed: URL;
  try {
    parsed = new URL(url);
  } catch {
    fail(where, 'not a URL');
  }
  if (parsed.protocol !== 'https:') fail(where, 'not an https URL');
  return url;
}

function localized(value: unknown, where: string): void {
  if (!isObject(value)) fail(where, 'not a text in es, gl and en');
  for (const language of LANGUAGES) text(value[language], `${where}.${language}`, true);
}

function download(value: unknown, where: string): void {
  if (!isObject(value)) fail(where, 'not an object');
  if (!(INSTALL_TYPES as readonly unknown[]).includes(value.type)) fail(`${where}.type`, 'unknown install type');
  if (value.instructions !== undefined) localized(value.instructions, `${where}.instructions`);
  if (value.asset === undefined) {
    if ((PACKAGE_TYPES as readonly unknown[]).includes(value.type)) fail(where, 'a package type without asset');
    if (value.instructions === undefined) fail(where, 'neither asset nor instructions');
    return;
  }
  const asset = value.asset;
  if (!isObject(asset)) fail(`${where}.asset`, 'not an object');
  const name = text(asset.name, `${where}.asset.name`);
  if (name === '.' || name === '..' || /[/\\]/.test(name) || name.startsWith('-')) fail(`${where}.asset.name`, 'not a plain file name');
  https(asset.url, `${where}.asset.url`);
  if (!Number.isSafeInteger(asset.size) || (asset.size as number) < 0) fail(`${where}.asset.size`, 'not a whole number of bytes');
  if (asset.sha256 !== undefined && (typeof asset.sha256 !== 'string' || !SHA256.test(asset.sha256))) {
    fail(`${where}.asset.sha256`, 'not 64 lowercase hexadecimal digits');
  }
}

/**
 * Throws with the first problem of one catalog entry. The generator runs it too (src/generator/generate.ts), so it
 * never publishes an entry that would make the client refuse the whole catalog.
 */
export function validateProduct(value: unknown, where = 'entry'): asserts value is CatalogProduct {
  if (!isObject(value)) fail(where, 'not an object');
  if (!isValidId(value.id)) fail(`${where}.id`, 'not a valid product id');
  if (!isPlainRepo(text(value.repo, `${where}.repo`))) fail(`${where}.repo`, 'not owner/name');
  for (const key of ['name', 'license', 'version', 'tag', 'publishedAt']) text(value[key], `${where}.${key}`);
  localized(value.description, `${where}.description`);
  for (const key of ['icon', 'website', 'releaseUrl']) https(value[key], `${where}.${key}`);
  const { platforms } = value;
  if (!isObject(platforms)) fail(`${where}.platforms`, 'not an object');
  for (const [platform, downloads] of Object.entries(platforms)) {
    if (!(PLATFORMS as readonly string[]).includes(platform)) fail(`${where}.platforms.${platform}`, 'unknown platform');
    if (!Array.isArray(downloads)) fail(`${where}.platforms.${platform}`, 'not a list');
    downloads.forEach((item, index) => download(item, `${where}.platforms.${platform}[${index}]`));
  }
}

/** Validates a parsed catalog; throws with the first problem and where it is. */
export function parseCatalog(value: unknown): Catalog {
  if (!isObject(value) || value.schemaVersion !== 1) fail('catalog', 'not a catalog of schema version 1');
  if (value.beta !== true) fail('catalog.beta', 'not true');
  text(value.generatedAt, 'catalog.generatedAt');
  if (!Array.isArray(value.products)) fail('catalog.products', 'not a list');
  const seen = new Set<string>();
  value.products.forEach((item, index) => {
    const where = `products[${index}]`;
    validateProduct(item, where);
    const { id } = item as CatalogProduct;
    if (seen.has(id)) fail(`${where}.id`, `'${id}' is repeated`);
    seen.add(id);
  });
  return value as unknown as Catalog;
}

type WithAsset = CatalogDownload & { asset: NonNullable<CatalogDownload['asset']> };

/**
 * The download the client uses on linux-x64 (decision 36): an AppImage, else a deb when the system can install it,
 * else a script; then the instructions of a deb the system cannot install (`debInstructions`, decision 34) or of a
 * plugin (decision 35); else nothing it knows. On Windows (decision 38): an NSIS installer, else a plugin's instructions.
 */
export type Choice =
  | { kind: 'appimage'; download: WithAsset }
  | { kind: 'deb'; download: WithAsset }
  | { kind: 'nsis'; download: WithAsset }
  | { kind: 'script'; download: CatalogDownload }
  | { kind: 'debInstructions'; download: CatalogDownload }
  | { kind: 'plugin'; download: CatalogDownload }
  | { kind: 'unsupported'; downloads: CatalogDownload[] };

export interface ChooseOptions {
  /** Where the client runs; `linux-x64` by default. */
  platform?: Platform;
  /** apt, dpkg-deb and a way to run as root (pkexec or sudo) are on this system. */
  debTools?: boolean;
}

export function chooseDownload(product: CatalogProduct, options: ChooseOptions = {}): Choice {
  if (options.platform === 'windows-x64') {
    // Decision 38: on Windows an NSIS installer with a file, else the instructions of a plugin, else nothing it knows.
    const downloads = product.platforms['windows-x64'] ?? [];
    const nsis = downloads.find((item) => item.type === 'nsis' && item.asset);
    if (nsis?.asset) return { kind: 'nsis', download: { ...nsis, asset: nsis.asset } };
    // A script is not run on Windows (it needs bash): its instructions are shown as for any unsupported product.
    const plugin = downloads.find((item) => item.type === 'plugin');
    if (plugin) return { kind: 'plugin', download: plugin };
    return { kind: 'unsupported', downloads };
  }
  const downloads = product.platforms['linux-x64'] ?? [];
  const appimage = downloads.find((item) => item.type === 'appimage' && item.asset);
  if (appimage?.asset) return { kind: 'appimage', download: { ...appimage, asset: appimage.asset } };
  const deb = downloads.find((item) => item.type === 'deb' && item.asset);
  if (deb?.asset && options.debTools) return { kind: 'deb', download: { ...deb, asset: deb.asset } };
  // A foreign catalog may list several scripts: the first one that has an asset, else the first.
  const script = downloads.find((item) => item.type === 'script' && item.asset);
  if (script) return { kind: 'script', download: script };
  // Only instructions on both sides: the deb's instructions are the ones for this system (decision 34), before a script's.
  if (deb) return { kind: 'debInstructions', download: deb };
  const bareScript = downloads.find((item) => item.type === 'script');
  if (bareScript) return { kind: 'script', download: bareScript };
  const plugin = downloads.find((item) => item.type === 'plugin');
  if (plugin) return { kind: 'plugin', download: plugin };
  return { kind: 'unsupported', downloads };
}
