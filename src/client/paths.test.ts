import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { appImagePath, clientPaths, desktopPath, iconPath, oldAppImagePath } from './paths.ts';

describe('clientPaths', () => {
  it('uses ~/.local/share without XDG_DATA_HOME', () => {
    expect(clientPaths({}, '/x/ana')).toEqual({
      dataDir: '/x/ana/.local/share/gvmarket',
      registry: '/x/ana/.local/share/gvmarket/installed.json',
      iconsDir: '/x/ana/.local/share/gvmarket/icons',
      applicationsDir: '/x/ana/Desktop/galivelop-apps',
      oldApplicationsDir: '/x/ana/Applications',
      desktopDir: '/x/ana/.local/share/applications',
    });
  });

  it('follows an absolute XDG_DATA_HOME, but AppImages stay in ~/Desktop/galivelop-apps', () => {
    const paths = clientPaths({ XDG_DATA_HOME: '/data' }, '/x/ana');
    expect(paths.registry).toBe('/data/gvmarket/installed.json');
    expect(paths.iconsDir).toBe('/data/gvmarket/icons');
    expect(paths.desktopDir).toBe('/data/applications');
    expect(paths.applicationsDir).toBe('/x/ana/Desktop/galivelop-apps');
  });

  it.each(['', 'relative/data'])('ignores XDG_DATA_HOME %j, as the XDG spec says', (xdg) => {
    expect(clientPaths({ XDG_DATA_HOME: xdg }, '/x/ana').dataDir).toBe('/x/ana/.local/share/gvmarket');
  });

  it.each(['', 'ana'])('fails with home %j', (home) => {
    expect(() => clientPaths({}, home)).toThrow('not an absolute path');
  });
});

describe('product paths', () => {
  const paths = clientPaths({}, '/x/ana');

  it('are computed from the id', () => {
    expect(appImagePath(paths, 'demo')).toBe('/x/ana/Desktop/galivelop-apps/demo.AppImage');
    expect(oldAppImagePath(paths, 'demo')).toBe('/x/ana/Applications/demo.AppImage');
    expect(desktopPath(paths, 'demo')).toBe('/x/ana/.local/share/applications/gvmarket-demo.desktop');
    expect(iconPath(paths, 'demo', 'svg')).toBe('/x/ana/.local/share/gvmarket/icons/demo.svg');
  });

  it.each(['../x', 'a/b', '', 'Demo', 'brand'])('refuse the id %j', (id) => {
    expect(() => appImagePath(paths, id)).toThrow('not a valid product id');
    expect(() => desktopPath(paths, id)).toThrow('not a valid product id');
    expect(() => iconPath(paths, id, 'png')).toThrow('not a valid product id');
  });

  it.each(['', 'svg/..', 'PNG', 'toolong'])('refuse the icon extension %j', (extension) => {
    expect(() => iconPath(paths, 'demo', extension)).toThrow('not allowed');
  });
});

describe('clientPaths on Windows', () => {
  it('uses LOCALAPPDATA, else <home>/AppData/Local, and ignores XDG_DATA_HOME', () => {
    expect(clientPaths({ LOCALAPPDATA: '/data/local', XDG_DATA_HOME: '/xdg' }, '/x/ana', 'windows-x64').dataDir).toBe(join('/data/local', 'gvmarket'));
    expect(clientPaths({ LOCALAPPDATA: 'relative' }, '/x/ana', 'windows-x64').dataDir).toBe(join('/x/ana', 'AppData', 'Local', 'gvmarket'));
  });
});
