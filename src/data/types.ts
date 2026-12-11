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

/** `asset` is a release file name pattern with `*` as only wildcard. Without it, `instructions` are mandatory. */
export type Download =
  | { type: PackageType; asset: string; instructions?: LocalizedText }
  | { type: RepoType; asset: string; instructions?: LocalizedText }
  | { type: RepoType; asset?: undefined; instructions: LocalizedText };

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
  platforms: Partial<Record<Platform, Download[]>>;
}

export interface ProductList {
  /** `owner/name` */
  repos: string[];
}
