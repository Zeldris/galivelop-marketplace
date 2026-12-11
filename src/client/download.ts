// Streams an asset to a private temporary file, checking its size and sha256 as the bytes arrive.
import { createHash, randomBytes } from 'node:crypto';
import { mkdir, open, rm } from 'node:fs/promises';
import { join } from 'node:path';
import type { CatalogAsset } from '../data/types.ts';
import type { Fetch } from '../generator/github.ts';
import { httpsGet } from './https.ts';

/** Abort when no byte arrives for this long. */
export const INACTIVITY_MS = 30_000;

export interface DownloadOptions {
  fetch?: Fetch;
  /** Folder for the temporary file; created if missing. */
  dir: string;
  signal?: AbortSignal;
  inactivityMs?: number;
}

export interface Downloaded {
  /** The temporary file, named at random. */
  file: string;
  /** True when a sha256 was published and matched; false means nothing was checked beyond the size. */
  verified: boolean;
}

export async function downloadAsset(asset: CatalogAsset, options: DownloadOptions): Promise<Downloaded> {
  const { dir, inactivityMs = INACTIVITY_MS } = options;
  const controller = new AbortController();
  const onAbort = () => controller.abort(options.signal?.reason);
  if (options.signal?.aborted) onAbort();
  options.signal?.addEventListener('abort', onAbort);
  let timer: NodeJS.Timeout | undefined;
  const touch = () => {
    clearTimeout(timer);
    timer = setTimeout(() => controller.abort(new Error(`${asset.url}: no data for ${inactivityMs} ms`)), inactivityMs);
  };
  await mkdir(dir, { recursive: true });
  const file = join(dir, `gvmarket-${randomBytes(12).toString('hex')}.part`);
  let handle;
  try {
    touch();
    const response = await httpsGet(asset.url, { fetch: options.fetch, signal: controller.signal });
    if (!response.ok) {
      await response.body?.cancel();
      throw new Error(`${asset.url}: HTTP ${response.status}`);
    }
    if (!response.body) throw new Error(`${asset.url}: empty response`);
    handle = await open(file, 'wx', 0o600);
    const hash = createHash('sha256');
    let bytes = 0;
    for await (const chunk of response.body as unknown as AsyncIterable<Uint8Array>) {
      touch();
      bytes += chunk.length;
      if (bytes > asset.size) throw new Error(`${asset.name}: larger than the ${asset.size} bytes the catalog says`);
      hash.update(chunk);
      await handle.write(chunk);
    }
    await handle.close();
    handle = undefined;
    if (bytes !== asset.size) throw new Error(`${asset.name}: ${bytes} bytes, the catalog says ${asset.size}`);
    if (asset.sha256 && hash.digest('hex') !== asset.sha256) throw new Error(`${asset.name}: sha256 does not match the catalog`);
    return { file, verified: Boolean(asset.sha256) };
  } catch (error) {
    await handle?.close().catch(() => undefined);
    await rm(file, { force: true });
    if (controller.signal.aborted && controller.signal.reason instanceof Error) throw controller.signal.reason;
    throw error;
  } finally {
    clearTimeout(timer);
    options.signal?.removeEventListener('abort', onAbort);
  }
}
