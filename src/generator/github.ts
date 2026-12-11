// The few GitHub REST calls the generator needs. The token is only sent to api.github.com.

export type Fetch = (url: string, init?: RequestInit) => Promise<Response>;

export interface ReleaseAsset {
  name: string;
  size: number;
  browser_download_url: string;
}

export interface Release {
  tag_name: string;
  draft: boolean;
  prerelease: boolean;
  published_at: string;
  html_url: string;
  assets: ReleaseAsset[];
}

const API = 'https://api.github.com';
const PER_PAGE = 100;
const MAX_PAGES = 10;
const TIMEOUT_MS = 30_000;

export function request(fetch: Fetch, url: string, headers: Record<string, string> = {}): Promise<Response> {
  return fetch(url, { headers: { 'User-Agent': 'galivelop-marketplace', ...headers }, signal: AbortSignal.timeout(TIMEOUT_MS) });
}

function failure(response: Response, what: string): Error {
  const limited = response.status === 429 || response.headers.get('x-ratelimit-remaining') === '0';
  return new Error(`${what}: HTTP ${response.status}${limited ? ' (rate limit)' : ''}`);
}

export function createGitHub(fetch: Fetch, token?: string) {
  const api = (path: string, accept = 'application/vnd.github+json') =>
    request(fetch, `${API}${path}`, {
      Accept: accept,
      'X-GitHub-Api-Version': '2022-11-28',
      ...(token ? { Authorization: `Bearer ${token}` } : {}),
    });

  return {
    /** `null` when the repository does not exist (or the token cannot see it). */
    async repository(repo: string): Promise<{ private: boolean } | null> {
      const response = await api(`/repos/${repo}`);
      if (response.status === 404) return null;
      if (!response.ok) throw failure(response, 'repository');
      const body = (await response.json()) as { private?: unknown } | null;
      if (typeof body?.private !== 'boolean') throw new Error('repository: unexpected response');
      return { private: body.private };
    },

    async releases(repo: string): Promise<Release[]> {
      const all: Release[] = [];
      for (let page = 1; page <= MAX_PAGES; page++) {
        const response = await api(`/repos/${repo}/releases?per_page=${PER_PAGE}&page=${page}`);
        if (!response.ok) throw failure(response, 'releases');
        const body: unknown = await response.json();
        if (!Array.isArray(body) || !body.every(isRelease)) throw new Error('releases: unexpected response');
        all.push(...body);
        if (body.length < PER_PAGE) break;
      }
      return all;
    },

    /** Text of a file at a tag; `null` when it is not there. */
    async file(repo: string, path: string, ref: string): Promise<string | null> {
      const url = `/repos/${repo}/contents/${path}?ref=${encodeURIComponent(ref)}`;
      const response = await api(url, 'application/vnd.github.raw+json');
      if (response.status === 404) return null;
      if (!response.ok) throw failure(response, path);
      return response.text();
    },

    /** A release asset, from its public URL: no token. */
    async asset({ name, browser_download_url }: ReleaseAsset): Promise<string> {
      const response = await request(fetch, browser_download_url);
      if (!response.ok) throw failure(response, name);
      return response.text();
    },
  };
}

export type GitHub = ReturnType<typeof createGitHub>;

// Drafts may come without a publication date.
function isRelease(value: unknown): value is Release {
  const release = value as Partial<Release> | null;
  return (
    typeof release?.tag_name === 'string' &&
    typeof release.draft === 'boolean' &&
    typeof release.prerelease === 'boolean' &&
    (release.draft || (typeof release.published_at === 'string' && typeof release.html_url === 'string')) &&
    Array.isArray(release.assets) &&
    release.assets.every(
      (asset) =>
        typeof asset?.name === 'string' && typeof asset.size === 'number' && typeof asset.browser_download_url === 'string',
    )
  );
}
