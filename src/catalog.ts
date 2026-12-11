import type { Catalog } from './data/types';

export type CatalogState =
  | { status: 'loading' }
  | { status: 'failed' }
  | { status: 'ready'; catalog: Catalog };

export async function loadCatalog(
  url: string,
  get: (url: string) => Promise<Response> = (u) => fetch(u),
): Promise<Catalog> {
  const response = await get(url);
  if (!response.ok) throw new Error(`${url}: HTTP ${response.status}`);
  const catalog = (await response.json()) as Catalog | null;
  if (catalog?.schemaVersion !== 1 || !Array.isArray(catalog.products)) {
    throw new Error(`${url}: unknown shape`);
  }
  return catalog;
}
