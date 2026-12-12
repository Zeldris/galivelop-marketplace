import { chmodSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync, utimesSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import {
  emptyRegistry,
  findEntry,
  parseRegistry,
  readRegistry,
  withEntry,
  withoutEntry,
  withRegistryLock,
  writeRegistry,
  type Registry,
  type RegistryEntry,
} from './registry.ts';

const entry: RegistryEntry = { id: 'demo', type: 'appimage', version: '1.2.3', tag: 'v1.2.3', installedAt: '2026-12-11T10:00:00Z' };
const registry: Registry = { schemaVersion: 1, products: [entry] };

let folder: string;
let file: string;
beforeEach(() => {
  folder = mkdtempSync(join(tmpdir(), 'gvmarket-registry-'));
  file = join(folder, 'gvmarket', 'installed.json');
});
afterEach(() => {
  chmodSync(folder, 0o700);
  rmSync(folder, { recursive: true, force: true });
});

describe('readRegistry', () => {
  it('is empty when the file is missing', async () => {
    expect(await readRegistry(file)).toEqual(emptyRegistry());
  });

  it('reads what writeRegistry wrote, creating the folder', async () => {
    await writeRegistry(file, registry);
    expect(await readRegistry(file)).toEqual(registry);
  });

  it('fails on a file that is not JSON, and leaves it as it was', async () => {
    mkdirSync(join(folder, 'gvmarket'));
    writeFileSync(file, '{"schemaVersion": 1, "prod');
    await expect(readRegistry(file)).rejects.toThrow(`registry ${file}: not valid JSON; fix or remove it by hand`);
    expect(readFileSync(file, 'utf8')).toBe('{"schemaVersion": 1, "prod');
  });

  it('fails on a valid JSON that is not a registry, naming the field', async () => {
    mkdirSync(join(folder, 'gvmarket'));
    writeFileSync(file, JSON.stringify({ schemaVersion: 1, products: [{ ...entry, id: '../x' }] }));
    await expect(readRegistry(file)).rejects.toThrow(`registry ${file}: products[0].id: not a valid product id`);
  });

  it('fails when it cannot read the file, instead of taking it as empty', async () => {
    mkdirSync(file, { recursive: true });
    await expect(readRegistry(file)).rejects.toThrow('cannot read it (EISDIR)');
  });
});

describe('parseRegistry', () => {
  it('accepts an empty registry and a script entry', () => {
    expect(parseRegistry(emptyRegistry())).toEqual(emptyRegistry());
    expect(() => parseRegistry({ schemaVersion: 1, products: [{ ...entry, type: 'script' }] })).not.toThrow();
    expect(() => parseRegistry({ schemaVersion: 1, products: [{ ...entry, type: 'nsis' }] })).not.toThrow();
  });

  it('accepts a deb entry with its package, and an old registry whose entries have no package', () => {
    const deb = { ...entry, type: 'deb', package: 'demo-app+1.x' };
    expect(parseRegistry({ schemaVersion: 1, products: [deb] }).products[0]).toEqual(deb);
    expect(parseRegistry({ schemaVersion: 1, products: [entry, { ...entry, id: 'other', type: 'script' }] }).products).toHaveLength(2);
  });

  it.each([
    ['null', null, 'not a registry of schema version 1'],
    ['a list', [], 'not a registry of schema version 1'],
    ['another schema version', { schemaVersion: 2, products: [] }, 'not a registry of schema version 1'],
    ['products as an object', { schemaVersion: 1, products: { demo: entry } }, 'not a registry of schema version 1'],
    ['an entry that is not an object', { schemaVersion: 1, products: ['demo'] }, 'products[0]: not an object'],
    ['a reserved id', { schemaVersion: 1, products: [{ ...entry, id: 'gl' }] }, 'products[0].id: not a valid product id'],
    ['the id __proto__', { schemaVersion: 1, products: [{ ...entry, id: '__proto__' }] }, 'products[0].id: not a valid product id'],
    ['another type', { schemaVersion: 1, products: [{ ...entry, type: 'plugin' }] }, 'products[0].type: not appimage, deb, nsis or script'],
    ['a deb without package', { schemaVersion: 1, products: [{ ...entry, type: 'deb' }] }, 'products[0].package: not a Debian package name'],
    ['a deb package that reads as an option', { schemaVersion: 1, products: [{ ...entry, type: 'deb', package: '-y' }] }, 'products[0].package: not a Debian package name'],
    ['a deb package with capitals', { schemaVersion: 1, products: [{ ...entry, type: 'deb', package: 'Demo' }] }, 'products[0].package: not a Debian package name'],
    ['a package on an AppImage', { schemaVersion: 1, products: [{ ...entry, package: 'demo' }] }, 'products[0].package: only a deb has one'],
    ['a missing tag', { schemaVersion: 1, products: [{ ...entry, tag: undefined }] }, 'products[0].tag: not a text'],
    ['a version with an escape', { schemaVersion: 1, products: [{ ...entry, version: `1${String.fromCodePoint(0x1b)}` }] }, 'products[0].version: not a text'],
    ['a repeated id', { schemaVersion: 1, products: [entry, entry] }, "products[1].id: 'demo' is repeated"],
  ])('rejects %s', (_, value, message) => {
    expect(() => parseRegistry(value)).toThrow(message);
  });
});

describe('writeRegistry', () => {
  it('replaces the file whole, leaves no temporary file and keeps it private', async () => {
    await writeRegistry(file, registry);
    await writeRegistry(file, withEntry(registry, { ...entry, id: 'other' }));
    expect((await readRegistry(file)).products.map((item) => item.id)).toEqual(['demo', 'other']);
    expect(readdirSync(join(folder, 'gvmarket'))).toEqual(['installed.json']);
    expect(statSync(file).mode & 0o777).toBe(0o600);
  });

  it('refuses to write an invalid registry and keeps the old file', async () => {
    await writeRegistry(file, registry);
    const bad = { schemaVersion: 1, products: [{ ...entry, id: 'Bad' }] } as Registry;
    await expect(writeRegistry(file, bad)).rejects.toThrow('products[0].id: not a valid product id');
    expect(await readRegistry(file)).toEqual(registry);
  });

  it('fails without touching the old file when the folder is not writable', async () => {
    if (process.getuid?.() === 0) return; // root writes anyway
    await writeRegistry(file, registry);
    chmodSync(join(folder, 'gvmarket'), 0o500);
    try {
      await expect(writeRegistry(file, emptyRegistry())).rejects.toThrow('EACCES');
    } finally {
      chmodSync(join(folder, 'gvmarket'), 0o700);
    }
    expect(await readRegistry(file)).toEqual(registry);
    expect(readdirSync(join(folder, 'gvmarket'))).toEqual(['installed.json']);
  });
});

describe('entries', () => {
  it('find, add, replace and remove without changing the original', () => {
    const updated = withEntry(registry, { ...entry, version: '2.0.0', tag: 'v2.0.0' });
    expect(findEntry(updated, 'demo')?.tag).toBe('v2.0.0');
    expect(updated.products).toHaveLength(1);
    expect(findEntry(registry, 'demo')?.tag).toBe('v1.2.3');
    expect(withoutEntry(updated, 'demo')).toEqual(emptyRegistry());
    expect(findEntry(registry, 'none')).toBeUndefined();
  });
});

describe('withRegistryLock', () => {
  it('serialises two read-modify-write cycles so neither entry is lost', async () => {
    const dir = mkdtempSync(join(tmpdir(), 'gvmarket-lock-'));
    const file = join(dir, 'installed.json');
    try {
      const add = (id: string) =>
        withRegistryLock(file, async () => {
          const current = await readRegistry(file);
          await new Promise((resolve) => setTimeout(resolve, 30));
          await writeRegistry(file, withEntry(current, { ...entry, id }));
        });
      await Promise.all([add('one'), add('two')]);
      expect((await readRegistry(file)).products.map((item) => item.id).sort()).toEqual(['one', 'two']);
      expect(readdirSync(dir)).toEqual(['installed.json']);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it('takes over a stale lock and does not delete a lock that is not its own', async () => {
    const dir = mkdtempSync(join(tmpdir(), 'gvmarket-lock-'));
    const file = join(dir, 'installed.json');
    try {
      writeFileSync(`${file}.lock`, 'dead');
      const old = new Date(Date.now() - 120_000);
      utimesSync(`${file}.lock`, old, old);
      await withRegistryLock(file, async () => 'ok');
      expect(readdirSync(dir)).toEqual([]);
      await withRegistryLock(file, async () => writeFileSync(`${file}.lock`, 'someone else'));
      expect(readFileSync(`${file}.lock`, 'utf8')).toBe('someone else');
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it('releases the lock when the work throws', async () => {
    const dir = mkdtempSync(join(tmpdir(), 'gvmarket-lock-'));
    const file = join(dir, 'installed.json');
    try {
      await expect(withRegistryLock(file, () => Promise.reject(new Error('boom')))).rejects.toThrow('boom');
      expect(readdirSync(dir)).toEqual([]);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});
