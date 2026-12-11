// Test double of the GitHub API: no network. Only the tests import this file.
import type { Fetch, Release } from './github.ts';

export const REPO = 'owner/product';

export const text = { es: 'a', gl: 'b', en: 'c' };

export const manifest = (changes: Record<string, unknown> = {}) => ({
  schemaVersion: 1,
  id: 'product',
  name: 'Product',
  description: text,
  icon: 'docs/icon.png',
  license: 'MIT',
  website: 'https://example.com/product',
  platforms: { 'linux-x64': [{ type: 'appimage', asset: 'product-*.AppImage' }] },
  ...changes,
});

export const downloadUrl = (tag: string, name: string) => `https://github.com/${REPO}/releases/download/${tag}/${name}`;

export const release = (tag: string, changes: Partial<Release> = {}, assets = ['product-1.AppImage']): Release => ({
  tag_name: tag,
  draft: false,
  prerelease: false,
  published_at: '2026-01-01T00:00:00Z',
  html_url: `https://github.com/${REPO}/releases/tag/${tag}`,
  assets: assets.map((name) => ({ name, size: 10, browser_download_url: downloadUrl(tag, name) })),
  ...changes,
});

export interface FakeRepo {
  private?: boolean;
  releases?: Release[];
  /** Text of the manifest, or an object to serialise; absent means no file. */
  manifest?: unknown;
}

export interface Call {
  url: string;
  headers: Record<string, string>;
}

/** `routes` overrides any URL with a response or an error to throw. */
export function fakeGitHub(repos: Record<string, FakeRepo>, routes: Record<string, () => Response> = {}) {
  const calls: Call[] = [];
  const notFound = () => new Response('Not Found', { status: 404 });
  const fetch: Fetch = async (url, init) => {
    calls.push({ url, headers: (init?.headers ?? {}) as Record<string, string> });
    if (routes[url]) return routes[url]();
    const match = /^https:\/\/api\.github\.com\/repos\/([^/]+\/[^/?]+)(\/[^?]*)?(\?.*)?$/.exec(url);
    const repo = match && repos[match[1]];
    if (!repo) return notFound();
    const path = match[2] ?? '';
    if (path === '') return Response.json({ private: repo.private ?? false });
    if (path === '/releases') {
      const page = Number(new URL(url).searchParams.get('page'));
      return Response.json((repo.releases ?? []).slice((page - 1) * 100, page * 100));
    }
    if (path === '/contents/galivelop-product.json' && repo.manifest !== undefined) {
      return new Response(typeof repo.manifest === 'string' ? repo.manifest : JSON.stringify(repo.manifest));
    }
    return notFound();
  };
  return { fetch, calls };
}
