// Builds the catalog: one entry per repository of the list, falling back to the previous entry when something fails.
import { validateProduct } from '../client/catalog.ts';
import { PLATFORMS, type Catalog, type CatalogDownload, type CatalogProduct, type Manifest } from '../data/types.ts';
import type { GitHub, Release, ReleaseAsset } from './github.ts';
import { latestStable, matchesPattern, parseChecksums } from './release.ts';
import { validateManifest } from './validate.ts';

const MANIFEST_FILE = 'galivelop-product.json';
const CHECKSUMS_FILE = 'SHA256SUMS';

export interface Options {
  repos: string[];
  previous: CatalogProduct[];
  github: GitHub;
  now: Date;
  warn: (message: string) => void;
  notice: (message: string) => void;
  /** A repository that GitHub did not let read: not found, or the API failed. */
  unreadable?: (repo: string) => void;
}

/** The repository was read; what it publishes cannot be listed. */
class ProductError extends Error {}

export async function generateCatalog(options: Options): Promise<Catalog> {
  const { repos, previous, now, warn, unreadable } = options;
  const products: CatalogProduct[] = [];
  // GitHub names are case-insensitive.
  const before = new Map(previous.map((product) => [product.repo.toLowerCase(), product]));

  for (const repo of repos) {
    const last = before.get(repo.toLowerCase());
    let product: CatalogProduct | null;
    try {
      product = await resolve(repo, last, options);
    } catch (error) {
      if (!(error instanceof ProductError)) unreadable?.(repo);
      const reason = error instanceof Error ? error.message : String(error);
      const lastProblem = last ? clientProblem(last) : null;
      const kept = last && !lastProblem ? last : null;
      const outcome = kept ? 'Keeping the previous entry' : last ? `Not listed: the previous entry fails too (${lastProblem})` : 'Not listed';
      warn(`${repo}: ${reason}. ${outcome}.`);
      product = kept;
    }
    if (!product) continue;
    const { id } = product;
    const owner = products.find((other) => other.id === id);
    if (owner) warn(`${repo}: id '${id}' is already used by ${owner.repo}. Not listed.`);
    else products.push(product);
  }

  return { schemaVersion: 1, beta: true, generatedAt: now.toISOString(), products };
}

/** The entry of a repository, `null` when it must not be listed; throws when the previous entry must be kept. */
async function resolve(
  repo: string,
  last: CatalogProduct | undefined,
  { github, warn, notice, unreadable }: Options,
): Promise<CatalogProduct | null> {
  const info = await github.repository(repo);
  if (!info) unreadable?.(repo);
  if (!info || info.private) {
    warn(`${repo}: ${info ? 'private repository' : 'repository not found'}. Not listed.`);
    return null;
  }

  const release = latestStable(await github.releases(repo));
  if (!release) {
    if (last) warn(`${repo}: no stable release any more. Previous entry removed.`);
    else notice(`${repo}: no stable release. Not listed.`);
    return null;
  }

  const text = await github.file(repo, MANIFEST_FILE, release.tag_name);
  if (text === null) {
    const missing = `no ${MANIFEST_FILE} at ${release.tag_name}`;
    if (last) throw new ProductError(missing);
    notice(`${repo}: ${missing}. Not listed.`);
    return null;
  }

  return entry(repo, release, parseManifest(text), github);
}

function parseManifest(text: string): Manifest {
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    throw new ProductError(`${MANIFEST_FILE} is not valid JSON`);
  }
  const result = validateManifest(value);
  if (!result.ok) throw new ProductError(`invalid ${MANIFEST_FILE}: ${result.errors.join('; ')}`);
  return result.value;
}

async function entry(repo: string, release: Release, manifest: Manifest, github: GitHub): Promise<CatalogProduct> {
  const checksumsAsset = release.assets.find((asset) => asset.name === CHECKSUMS_FILE);
  const checksums = checksumsAsset ? parseChecksums(await github.asset(checksumsAsset)) : new Map<string, string>();

  const platforms: CatalogProduct['platforms'] = {};
  for (const platform of PLATFORMS) {
    const downloads = manifest.platforms[platform];
    if (!downloads) continue;
    platforms[platform] = downloads.map(({ type, instructions, asset: pattern }) => {
      const download: CatalogDownload = { type };
      if (instructions) download.instructions = instructions;
      if (pattern !== undefined) {
        const { name, size, browser_download_url: url } = onlyMatch(release.assets, pattern);
        const sha256 = checksums.get(name);
        download.asset = { name, url, size, ...(sha256 ? { sha256 } : {}) };
      }
      return download;
    });
  }

  const { id, name, description, license, website } = manifest;
  const tag = release.tag_name;
  const product: CatalogProduct = {
    repo,
    id,
    name,
    description,
    icon: `https://raw.githubusercontent.com/${repo}/${encodePath(tag)}/${encodePath(manifest.icon)}`,
    license,
    website,
    version: tag.replace(/^v(?=\d)/i, ''),
    tag,
    publishedAt: release.published_at,
    releaseUrl: release.html_url,
    platforms,
  };
  const problem = clientProblem(product);
  if (problem) throw new ProductError(`gvmarket would refuse the entry: ${problem}`);
  return product;
}

/** Why the client would refuse this entry (and with it the whole catalog), or `null`. */
function clientProblem(product: CatalogProduct): string | null {
  try {
    validateProduct(product);
    return null;
  } catch (error) {
    return (error as Error).message;
  }
}

function onlyMatch(assets: ReleaseAsset[], pattern: string): ReleaseAsset {
  const matches = assets.filter((asset) => matchesPattern(pattern, asset.name));
  if (matches.length !== 1) {
    const found = matches.length ? matches.map((asset) => asset.name).join(', ') : 'none';
    throw new ProductError(`'${pattern}' must match exactly one release asset (found: ${found})`);
  }
  return matches[0];
}

const encodePath = (path: string): string => path.split('/').map(encodeURIComponent).join('/');
