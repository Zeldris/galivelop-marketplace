// Data model shared by the page and, later, the catalog generator (Node): no imports and no DOM here.

export const LANGUAGES = ['es', 'gl', 'en'] as const;
export type Language = (typeof LANGUAGES)[number];

/** A text in the three languages of the site. */
export type LocalizedText = Record<Language, string>;

// Product manifest and product list: mirror of schema/*.schema.json (src/generator/validate.test.ts compares the enums).

export const PLATFORMS = ['linux-x64', 'windows-x64'] as const;
export type Platform = (typeof PLATFORMS)[number];

/** Install types that always download a release file. */
export const PACKAGE_TYPES = ['appimage', 'deb', 'nsis'] as const;
export const INSTALL_TYPES = [...PACKAGE_TYPES, 'script', 'plugin'] as const;
export type InstallType = (typeof INSTALL_TYPES)[number];

type PackageType = (typeof PACKAGE_TYPES)[number];
type RepoType = Exclude<InstallType, PackageType>;

/** Install types allowed on each platform. */
export const PLATFORM_TYPES = {
  'linux-x64': ['appimage', 'deb', 'script', 'plugin'],
  'windows-x64': ['nsis', 'script', 'plugin'],
} as const satisfies Record<Platform, readonly InstallType[]>;

/** `asset` is a release file name pattern with `*` as only wildcard. Without it, `instructions` are mandatory. */
export type Download<T extends InstallType = InstallType> =
  | { type: Extract<T, PackageType>; asset: string; instructions?: LocalizedText }
  | { type: Extract<T, RepoType>; asset: string; instructions?: LocalizedText }
  | { type: Extract<T, RepoType>; asset?: undefined; instructions: LocalizedText };

export interface Manifest {
  schemaVersion: 1;
  id: string;
  name: string;
  description: LocalizedText;
  /** Path relative to the product repository root. */
  icon: string;
  /** SPDX identifier. */
  license: string;
  website: string;
  platforms: { [P in Platform]?: Download<(typeof PLATFORM_TYPES)[P][number]>[] };
}

export interface ProductList {
  /** `owner/name` */
  repos: string[];
}

// Catalog (catalog.json), written by src/generator and read by the page and, later, the client.

export interface CatalogAsset {
  name: string;
  url: string;
  /** Bytes. */
  size: number;
  /** Lowercase hex; only when the release publishes SHA256SUMS. */
  sha256?: string;
}

export interface CatalogDownload {
  type: InstallType;
  instructions?: LocalizedText;
  asset?: CatalogAsset;
}

export interface CatalogProduct {
  /** `owner/name` */
  repo: string;
  id: string;
  name: string;
  description: LocalizedText;
  /** Absolute URL of the icon at the release tag. */
  icon: string;
  license: string;
  website: string;
  /** The tag without its leading `v`. */
  version: string;
  tag: string;
  publishedAt: string;
  releaseUrl: string;
  platforms: Partial<Record<Platform, CatalogDownload[]>>;
}

export interface Catalog {
  schemaVersion: 1;
  beta: true;
  generatedAt: string;
  products: CatalogProduct[];
}
