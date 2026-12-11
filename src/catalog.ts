import {
  INSTALL_TYPES,
  LANGUAGES,
  PLATFORMS,
  type Catalog,
  type CatalogProduct,
} from './data/types.ts';

export type CatalogState =
  | { status: 'loading' }
  | { status: 'failed' }
  | { status: 'ready'; catalog: Catalog };

type Fields = Record<string, unknown>;

const isObject = (value: unknown): value is Fields =>
  typeof value === 'object' && value !== null && !Array.isArray(value);
const areStrings = (value: Fields, keys: readonly string[]) =>
  keys.every((key) => typeof value[key] === 'string');
const isLocalized = (value: unknown) => isObject(value) && areStrings(value, LANGUAGES);

function isAsset(value: unknown): boolean {
  return (
    isObject(value) &&
    areStrings(value, ['name', 'url']) &&
    typeof value.size === 'number' &&
    (value.sha256 === undefined || typeof value.sha256 === 'string')
  );
}

function isDownload(value: unknown): boolean {
  return (
    isObject(value) &&
    (INSTALL_TYPES as readonly unknown[]).includes(value.type) &&
    (value.instructions === undefined || isLocalized(value.instructions)) &&
    (value.asset === undefined || isAsset(value.asset))
  );
}

/** Whether a product has every field the page reads. */
function isProduct(value: unknown): value is CatalogProduct {
  if (!isObject(value)) return false;
  const { description, platforms, publishedAt } = value;
  const texts = ['id', 'name', 'icon', 'license', 'website', 'version', 'publishedAt', 'releaseUrl'];
  return (
    areStrings(value, texts) &&
    // formatDate throws on a date it cannot read.
    !Number.isNaN(Date.parse(publishedAt as string)) &&
    isLocalized(description) &&
    isObject(platforms) &&
    PLATFORMS.every((platform) => {
      const downloads = platforms[platform];
      return downloads === undefined || (Array.isArray(downloads) && downloads.every(isDownload));
    })
  );
}

export async function loadCatalog(
  url: string,
  get: (url: string) => Promise<Response> = (u) => fetch(u),
): Promise<Catalog> {
  const response = await get(url);
  if (!response.ok) throw new Error(`${url}: HTTP ${response.status}`);
  const catalog = (await response.json()) as Catalog | null;
  if (catalog?.schemaVersion !== 1 || !Array.isArray(catalog.products) || !catalog.products.every(isProduct)) {
    throw new Error(`${url}: unknown shape`);
  }
  return catalog;
}
