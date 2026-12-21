// Where gvmarket keeps things. Every path of a product is computed from its id, never read from the registry.
import { isAbsolute, join } from 'node:path';
import type { Platform } from '../data/types.ts';
import { isValidId } from './catalog.ts';

export interface ClientPaths {
  /** Linux: `$XDG_DATA_HOME/gvmarket`, or `~/.local/share/gvmarket`. Windows: `%LOCALAPPDATA%\gvmarket` (decision 40). */
  dataDir: string;
  /** `<dataDir>/installed.json` */
  registry: string;
  /** `<dataDir>/icons` */
  iconsDir: string;
  /** `~/Desktop/galivelop-apps`: the AppImages of every Galivelop app, a literal path (`P-8xgbng`, decision 41). */
  applicationsDir: string;
  /** `~/Applications`: where AppImages went before decision 41; `update` moves them out of it. Never deleted. */
  oldApplicationsDir: string;
  /** `$XDG_DATA_HOME/applications`, or `~/.local/share/applications`. */
  desktopDir: string;
}

/**
 * `home` and `XDG_DATA_HOME` come from the environment; a relative `XDG_DATA_HOME` is ignored, as the XDG spec says.
 * On Windows the data folder is `LOCALAPPDATA` (or `<home>\AppData\Local` when it is not absolute); the paths of
 * AppImages and menu entries are not used there.
 */
export function clientPaths(env: Record<string, string | undefined>, home: string, platform: Platform = 'linux-x64'): ClientPaths {
  if (!home || !isAbsolute(home)) throw new Error(`home folder '${home}': not an absolute path`);
  const xdg = platform === 'windows-x64' ? env.LOCALAPPDATA : env.XDG_DATA_HOME;
  const fallback = platform === 'windows-x64' ? join(home, 'AppData', 'Local') : join(home, '.local', 'share');
  const dataHome = xdg && isAbsolute(xdg) ? xdg : fallback;
  const dataDir = join(dataHome, 'gvmarket');
  return {
    dataDir,
    registry: join(dataDir, 'installed.json'),
    iconsDir: join(dataDir, 'icons'),
    applicationsDir: join(home, 'Desktop', 'galivelop-apps'),
    oldApplicationsDir: join(home, 'Applications'),
    desktopDir: join(dataHome, 'applications'),
  };
}

function checked(id: string): string {
  if (!isValidId(id)) throw new Error(`'${id}': not a valid product id`);
  return id;
}

/** `~/Desktop/galivelop-apps/<id>.AppImage` */
export const appImagePath = (paths: ClientPaths, id: string): string => join(paths.applicationsDir, `${checked(id)}.AppImage`);

/** `~/Applications/<id>.AppImage`, the place of the installs made before decision 41. */
export const oldAppImagePath = (paths: ClientPaths, id: string): string => join(paths.oldApplicationsDir, `${checked(id)}.AppImage`);

/** `<desktopDir>/gvmarket-<id>.desktop` */
export const desktopPath = (paths: ClientPaths, id: string): string => join(paths.desktopDir, `gvmarket-${checked(id)}.desktop`);

/** `<iconsDir>/<id>.<extension>`; the extension is a short lowercase word (`png`, `svg`). */
export function iconPath(paths: ClientPaths, id: string, extension: string): string {
  if (!/^[a-z0-9]{1,5}$/.test(extension)) throw new Error(`icon extension '${extension}': not allowed`);
  return join(paths.iconsDir, `${checked(id)}.${extension}`);
}
