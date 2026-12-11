// Puts a downloaded file where gvmarket keeps it. Every destination is computed from the id; a failure leaves the previous version alone.
import { randomBytes } from 'node:crypto';
import { chmod, copyFile, mkdir, readdir, readFile, rename, rm, writeFile } from 'node:fs/promises';
import { basename, dirname, join } from 'node:path';
import type { Fetch } from '../generator/github.ts';
import { appImagePath, desktopPath, iconPath, type ClientPaths } from './paths.ts';
import { httpsGet } from './https.ts';

export const MARKER = 'X-Gvmarket-Id';
export const MAX_ICON_BYTES = 1024 * 1024;

export interface InstallAppImageOptions {
  paths: ClientPaths;
  id: string;
  name: string;
  /** The verified temporary file from downloadAsset. */
  file: string;
  iconUrl?: string;
  fetch?: Fetch;
}

export interface Installed {
  appImage: string;
  desktop: string;
  iconInstalled: boolean;
}

/** Moves `from` to `to` with `mode`, atomically: a copy across devices goes through a sibling temporary file. */
async function place(from: string, to: string, mode: number): Promise<void> {
  await mkdir(dirname(to), { recursive: true });
  await chmod(from, mode);
  try {
    await rename(from, to);
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code !== 'EXDEV') throw error;
    const sibling = join(dirname(to), `.gvmarket-${randomBytes(8).toString('hex')}.part`);
    try {
      await copyFile(from, sibling);
      await chmod(sibling, mode);
      await rename(sibling, to);
    } catch (copyError) {
      await rm(sibling, { force: true });
      throw copyError;
    }
    await rm(from, { force: true });
  }
}

/** A path as one Exec argument: quoted, with the characters the Desktop Entry spec lists escaped, then the string escape of backslashes. */
export function execArgument(path: string): string {
  const quoted = `"${path.replace(/["`$\\]/g, '\\$&')}"`.replace(/%/g, '%%');
  return quoted.replace(/\\/g, '\\\\');
}

/** A localestring value: backslash, and the line breaks, escaped. */
const text = (value: string): string => value.replace(/\\/g, '\\\\').replace(/\n/g, '\\n').replace(/\r/g, '\\r').replace(/\t/g, '\\t');

export function desktopEntry(id: string, name: string, appImage: string, icon?: string): string {
  return [
    '[Desktop Entry]',
    'Type=Application',
    `Name=${text(name)}`,
    `Exec=${execArgument(appImage)}`,
    ...(icon ? [`Icon=${text(icon)}`] : []),
    'Categories=Utility;',
    `${MARKER}=${id}`,
    '',
  ].join('\n');
}

async function ownDesktop(file: string, id: string): Promise<boolean | undefined> {
  let content: string;
  try {
    content = await readFile(file, 'utf8');
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === 'ENOENT') return undefined;
    throw error;
  }
  return content.split('\n').includes(`${MARKER}=${id}`);
}

async function installIcon(paths: ClientPaths, id: string, url: string, fetch?: Fetch): Promise<string | undefined> {
  try {
    const extension = /\.(png|svg)$/i.exec(new URL(url).pathname)?.[1]?.toLowerCase();
    if (!extension) return undefined;
    const response = await httpsGet(url, { fetch });
    if (!response.ok || !response.body) return undefined;
    const chunks: Uint8Array[] = [];
    let bytes = 0;
    for await (const chunk of response.body as unknown as AsyncIterable<Uint8Array>) {
      bytes += chunk.length;
      if (bytes > MAX_ICON_BYTES) {
        await response.body.cancel().catch(() => undefined);
        return undefined;
      }
      chunks.push(chunk);
    }
    const target = iconPath(paths, id, extension);
    await mkdir(paths.iconsDir, { recursive: true });
    const temporary = join(paths.iconsDir, `.gvmarket-${randomBytes(8).toString('hex')}.part`);
    try {
      await writeFile(temporary, Buffer.concat(chunks), { mode: 0o644 });
      await rename(temporary, target);
    } catch (error) {
      await rm(temporary, { force: true });
      throw error;
    }
    return target;
  } catch {
    return undefined;
  }
}

export async function installAppImage(options: InstallAppImageOptions): Promise<Installed> {
  const { paths, id, name, file } = options;
  const appImage = appImagePath(paths, id);
  const desktop = desktopPath(paths, id);
  if ((await ownDesktop(desktop, id)) === false) {
    await rm(file, { force: true });
    throw new Error(`${desktop}: exists and was not made by gvmarket; not overwriting it`);
  }
  try {
    await place(file, appImage, 0o755);
  } catch (error) {
    await rm(file, { force: true });
    throw error;
  }
  const icon = options.iconUrl ? await installIcon(paths, id, options.iconUrl, options.fetch) : undefined;
  await mkdir(paths.desktopDir, { recursive: true });
  const temporary = join(paths.desktopDir, `.gvmarket-${randomBytes(8).toString('hex')}.part`);
  try {
    await writeFile(temporary, desktopEntry(id, name, appImage, icon), { mode: 0o644 });
    await rename(temporary, desktop);
  } catch (error) {
    await rm(temporary, { force: true });
    throw error;
  }
  return { appImage, desktop, iconInstalled: icon !== undefined };
}

export interface InstallScriptOptions {
  paths: ClientPaths;
  id: string;
  /** The verified temporary file from downloadAsset. */
  file: string;
  /** The asset name; only its last path segment is used. */
  name: string;
}

/** Keeps the script at `<dataDir>/scripts/<id>/<name>`, executable. Running it is up to the caller. */
export async function installScript(options: InstallScriptOptions): Promise<string> {
  const { paths, id, file, name } = options;
  try {
    if (!name || name !== basename(name) || name === '.' || name === '..') throw new Error(`script name '${name}': not a plain file name`);
    appImagePath(paths, id); // validates the id
    const target = join(paths.dataDir, 'scripts', id, name);
    await place(file, target, 0o755);
    return target;
  } catch (error) {
    await rm(file, { force: true });
    throw error;
  }
}

/** Deletes only what the id determines; the .desktop only when it carries the marker. Missing files are fine. */
export async function removeAppImage(paths: ClientPaths, id: string): Promise<void> {
  await rm(appImagePath(paths, id), { force: true });
  const desktop = desktopPath(paths, id);
  if ((await ownDesktop(desktop, id)) === true) await rm(desktop, { force: true });
  let names: string[] = [];
  try {
    names = await readdir(paths.iconsDir);
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code !== 'ENOENT') throw error;
  }
  for (const name of names) {
    if (/^[a-z0-9]{1,5}$/.test(name.slice(id.length + 1)) && name.startsWith(`${id}.`)) await rm(join(paths.iconsDir, name), { force: true });
  }
}
