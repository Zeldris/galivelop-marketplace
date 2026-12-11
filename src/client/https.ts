// GET over https only, following redirects by hand: fetch's own redirect would accept a hop through plain http.
import type { Fetch } from '../generator/github.ts';

export const MAX_REDIRECTS = 5;
const REDIRECTS = [301, 302, 303, 307, 308];

export interface HttpsOptions {
  fetch?: Fetch;
  maxRedirects?: number;
  signal?: AbortSignal;
}

/** The final response of `url`; throws if `url` or any `Location` is not https, or after `maxRedirects` hops. */
export async function httpsGet(url: string, options: HttpsOptions = {}): Promise<Response> {
  const { fetch = globalThis.fetch, maxRedirects = MAX_REDIRECTS, signal } = options;
  let current = https(url, url);
  for (let hops = 0; ; hops++) {
    const response = await fetch(current, { headers: { 'User-Agent': 'gvmarket' }, redirect: 'manual', signal });
    if (!REDIRECTS.includes(response.status)) return response;
    const location = response.headers.get('location');
    await response.body?.cancel();
    if (!location) throw new Error(`${url}: redirect without Location`);
    if (hops >= maxRedirects) throw new Error(`${url}: more than ${maxRedirects} redirects`);
    current = https(new URL(location, current).href, url);
  }
}

function https(target: string, origin: string): string {
  let parsed: URL;
  try {
    parsed = new URL(target);
  } catch {
    throw new Error(`${origin}: not a URL`);
  }
  if (parsed.protocol !== 'https:') {
    throw new Error(target === origin ? `${origin}: not an https URL` : `${origin}: redirected to a URL that is not https`);
  }
  return parsed.href;
}
