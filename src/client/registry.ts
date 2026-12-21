// installed.json: what gvmarket installed. Read strictly (a corrupt registry stops, it is never taken as empty)
// and written atomically (temporary file in the same folder, then rename).
import { randomBytes } from 'node:crypto';
import { mkdir, open, readFile, rename, rm, stat } from 'node:fs/promises';
import { basename, dirname, join } from 'node:path';
import { CONTROL, isValidId } from './catalog.ts';

export const REGISTRY_TYPES = ['appimage', 'deb', 'nsis', 'script'] as const;

/** Debian package name rule (Policy 5.6.1); also keeps a name from being read as an option. */
export const PACKAGE_NAME = /^[a-z0-9][a-z0-9+.-]+$/;
export type RegistryType = (typeof REGISTRY_TYPES)[number];

export interface RegistryEntry {
  id: string;
  type: RegistryType;
  /** The catalog version and tag that were installed; an update is a different tag. */
  version: string;
  tag: string;
  /** ISO date. */
  installedAt: string;
  /** Only for `deb`: the package name read from the file with `dpkg-deb -f`, never from the catalog. */
  package?: string;
}

export interface Registry {
  schemaVersion: 1;
  products: RegistryEntry[];
}

export const emptyRegistry = (): Registry => ({ schemaVersion: 1, products: [] });

/** A missing registry is empty; one that cannot be read or does not validate throws, naming the file. */
export async function readRegistry(file: string): Promise<Registry> {
  let text: string;
  try {
    text = await readFile(file, 'utf8');
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === 'ENOENT') return emptyRegistry();
    throw new Error(`registry ${file}: cannot read it (${(error as NodeJS.ErrnoException).code ?? 'error'})`);
  }
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    throw new Error(`registry ${file}: not valid JSON; fix or remove it by hand`);
  }
  try {
    return parseRegistry(value);
  } catch (error) {
    throw new Error(`registry ${file}: ${(error as Error).message}; fix or remove it by hand`);
  }
}

const isObject = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value);

// Same characters the catalog refuses: these texts reach the terminal too.
const isText = (value: unknown): value is string => typeof value === 'string' && /\S/.test(value) && !CONTROL.test(value);

export function parseRegistry(value: unknown): Registry {
  if (!isObject(value) || value.schemaVersion !== 1 || !Array.isArray(value.products)) {
    throw new Error('not a registry of schema version 1');
  }
  const seen = new Set<string>();
  value.products.forEach((entry, index) => {
    const where = `products[${index}]`;
    if (!isObject(entry)) throw new Error(`${where}: not an object`);
    if (!isValidId(entry.id)) throw new Error(`${where}.id: not a valid product id`);
    if (!(REGISTRY_TYPES as readonly unknown[]).includes(entry.type)) throw new Error(`${where}.type: not appimage, deb, nsis or script`);
    if (entry.type === 'deb' ? typeof entry.package !== 'string' || !PACKAGE_NAME.test(entry.package) : entry.package !== undefined) {
      throw new Error(`${where}.package: ${entry.type === 'deb' ? 'not a Debian package name' : 'only a deb has one'}`);
    }
    for (const key of ['version', 'tag', 'installedAt']) {
      if (!isText(entry[key])) throw new Error(`${where}.${key}: not a text`);
    }
    if (seen.has(entry.id)) throw new Error(`${where}.id: '${entry.id}' is repeated`);
    seen.add(entry.id);
  });
  return value as unknown as Registry;
}

/** Writes the whole registry: a crash leaves either the old file or the new one, never half of it. */
export async function writeRegistry(file: string, registry: Registry): Promise<void> {
  parseRegistry(registry);
  const folder = dirname(file);
  await mkdir(folder, { recursive: true });
  const temporary = join(folder, `.${basename(file)}.${process.pid}.${randomBytes(6).toString('hex')}.tmp`);
  try {
    const handle = await open(temporary, 'wx', 0o600);
    try {
      await handle.writeFile(`${JSON.stringify(registry, null, 2)}\n`, 'utf8');
      await handle.sync();
    } finally {
      await handle.close();
    }
    await rename(temporary, file);
  } catch (error) {
    await rm(temporary, { force: true });
    throw error;
  }
}

const LOCK_RETRY_MS = 25;
const LOCK_TRIES = 200;
/** A lock older than this belongs to a process that died. */
const LOCK_STALE_MS = 60_000;

/**
 * Runs `work` holding `<file>.lock` (created with `wx`, so only one process gets it), so a read-modify-write of
 * the registry in two `gvmarket` at once cannot lose an entry. Retries for ~5 s; a lock older than a minute is taken over.
 */
export async function withRegistryLock<T>(file: string, work: () => Promise<T>): Promise<T> {
  const lock = `${file}.lock`;
  const token = randomBytes(8).toString('hex');
  await mkdir(dirname(file), { recursive: true });
  for (let attempt = 0; ; attempt++) {
    try {
      const handle = await open(lock, 'wx', 0o600);
      await handle.writeFile(token).finally(() => handle.close());
      break;
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code !== 'EEXIST') throw error;
      const age = await stat(lock).then((info) => Date.now() - info.mtimeMs, () => 0);
      if (age > LOCK_STALE_MS) await takeOverStale(lock);
      else if (attempt >= LOCK_TRIES) throw new Error(`registry ${file}: locked by another gvmarket (remove ${lock} if none is running)`);
      else await new Promise((resolve) => setTimeout(resolve, LOCK_RETRY_MS));
    }
  }
  try {
    return await work();
  } finally {
    // Only the lock this call created: after a takeover (work over a minute) the file is another process's.
    if ((await readFile(lock, 'utf8').catch(() => undefined)) === token) await rm(lock, { force: true });
  }
}

/** Removes a stale lock by renaming it first: of two waiters only one wins the rename. If what was moved turns out fresh (another waiter had already replaced it), it is put back. */
async function takeOverStale(lock: string): Promise<void> {
  const moved = `${lock}.${randomBytes(4).toString('hex')}`;
  try {
    await rename(lock, moved);
  } catch {
    return;
  }
  const age = await stat(moved).then((info) => Date.now() - info.mtimeMs, () => Infinity);
  if (age > LOCK_STALE_MS) await rm(moved, { force: true });
  else await rename(moved, lock).catch(() => rm(moved, { force: true }));
}

export const findEntry = (registry: Registry, id: string): RegistryEntry | undefined =>
  registry.products.find((entry) => entry.id === id);

/** A new registry with `entry` added or replacing the one of the same id. */
export const withEntry = (registry: Registry, entry: RegistryEntry): Registry => ({
  schemaVersion: 1,
  products: [...registry.products.filter((item) => item.id !== entry.id), entry],
});

/** A new registry without `id`. */
export const withoutEntry = (registry: Registry, id: string): Registry => ({
  schemaVersion: 1,
  products: registry.products.filter((item) => item.id !== id),
});
