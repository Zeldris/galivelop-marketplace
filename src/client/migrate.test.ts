// Decision 41: AppImages live in ~/Desktop/galivelop-apps; the installs made in ~/Applications are moved there.
import { createHash } from 'node:crypto';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { CatalogProduct } from '../data/types.ts';
import { install, remove, update, type Deps } from './commands.ts';
import { desktopEntry } from './install.ts';
import { appImagePath, clientPaths, desktopPath, oldAppImagePath, type ClientPaths } from './paths.ts';
import { readRegistry, writeRegistry, type RegistryType } from './registry.ts';

/** When set, `link` fails as it does between two file systems. */
const fs = vi.hoisted(() => ({ exdev: false, linked: 0 }));
vi.mock('node:fs/promises', async (importOriginal) => {
  const real = await importOriginal<typeof import('node:fs/promises')>();
  return {
    ...real,
    link: async (from: string, to: string) => {
      fs.linked++;
      if (fs.exdev) throw Object.assign(new Error('EXDEV'), { code: 'EXDEV' });
      return real.link(from, to);
    },
  };
});

let root: string;
let paths: ClientPaths;
let out: string;
let err: string;
beforeEach(() => {
  root = mkdtempSync(join(tmpdir(), 'gvmarket-mig-'));
  paths = clientPaths({}, root);
  out = '';
  err = '';
  fs.exdev = false;
  fs.linked = 0;
});
afterEach(() => rmSync(root, { recursive: true, force: true }));

const deps = (): Deps => ({
  env: { LANG: 'en_US.UTF-8' },
  home: root,
  fetch: async () => new Response('bits'),
  stdout: (value) => void (out += value),
  stderr: (value) => void (err += value),
  confirm: async () => true,
  isTTY: true,
  runScript: async () => 0,
  hasCommand: async () => false,
  capture: async () => ({ code: 1, stdout: '' }),
  platform: 'linux-x64',
  runInstaller: async () => 0,
  uninstallString: async () => ({ kind: 'unknown' }),
});

function catalog(tag = 'v1', ids = ['demo']): string {
  const file = join(root, 'catalog.json');
  const products: CatalogProduct[] = ids.map((id) => ({
    repo: 'o/r',
    id,
    name: id.toUpperCase(),
    description: { es: 'd', gl: 'd', en: 'd' },
    icon: 'https://x.test/i.png',
    license: 'MIT',
    website: 'https://x.test',
    version: tag.slice(1),
    tag,
    publishedAt: '2026-01-01',
    releaseUrl: 'https://x.test/rel',
    platforms: {
      'linux-x64': [{ type: 'appimage', asset: { name: 'a.AppImage', url: 'https://x.test/a', size: 4, sha256: createHash('sha256').update('bits').digest('hex') } }],
    },
  }));
  writeFileSync(file, JSON.stringify({ schemaVersion: 1, beta: true, generatedAt: 'now', products }));
  return file;
}

const register = (ids: string[] = ['demo'], type: RegistryType = 'appimage') =>
  writeRegistry(paths.registry, {
    schemaVersion: 1,
    products: ids.map((id) => ({ id, type, version: '1', tag: 'v1', installedAt: 'x' })),
  });

/** What an earlier gvmarket left: the AppImage in ~/Applications and a menu entry pointing at it. */
async function oldInstall(ids: string[] = ['demo']): Promise<void> {
  await register(ids);
  mkdirSync(paths.oldApplicationsDir, { recursive: true });
  mkdirSync(paths.desktopDir, { recursive: true });
  for (const id of ids) {
    writeFileSync(oldAppImagePath(paths, id), 'old!', { mode: 0o755 });
    writeFileSync(desktopPath(paths, id), desktopEntry(id, 'My Name', oldAppImagePath(paths, id), '/icons/x.png'));
  }
}

const read = (file: string) => readFileSync(file, 'utf8');
const newFiles = () => (existsSync(paths.applicationsDir) ? readdirSync(paths.applicationsDir).sort() : []);
const pointsAt = (file: string, id = 'demo') => expect(read(desktopPath(paths, id))).toContain(`Exec="${file}"\n`);
const expectOld = () => {
  expect(read(oldAppImagePath(paths, 'demo'))).toBe('old!');
  pointsAt(oldAppImagePath(paths, 'demo'));
};
const expectMoved = (content = 'old!') => {
  expect(read(appImagePath(paths, 'demo'))).toBe(content);
  expect(existsSync(oldAppImagePath(paths, 'demo'))).toBe(false);
  pointsAt(appImagePath(paths, 'demo'));
};

describe('a new install', () => {
  it('goes to ~/Desktop/galivelop-apps, created if missing, and nothing to ~/Applications', async () => {
    expect(await install('demo', deps(), { catalog: catalog() })).toBe(0);
    expect(read(join(root, 'Desktop', 'galivelop-apps', 'demo.AppImage'))).toBe('bits');
    expect(newFiles()).toEqual(['demo.AppImage']);
    expect(existsSync(paths.oldApplicationsDir)).toBe(false);
  });
});

describe('update moves what was installed in ~/Applications', () => {
  it('moves an up-to-date product, rewrites Exec, keeps name and icon, says so and keeps the folder', async () => {
    await oldInstall();
    expect(await update(undefined, deps(), { catalog: catalog() })).toBe(0);
    expectMoved();
    expect(read(desktopPath(paths, 'demo'))).toContain('Name=My Name\n');
    expect(read(desktopPath(paths, 'demo'))).toContain('Icon=/icons/x.png\n');
    expect(out).toContain(`Moved 'demo' from ${oldAppImagePath(paths, 'demo')} to ${appImagePath(paths, 'demo')}.`);
    expect(out).toContain('up to date');
    expect(newFiles()).toEqual(['demo.AppImage']);
    expect(readdirSync(paths.oldApplicationsDir)).toEqual([]);
    expect(readdirSync(paths.desktopDir)).toEqual(['gvmarket-demo.desktop']);
  });

  it('with an id moves only that one', async () => {
    await oldInstall(['demo', 'other']);
    expect(await update('demo', deps(), { catalog: catalog('v1', ['demo', 'other']) })).toBe(0);
    expectMoved();
    expect(existsSync(oldAppImagePath(paths, 'other'))).toBe(true);
    expect(existsSync(appImagePath(paths, 'other'))).toBe(false);
  });

  it('moves a product that is no longer in the catalog', async () => {
    await oldInstall();
    expect(await update(undefined, deps(), { catalog: catalog('v1', []) })).toBe(1);
    expect(err).toContain("'demo' is not in the catalog");
    expectMoved();
  });

  it('moves and then updates an outdated one, leaving a single file', async () => {
    await oldInstall();
    expect(await update(undefined, deps(), { catalog: catalog('v2') })).toBe(0);
    expectMoved('bits');
    expect(newFiles()).toEqual(['demo.AppImage']);
  });

  it('works across devices, leaving no temporary file', async () => {
    await oldInstall();
    fs.exdev = true;
    expect(await update(undefined, deps(), { catalog: catalog() })).toBe(0);
    expect(fs.linked).toBeGreaterThan(0);
    expectMoved();
    expect(newFiles()).toEqual(['demo.AppImage']);
  });

  it('a second run does nothing', async () => {
    await oldInstall();
    await update(undefined, deps(), { catalog: catalog() });
    out = '';
    expect(await update(undefined, deps(), { catalog: catalog() })).toBe(0);
    expect(out).not.toContain('Moved');
    expectMoved();
  });

  it('a missing old file is not an error', async () => {
    await oldInstall();
    rmSync(oldAppImagePath(paths, 'demo'));
    expect(await update(undefined, deps(), { catalog: catalog() })).toBe(0);
    expect([err, out.includes('Moved')]).toEqual(['', false]);
  });

  it('finishes a move that was interrupted before the old file was deleted', async () => {
    await oldInstall();
    mkdirSync(paths.applicationsDir, { recursive: true });
    writeFileSync(appImagePath(paths, 'demo'), 'old!');
    expect(await update(undefined, deps(), { catalog: catalog() })).toBe(0);
    expectMoved();
  });

  it('does not move what the registry does not list as an AppImage', async () => {
    await oldInstall();
    await register(['demo'], 'script');
    await update(undefined, deps(), { catalog: catalog('v1', []) });
    expectOld();
    expect(newFiles()).toEqual([]);
  });

  it.each(['v1', 'v2'])('never overwrites a foreign file at the destination (catalog %s): error, both stay', async (tag) => {
    await oldInstall();
    mkdirSync(paths.applicationsDir, { recursive: true });
    writeFileSync(appImagePath(paths, 'demo'), 'mine');
    expect(await update(undefined, deps(), { catalog: catalog(tag) })).toBe(1);
    expect(err).toContain(`${appImagePath(paths, 'demo')}: exists and was not installed by gvmarket`);
    expect(read(appImagePath(paths, 'demo'))).toBe('mine');
    expectOld();
  });

  it('leaves everything alone, with an error, when the menu entry is not gvmarket’s', async () => {
    await oldInstall();
    writeFileSync(desktopPath(paths, 'demo'), `[Desktop Entry]\nExec="${oldAppImagePath(paths, 'demo')}"\n`);
    expect(await update(undefined, deps(), { catalog: catalog() })).toBe(1);
    expect(err).toContain('was not made by gvmarket');
    expectOld();
    expect(newFiles()).toEqual([]);
  });

  it.each([false, true])('a failure leaves the old install working (across devices: %s)', async (exdev) => {
    await oldInstall();
    fs.exdev = exdev;
    chmodSync(paths.desktopDir, 0o500);
    try {
      expect(await update(undefined, deps(), { catalog: catalog() })).toBe(1);
    } finally {
      chmodSync(paths.desktopDir, 0o700);
    }
    expect(err).toContain('Error:');
    expectOld();
    expect(newFiles()).toEqual([]);
  });

  it('does not delete the only copy when ~/Applications is a link to the new folder', async () => {
    await register();
    mkdirSync(paths.applicationsDir, { recursive: true });
    symlinkSync(paths.applicationsDir, paths.oldApplicationsDir);
    mkdirSync(paths.desktopDir, { recursive: true });
    writeFileSync(appImagePath(paths, 'demo'), 'old!');
    writeFileSync(desktopPath(paths, 'demo'), desktopEntry('demo', 'D', oldAppImagePath(paths, 'demo')));
    expect(await update(undefined, deps(), { catalog: catalog() })).toBe(0);
    expect(read(appImagePath(paths, 'demo'))).toBe('old!');
    pointsAt(appImagePath(paths, 'demo'));
  });

  it('a failure keeps the only copy when ~/Applications is a link to the new folder', async () => {
    await register();
    mkdirSync(paths.applicationsDir, { recursive: true });
    symlinkSync(paths.applicationsDir, paths.oldApplicationsDir);
    mkdirSync(paths.desktopDir, { recursive: true });
    writeFileSync(appImagePath(paths, 'demo'), 'old!');
    writeFileSync(desktopPath(paths, 'demo'), desktopEntry('demo', 'D', oldAppImagePath(paths, 'demo')));
    chmodSync(paths.desktopDir, 0o500);
    try {
      expect(await update(undefined, deps(), { catalog: catalog() })).toBe(1);
    } finally {
      chmodSync(paths.desktopDir, 0o700);
    }
    expect(read(appImagePath(paths, 'demo'))).toBe('old!');
  });

  it('leaves a file put in ~/Applications after the move, on update and on remove', async () => {
    await oldInstall();
    await update(undefined, deps(), { catalog: catalog() });
    writeFileSync(oldAppImagePath(paths, 'demo'), 'mine');
    expect(await update(undefined, deps(), { catalog: catalog() })).toBe(0);
    expect(read(oldAppImagePath(paths, 'demo'))).toBe('mine');
    expect(await remove('demo', deps())).toBe(0);
    expect(read(oldAppImagePath(paths, 'demo'))).toBe('mine');
    expect(existsSync(appImagePath(paths, 'demo'))).toBe(false);
  });
});

describe('install over an install in ~/Applications', () => {
  it('leaves a single copy, in the new folder', async () => {
    await oldInstall();
    expect(await install('demo', deps(), { catalog: catalog() })).toBe(0);
    expectMoved('bits');
    expect(newFiles()).toEqual(['demo.AppImage']);
  });

  it('refuses a foreign file in the new folder although the registry lists the id', async () => {
    await oldInstall();
    mkdirSync(paths.applicationsDir, { recursive: true });
    writeFileSync(appImagePath(paths, 'demo'), 'mine');
    expect(await install('demo', deps(), { catalog: catalog() })).toBe(1);
    expect(err).toContain('not installed by gvmarket');
    expect(read(appImagePath(paths, 'demo'))).toBe('mine');
    expectOld();
  });

  it('a registry that cannot be written puts the menu entry back on the old file', async () => {
    await oldInstall();
    mkdirSync(join(paths.dataDir, 'tmp'));
    chmodSync(paths.dataDir, 0o500);
    try {
      expect(await install('demo', deps(), { catalog: catalog('v2') })).toBe(1);
    } finally {
      chmodSync(paths.dataDir, 0o700);
    }
    expectOld();
    expect(newFiles()).toEqual([]);
  });
});

describe('remove of an install in ~/Applications', () => {
  it('removes the old file too', async () => {
    await oldInstall();
    expect(await remove('demo', deps())).toBe(0);
    expect(existsSync(oldAppImagePath(paths, 'demo'))).toBe(false);
    expect(existsSync(desktopPath(paths, 'demo'))).toBe(false);
    expect((await readRegistry(paths.registry)).products).toEqual([]);
    expect(existsSync(paths.oldApplicationsDir)).toBe(true);
  });

  it('keeps a foreign file in the new folder', async () => {
    await oldInstall();
    mkdirSync(paths.applicationsDir, { recursive: true });
    writeFileSync(appImagePath(paths, 'demo'), 'mine');
    expect(await remove('demo', deps())).toBe(0);
    expect(read(appImagePath(paths, 'demo'))).toBe('mine');
    expect(existsSync(oldAppImagePath(paths, 'demo'))).toBe(false);
  });
});

describe('two different files and no menu entry', () => {
  const both = async (currentContent = 'bits') => {
    await register();
    mkdirSync(paths.oldApplicationsDir, { recursive: true });
    mkdirSync(paths.applicationsDir, { recursive: true });
    writeFileSync(oldAppImagePath(paths, 'demo'), 'mine');
    writeFileSync(appImagePath(paths, 'demo'), currentContent);
  };
  const untouched = () => {
    expect(read(oldAppImagePath(paths, 'demo'))).toBe('mine');
    expect(read(appImagePath(paths, 'demo'))).toBe('bits');
  };

  it('remove keeps both and says so', async () => {
    await both();
    expect(await remove('demo', deps())).toBe(0);
    untouched();
    expect(err).toContain('Both files were kept');
  });

  it('update touches neither and names both', async () => {
    await both();
    expect(await update(undefined, { ...deps() }, { catalog: catalog('v2') })).toBe(1);
    untouched();
    expect(err).toContain(`${appImagePath(paths, 'demo')} and ${oldAppImagePath(paths, 'demo')}`);
  });

  it('install touches neither', async () => {
    await both();
    expect(await install('demo', deps(), { catalog: catalog('v2') })).toBe(1);
    untouched();
  });
});
