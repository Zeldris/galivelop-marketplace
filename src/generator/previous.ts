// The catalog published last time. Missing is fine; unreadable or malformed stops the build, or entries would be lost.
import { readFile } from 'node:fs/promises';
import { LANGUAGES, type CatalogProduct } from '../data/types.ts';
import { request, type Fetch } from './github.ts';

export async function loadPrevious(source: string, fetch: Fetch): Promise<CatalogProduct[]> {
  const text = await read(source, fetch);
  if (text === null) return [];
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    throw new Error(`previous catalog ${source}: not valid JSON`);
  }
  if (!isObject(value) || value.schemaVersion !== 1 || !Array.isArray(value.products) || !value.products.every(isProduct)) {
    throw new Error(`previous catalog ${source}: not a catalog of schema version 1`);
  }
  return value.products;
}

async function read(source: string, fetch: Fetch): Promise<string | null> {
  if (source.startsWith('https://')) {
    const response = await request(fetch, source);
    if (response.status === 404) return null;
    if (!response.ok) throw new Error(`previous catalog ${source}: HTTP ${response.status}`);
    return response.text();
  }
  // Any other URL would be read as a missing file, which means an empty catalog.
  if (!source || source.includes('://')) throw new Error(`previous catalog '${source}': not a file or an https URL`);
  try {
    return await readFile(source, 'utf8');
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === 'ENOENT') return null;
    throw error;
  }
}

const isObject = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value);

const hasStrings = (value: unknown, keys: readonly string[]): boolean =>
  isObject(value) && keys.every((key) => typeof value[key] === 'string');

const PRODUCT_STRINGS = ['repo', 'id', 'name', 'icon', 'license', 'website', 'version', 'tag', 'publishedAt', 'releaseUrl'];

function isDownload(value: unknown): boolean {
  if (!isObject(value) || typeof value.type !== 'string') return false;
  const { asset } = value;
  return asset === undefined || (hasStrings(asset, ['name', 'url']) && typeof (asset as { size?: unknown }).size === 'number');
}

function isProduct(value: unknown): value is CatalogProduct {
  return (
    isObject(value) &&
    hasStrings(value, PRODUCT_STRINGS) &&
    hasStrings(value.description, LANGUAGES) &&
    isObject(value.platforms) &&
    Object.values(value.platforms).every((downloads) => Array.isArray(downloads) && downloads.every(isDownload))
  );
}
