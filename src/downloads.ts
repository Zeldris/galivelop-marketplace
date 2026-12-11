import type {
  CatalogAsset,
  CatalogDownload,
  CatalogProduct,
  Language,
  Platform,
} from './data/types';

export type FileDownload = CatalogDownload & { asset: CatalogAsset };

/** The download of the main button: the first one with a file, in the manifest's order, for the platform. */
export function mainDownload(
  product: CatalogProduct,
  platform: Platform | null,
): FileDownload | null {
  if (!platform) return null;
  return product.platforms[platform]?.find((d): d is FileDownload => !!d.asset) ?? null;
}

const UNITS = ['B', 'kB', 'MB', 'GB', 'TB'];

/** Size in decimal units, with at most one decimal. */
export function formatSize(bytes: number, language: Language): string {
  let value = bytes;
  let unit = 0;
  // 999.95 would be written as «1000»: it moves up too.
  while (value >= 999.95 && unit < UNITS.length - 1) {
    value /= 1000;
    unit++;
  }
  const number = new Intl.NumberFormat(language, { maximumFractionDigits: 1 }).format(value);
  return `${number} ${UNITS[unit]}`;
}

export function formatDate(iso: string, language: Language): string {
  return new Intl.DateTimeFormat(language, { dateStyle: 'long', timeZone: 'UTC' }).format(
    new Date(iso),
  );
}
