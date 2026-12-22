import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync, symlinkSync, chmodSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import type { Fetch } from '../generator/github.ts';
import { execArgument, installAppImage, installScript, removeAppImage } from './install.ts';
import { appImagePath, clientPaths, desktopPath, type ClientPaths } from './paths.ts';

let root: string;
let paths: ClientPaths;
let tmp: string;
beforeEach(() => {
  root = mkdtempSync(join(tmpdir(), 'gvmarket-inst-'));
  paths = clientPaths({}, root);
  tmp = join(root, 'tmp');
  mkdirSync(tmp);
});
afterEach(() => rmSync(root, { recursive: true, force: true }));

const download = (content = 'new') => {
  const file = join(tmp, `d-${Math.random()}`);
  writeFileSync(file, content, { mode: 0o600 });
  return file;
};
const icon: Fetch = async () => new Response('png');

describe('installAppImage', () => {
  it('installs the AppImage, the .desktop with marker and the icon', async () => {
    const file = download();
    const result = await installAppImage({ paths, id: 'demo', name: 'Demo', file, iconUrl: 'https://x.test/i.png', fetch: icon });
    expect(result.iconInstalled).toBe(true);
    expect(statSync(appImagePath(paths, 'demo')).mode & 0o777).toBe(0o755);
    expect(existsSync(file)).toBe(false);
    const desktop = readFileSync(desktopPath(paths, 'demo'), 'utf8');
    expect(desktop).toContain('[Desktop Entry]\nType=Application\nName=Demo\n');
    expect(desktop).toContain('X-Gvmarket-Id=demo\n');
    expect(desktop).toContain('Categories=Utility;');
    expect(desktop).toContain(`Icon=${join(paths.iconsDir, 'demo.png')}`);
  });

  it('succeeds without an icon when the icon download fails', async () => {
    const fetch: Fetch = async () => new Response('x', { status: 500 });
    const result = await installAppImage({ paths, id: 'demo', name: 'Demo', file: download(), iconUrl: 'https://x.test/i.png', fetch });
    expect(result.iconInstalled).toBe(false);
    expect(readFileSync(desktopPath(paths, 'demo'), 'utf8')).not.toContain('Icon=');
  });

  it('skips icons that are not png or svg, or too big', async () => {
    const a = await installAppImage({ paths, id: 'demo', name: 'D', file: download(), iconUrl: 'https://x.test/i.exe', fetch: icon });
    const big: Fetch = async () => new Response(new Uint8Array(1024 * 1024 + 1));
    const b = await installAppImage({ paths, id: 'demo', name: 'D', file: download(), iconUrl: 'https://x.test/i.svg', fetch: big });
    expect([a.iconInstalled, b.iconInstalled]).toEqual([false, false]);
    expect(existsSync(paths.iconsDir) ? readdirSync(paths.iconsDir) : []).toEqual([]);
  });

  it('does not overwrite a foreign .desktop and leaves the previous AppImage', async () => {
    mkdirSync(paths.applicationsDir, { recursive: true });
    mkdirSync(paths.desktopDir, { recursive: true });
    writeFileSync(appImagePath(paths, 'demo'), 'old');
    writeFileSync(desktopPath(paths, 'demo'), '[Desktop Entry]\nName=Mine\n');
    const file = download();
    await expect(installAppImage({ paths, id: 'demo', name: 'Demo', file })).rejects.toThrow('not made by gvmarket');
    expect(readFileSync(appImagePath(paths, 'demo'), 'utf8')).toBe('old');
    expect(readFileSync(desktopPath(paths, 'demo'), 'utf8')).toContain('Mine');
    expect(existsSync(file)).toBe(false);
  });

  it('replaces the previous version only when a new file arrives', async () => {
    await (await installAppImage({ paths, id: 'demo', name: 'Demo', file: download('v1') })).commit();
    await (await installAppImage({ paths, id: 'demo', name: 'Demo', file: download('v2') })).commit();
    expect(readFileSync(appImagePath(paths, 'demo'), 'utf8')).toBe('v2');
    expect(readdirSync(paths.applicationsDir)).toEqual(['demo.AppImage']);
  });

  it('does not overwrite an AppImage gvmarket did not install, unless the registry lists it', async () => {
    mkdirSync(paths.applicationsDir, { recursive: true });
    writeFileSync(appImagePath(paths, 'demo'), 'mine');
    const file = download();
    await expect(installAppImage({ paths, id: 'demo', name: 'Demo', file })).rejects.toThrow('not installed by gvmarket');
    expect(readFileSync(appImagePath(paths, 'demo'), 'utf8')).toBe('mine');
    expect(existsSync(file)).toBe(false);
    const result = await installAppImage({ paths, id: 'demo', name: 'Demo', file: download('new'), owned: true });
    await result.commit();
    expect(readFileSync(appImagePath(paths, 'demo'), 'utf8')).toBe('new');
  });

  it('undo restores the previous version, or removes everything on a first install', async () => {
    const first = await installAppImage({ paths, id: 'demo', name: 'Demo', file: download('v1') });
    await first.undo();
    expect(existsSync(appImagePath(paths, 'demo'))).toBe(false);
    expect(existsSync(desktopPath(paths, 'demo'))).toBe(false);
    await (await installAppImage({ paths, id: 'demo', name: 'Demo', file: download('v1') })).commit();
    const second = await installAppImage({ paths, id: 'demo', name: 'Demo', file: download('v2'), owned: true });
    await second.undo();
    expect(readFileSync(appImagePath(paths, 'demo'), 'utf8')).toBe('v1');
    expect(readdirSync(paths.applicationsDir)).toEqual(['demo.AppImage']);
  });

  // Linux only: PATH_MAX is what makes the name of the backup, and not the one of the AppImage, too long.
  it.runIf(process.platform === 'linux')('keeps the previous version when it cannot be set aside', async () => {
    let home = root;
    // <home>/Desktop/galivelop-apps is 4070 long: demo.AppImage fits in PATH_MAX and the backup does not.
    while (4047 - home.length > 202) home = join(home, 'a'.repeat(200));
    home = join(home, 'a'.repeat(4047 - home.length - 1));
    const deep = clientPaths({ XDG_DATA_HOME: join(root, 'data') }, home);
    mkdirSync(deep.applicationsDir, { recursive: true });
    writeFileSync(appImagePath(deep, 'demo'), 'old');
    const file = download();
    await expect(installAppImage({ paths: deep, id: 'demo', name: 'D', file, owned: true })).rejects.toThrow('ENAMETOOLONG');
    expect(readFileSync(appImagePath(deep, 'demo'), 'utf8')).toBe('old');
    expect(existsSync(file)).toBe(false);
    expect(existsSync(desktopPath(deep, 'demo'))).toBe(false);
  });

  it('asks for the icon before setting the previous version aside', async () => {
    await (await installAppImage({ paths, id: 'demo', name: 'Demo', file: download('v1') })).commit();
    let seen: unknown;
    const spy: Fetch = async () => {
      seen = [readdirSync(paths.applicationsDir), readFileSync(appImagePath(paths, 'demo'), 'utf8')];
      return new Response('png');
    };
    await installAppImage({ paths, id: 'demo', name: 'Demo', file: download('v2'), iconUrl: 'https://x.test/i.png', fetch: spy });
    expect(seen).toEqual([['demo.AppImage'], 'v1']);
  });

  it('gives up on an icon that stalls', async () => {
    const stalled: Fetch = async (_url, init) =>
      new Response(new ReadableStream({ start: (c) => init?.signal?.addEventListener('abort', () => c.error(init.signal?.reason)) }));
    const result = await installAppImage({ paths, id: 'demo', name: 'D', file: download(), iconUrl: 'https://x.test/i.png', fetch: stalled, iconTimeoutMs: 50 });
    expect(result.iconInstalled).toBe(false);
  });

  it('undo puts the previous icon back, or removes the new one on a first install', async () => {
    const serving = (body: string): Fetch => async () => new Response(body);
    const run = (body: string) => installAppImage({ paths, id: 'demo', name: 'D', file: download(), iconUrl: 'https://x.test/i.png', fetch: serving(body), owned: true });
    const icon = join(paths.iconsDir, 'demo.png');
    await (await run('one')).undo();
    expect(existsSync(icon)).toBe(false);
    await (await run('one')).commit();
    await (await run('two')).undo();
    expect(readFileSync(icon, 'utf8')).toBe('one');
    // The same when the install itself fails after the icon was written.
    chmodSync(paths.desktopDir, 0o500);
    try {
      await expect(run('three')).rejects.toThrow('EACCES');
    } finally {
      chmodSync(paths.desktopDir, 0o700);
    }
    expect(readFileSync(icon, 'utf8')).toBe('one');
  });

  it('refuses a folder where the AppImage goes, although the registry lists the id', async () => {
    mkdirSync(appImagePath(paths, 'demo'), { recursive: true });
    writeFileSync(join(appImagePath(paths, 'demo'), 'mine'), 'mine');
    const file = download();
    await expect(installAppImage({ paths, id: 'demo', name: 'D', file, owned: true })).rejects.toThrow('not installed by gvmarket');
    expect(readdirSync(paths.applicationsDir)).toEqual(['demo.AppImage']);
    expect(readdirSync(appImagePath(paths, 'demo'))).toEqual(['mine']);
    expect(existsSync(file)).toBe(false);
    await removeAppImage(paths, 'demo');
    expect(readdirSync(appImagePath(paths, 'demo'))).toEqual(['mine']);
  });

  it('an update leaves a foreign file in ~/Applications', async () => {
    await (await installAppImage({ paths, id: 'demo', name: 'D', file: download('v1') })).commit();
    mkdirSync(paths.oldApplicationsDir);
    writeFileSync(join(paths.oldApplicationsDir, 'demo.AppImage'), 'mine');
    await (await installAppImage({ paths, id: 'demo', name: 'D', file: download('v2'), owned: true })).commit();
    expect(readFileSync(join(paths.oldApplicationsDir, 'demo.AppImage'), 'utf8')).toBe('mine');
  });

  it('an update keeps the only copy when ~/Applications is a link to the new folder', async () => {
    await (await installAppImage({ paths, id: 'demo', name: 'D', file: download('v1') })).commit();
    symlinkSync(paths.applicationsDir, paths.oldApplicationsDir);
    await (await installAppImage({ paths, id: 'demo', name: 'D', file: download('v2'), owned: true })).commit();
    expect(readFileSync(appImagePath(paths, 'demo'), 'utf8')).toBe('v2');
  });

  it('rejects an invalid id', async () => {
    await expect(installAppImage({ paths, id: '../x', name: 'D', file: download() })).rejects.toThrow('not a valid product id');
  });
});

describe('execArgument', () => {
  it('quotes and escapes per the Desktop Entry spec', () => {
    expect(execArgument('/a b/c')).toBe('"/a b/c"');
    expect(execArgument('/a"b$c`d%e')).toBe('"/a\\\\"b\\\\$c\\\\`d%%e"');
  });
});

describe('installScript', () => {
  it('keeps the script executable under scripts/<id>', async () => {
    const target = await installScript({ paths, id: 'demo', file: download('#!/bin/sh'), name: 'install.sh' });
    expect(target).toBe(join(paths.dataDir, 'scripts', 'demo', 'install.sh'));
    expect(statSync(target).mode & 0o777).toBe(0o755);
  });

  it('rejects a name with a path and removes the file', async () => {
    const file = download();
    await expect(installScript({ paths, id: 'demo', file, name: '../x.sh' })).rejects.toThrow('not a plain file name');
    expect(existsSync(file)).toBe(false);
  });
});

describe('removeAppImage', () => {
  it('removes only what the id determines', async () => {
    await installAppImage({ paths, id: 'demo', name: 'Demo', file: download(), iconUrl: 'https://x.test/i.png', fetch: icon });
    await installAppImage({ paths, id: 'demo-two', name: 'Two', file: download(), iconUrl: 'https://x.test/i.png', fetch: icon });
    await removeAppImage(paths, 'demo');
    expect(existsSync(appImagePath(paths, 'demo'))).toBe(false);
    expect(existsSync(desktopPath(paths, 'demo'))).toBe(false);
    expect(readdirSync(paths.iconsDir)).toEqual(['demo-two.png']);
    expect(existsSync(appImagePath(paths, 'demo-two'))).toBe(true);
    expect(existsSync(desktopPath(paths, 'demo-two'))).toBe(true);
  });

  it('keeps a foreign .desktop and tolerates missing files', async () => {
    await removeAppImage(paths, 'demo');
    mkdirSync(paths.desktopDir, { recursive: true });
    writeFileSync(desktopPath(paths, 'demo'), '[Desktop Entry]\nName=Mine\n');
    await removeAppImage(paths, 'demo');
    expect(existsSync(desktopPath(paths, 'demo'))).toBe(true);
  });
});
