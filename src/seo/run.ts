// The post-build step: reads the output of Vite and writes the pages of the site next to it.
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { loadCatalog } from '../catalog.ts';
import type { CatalogProduct } from '../data/types.ts';
import { sitePages, siteUrl } from './pages.ts';

/** Products of the built catalog; without the file, none. */
async function products(path: string): Promise<CatalogProduct[]> {
  let content: string;
  try {
    content = await readFile(path, 'utf8');
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === 'ENOENT') return [];
    throw error;
  }
  // Same shape check as the page makes.
  return (await loadCatalog(path, async () => new Response(content))).products;
}

/** Writes the files into the build folder and returns the line to log. */
export async function run(dir: string, env: Record<string, string | undefined>): Promise<string> {
  const template = await readFile(join(dir, 'index.html'), 'utf8');
  const list = await products(join(dir, 'catalog.json'));
  const site = siteUrl(env.SITE_URL);
  const files = sitePages(template, list, site);
  for (const [path, content] of files) {
    await mkdir(dirname(join(dir, path)), { recursive: true });
    await writeFile(join(dir, path), content);
  }
  return `${dir}: ${files.size} files for ${site} with ${list.length} products.`;
}
