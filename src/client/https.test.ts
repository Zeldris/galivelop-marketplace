import { createServer, type Server } from 'node:http';
import type { AddressInfo } from 'node:net';
import { afterEach, describe, expect, it } from 'vitest';
import { httpsGet, MAX_REDIRECTS } from './https.ts';

const redirect = (location: string, status = 302) => new Response(null, { status, headers: { Location: location } });

/** A fake fetch answering from a table; it records each call and fails if fetch would follow redirects itself. */
function fake(table: Record<string, Response | (() => Response)>) {
  const calls: string[] = [];
  const fetch = (url: string, init?: RequestInit) => {
    calls.push(url);
    if (init?.redirect !== 'manual') throw new Error('redirect is not manual');
    const answer = table[url];
    if (!answer) throw new Error(`unexpected ${url}`);
    return Promise.resolve(typeof answer === 'function' ? answer() : answer);
  };
  return { fetch, calls };
}

describe('httpsGet', () => {
  it('returns a direct answer, errors included', async () => {
    const { fetch } = fake({ 'https://a.test/x': new Response('ok'), 'https://a.test/404': new Response('', { status: 404 }) });
    expect(await (await httpsGet('https://a.test/x', { fetch })).text()).toBe('ok');
    expect((await httpsGet('https://a.test/404', { fetch })).status).toBe(404);
  });

  it.each([301, 302, 303, 307, 308])('follows a %i to https, resolving a relative Location', async (status) => {
    const { fetch, calls } = fake({ 'https://a.test/x': redirect('/y', status), 'https://a.test/y': new Response('y') });
    expect(await (await httpsGet('https://a.test/x', { fetch })).text()).toBe('y');
    expect(calls).toEqual(['https://a.test/x', 'https://a.test/y']);
  });

  it('refuses a URL that is not https without fetching it', async () => {
    const { fetch, calls } = fake({});
    await expect(httpsGet('http://a.test/x', { fetch })).rejects.toThrow('http://a.test/x: not an https URL');
    await expect(httpsGet('nothing', { fetch })).rejects.toThrow('nothing: not a URL');
    expect(calls).toEqual([]);
  });

  it('refuses a hop through http even when the chain ends on https, and never fetches the http one', async () => {
    const { fetch, calls } = fake({ 'https://a.test/x': redirect('http://b.test/y'), 'http://b.test/y': redirect('https://a.test/z') });
    await expect(httpsGet('https://a.test/x', { fetch })).rejects.toThrow('https://a.test/x: redirected to a URL that is not https');
    expect(calls).toEqual(['https://a.test/x']);
  });

  it('refuses a redirect without Location', async () => {
    const { fetch } = fake({ 'https://a.test/x': new Response(null, { status: 302 }) });
    await expect(httpsGet('https://a.test/x', { fetch })).rejects.toThrow('redirect without Location');
  });

  it(`stops after ${MAX_REDIRECTS} redirects`, async () => {
    const { fetch, calls } = fake({ 'https://a.test/x': () => redirect('https://a.test/x') });
    await expect(httpsGet('https://a.test/x', { fetch })).rejects.toThrow(`more than ${MAX_REDIRECTS} redirects`);
    expect(calls).toHaveLength(MAX_REDIRECTS + 1);
    const two = fake({ 'https://a.test/x': redirect('https://a.test/y'), 'https://a.test/y': redirect('https://a.test/z') });
    await expect(httpsGet('https://a.test/x', { fetch: two.fetch, maxRedirects: 1 })).rejects.toThrow('more than 1 redirects');
  });
});

// The real fetch cannot reach an https server here without network or a trusted certificate, so this smoke test only
// checks what httpsGet relies on: with redirect 'manual', Node's fetch hands back the 3xx with its Location.
describe('real fetch with redirect manual (local http server)', () => {
  let server: Server | undefined;
  afterEach(() => server?.close());

  it('returns the redirect itself, with its Location', async () => {
    server = createServer((_, response) => response.writeHead(302, { Location: 'http://127.0.0.1:1/elsewhere' }).end());
    await new Promise<void>((resolve) => server!.listen(0, '127.0.0.1', resolve));
    const { port } = server.address() as AddressInfo;
    const response = await fetch(`http://127.0.0.1:${port}/`, { redirect: 'manual' });
    expect(response.status).toBe(302);
    expect(response.headers.get('location')).toBe('http://127.0.0.1:1/elsewhere');
  });
});
