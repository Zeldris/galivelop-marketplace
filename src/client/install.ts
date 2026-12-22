// Puts a downloaded file where gvmarket keeps it. Every destination is computed from the id; a failure leaves the previous version alone.
import { randomBytes } from 'node:crypto';
import { chmod, copyFile, link, lstat, mkdir, readdir, readFile, realpath, rename, rm, writeFile } from 'node:fs/promises';
import { basename, dirname, join } from 'node:path';
import type { Fetch } from '../generator/github.ts';
import { appImagePath, desktopPath, iconPath, oldAppImagePath, type ClientPaths } from './paths.ts';
import { httpsGet } from './https.ts';

export const MARKER = 'X-Gvmarket-Id';
export const MAX_ICON_BYTES = 1024 * 1024;
/** The whole icon request: it is optional, and a stalled answer must not hold the install. */
export const ICON_TIMEOUT_MS = 30_000;

export interface InstallAppImageOptions {
  paths: ClientPaths;
  id: string;
  name: string;
  /** The verified temporary file from downloadAsset. */
  file: string;
  iconUrl?: string;
  fetch?: Fetch;
  iconTimeoutMs?: number;
  /** The registry lists this id as an AppImage: what gvmarket left (see `lookAt`) may be replaced, and removed from ~/Applications. */
  owned?: boolean;
}

export interface Installed {
  appImage: string;
  desktop: string;
  iconInstalled: boolean;
  /** Drops the backup of the previous version and the copy left in ~/Applications; call it once the registry is written. */
  commit: () => Promise<void>;
  /** Puts the previous version back (or removes the new files on a first install); call it if what follows fails. */
  undo: () => Promise<void>;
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

async function readIfThere(file: string): Promise<string | undefined> {
  try {
    return await readFile(file, 'utf8');
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === 'ENOENT') return undefined;
    throw error;
  }
}

const isOwnDesktop = (content: string, id: string): boolean => content.split('\n').includes(`${MARKER}=${id}`);

const entryOf = (file: string) =>
  lstat(file).catch((error: NodeJS.ErrnoException) => {
    if (error.code === 'ENOENT') return undefined;
    throw error;
  });

const execPoints = (line: string, file: string): boolean => line.startsWith('Exec=') && line.includes(execArgument(file));

const sameContent = async (a: string, b: string): Promise<boolean> => (await readFile(a)).equals(await readFile(b));

/**
 * What is in the two places an AppImage of `id` can be, and which of those files gvmarket may touch when the registry
 * lists the id. The menu entry says where gvmarket's copy is: a file in the other place is not it, unless it is
 * identical (a move cut halfway).
 */
async function lookAt(paths: ClientPaths, id: string) {
  const current = appImagePath(paths, id);
  const old = oldAppImagePath(paths, id);
  const desktop = desktopPath(paths, id);
  const content = await readIfThere(desktop);
  const own = content !== undefined && isOwnDesktop(content, id);
  const points = (file: string): boolean => own && content.split('\n').some((line) => execPoints(line, file));
  const [currentEntry, oldEntry] = await Promise.all([entryOf(current), entryOf(old)]);
  // One file reached by both paths (a folder that links to the other): deleting the old one would delete the only copy.
  const aliased = currentEntry !== undefined && oldEntry !== undefined && (await realpath(current).catch(() => 1)) === (await realpath(old).catch(() => 2));
  // gvmarket only ever leaves regular files.
  const oldFile = !aliased && oldEntry?.isFile() === true;
  const same = oldFile && currentEntry?.isFile() === true && (await sameContent(current, old));
  const pointsNew = points(current);
  const pointsOld = points(old);
  // Two different files and no menu entry that says which one is gvmarket's: neither is touched.
  const ambiguous = oldFile && currentEntry?.isFile() === true && !same && !pointsNew && !pointsOld && (content === undefined || own);
  return {
    current,
    old,
    desktop,
    content,
    foreignDesktop: content !== undefined && !own,
    aliased,
    ambiguous,
    pointsOld,
    currentExists: currentEntry !== undefined,
    // A folder by that name is never ours.
    currentOwn: currentEntry !== undefined && !currentEntry.isDirectory() && !ambiguous && (aliased || pointsNew || same || (!oldFile && !pointsOld)),
    oldOwn: oldFile && !ambiguous && (!pointsNew || same),
  };
}

/** The two paths of an id whose files gvmarket cannot tell apart. */
export class AmbiguousCopies extends Error {
  readonly current: string;
  readonly old: string;
  constructor(current: string, old: string) {
    super(`${current}, ${old}: cannot tell which one gvmarket installed; neither was touched`);
    this.current = current;
    this.old = old;
  }
}

const notInstalledByUs = (file: string): Error => new Error(`${file}: exists and was not installed by gvmarket; not overwriting it`);

async function writeAtomic(file: string, content: string | Buffer): Promise<void> {
  await mkdir(dirname(file), { recursive: true });
  const temporary = join(dirname(file), `.gvmarket-${randomBytes(8).toString('hex')}.part`);
  try {
    await writeFile(temporary, content, { mode: 0o644 });
    await rename(temporary, file);
  } catch (error) {
    await rm(temporary, { force: true });
    throw error;
  }
}

/** A second name (or, across file systems, a copy) of `from` at `to`, leaving `from` as it is. */
async function duplicate(from: string, to: string): Promise<void> {
  await mkdir(dirname(to), { recursive: true });
  try {
    await link(from, to);
    return;
  } catch (error) {
    // EXDEV, or a file system without hard links: copy. `to` appearing meanwhile is not ours to replace.
    if ((error as NodeJS.ErrnoException).code === 'EEXIST') throw notInstalledByUs(to);
  }
  const sibling = join(dirname(to), `.gvmarket-${randomBytes(8).toString('hex')}.part`);
  try {
    await copyFile(from, sibling);
    await chmod(sibling, 0o755);
    await rename(sibling, to);
  } catch (error) {
    await rm(sibling, { force: true });
    throw error;
  }
}

/**
 * Moves the AppImage of `id` from ~/Applications to its folder and points the menu entry at it; only for an id the
 * registry lists as an AppImage, under its lock. The old file goes last, so a failure leaves the old install working.
 * Returns the two paths when something changed.
 */
export async function migrateAppImage(paths: ClientPaths, id: string): Promise<{ from: string; to: string } | undefined> {
  const found = await lookAt(paths, id);
  const { current, old, desktop, content } = found;
  if (found.ambiguous) throw new AmbiguousCopies(current, old);
  if (!found.oldOwn && !(found.aliased && found.pointsOld)) return undefined;
  if (found.foreignDesktop) throw new Error(`${desktop}: exists and was not made by gvmarket; not moving ${old}`);
  if (found.currentExists && !found.currentOwn) throw notInstalledByUs(current);
  const created = !found.currentExists;
  if (created) await duplicate(old, current);
  try {
    if (content !== undefined) {
      const lines = content.split('\n');
      if (!lines.some((line) => execPoints(line, current))) {
        const known = lines.some((line) => execPoints(line, old));
        const first = lines.findIndex((line) => line.startsWith('Exec='));
        const next = lines.map((line, index) => {
          if (known) return execPoints(line, old) ? line.split(execArgument(old)).join(execArgument(current)) : line;
          return index === first ? `Exec=${execArgument(current)}` : line;
        });
        await writeAtomic(desktop, next.join('\n'));
      }
    }
  } catch (error) {
    if (created) await rm(current, { force: true });
    throw error;
  }
  if (found.oldOwn) await rm(old, { force: true });
  return { from: old, to: current };
}

interface Icon {
  data: Buffer;
  extension: string;
}

/** The bytes of a png or svg of at most MAX_ICON_BYTES, or nothing. */
async function fetchIcon(url: string, timeoutMs: number, fetch?: Fetch): Promise<Icon | undefined> {
  try {
    const extension = /\.(png|svg)$/i.exec(new URL(url).pathname)?.[1]?.toLowerCase();
    if (!extension) return undefined;
    const response = await httpsGet(url, { fetch, signal: AbortSignal.timeout(timeoutMs) });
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
    return { data: Buffer.concat(chunks), extension };
  } catch {
    return undefined;
  }
}

/** Writes the icon and returns how to take it back; one that cannot be written is left out. */
async function writeIcon(paths: ClientPaths, id: string, icon: Icon): Promise<{ file: string; undo: () => Promise<void> } | undefined> {
  try {
    const file = iconPath(paths, id, icon.extension);
    const previous = await readFile(file).catch((error: NodeJS.ErrnoException) => {
      if (error.code === 'ENOENT') return undefined;
      throw error;
    });
    await writeAtomic(file, icon.data);
    return { file, undo: () => (previous === undefined ? rm(file, { force: true }) : writeAtomic(file, previous)) };
  } catch {
    return undefined;
  }
}

export async function installAppImage(options: InstallAppImageOptions): Promise<Installed> {
  const { paths, id, name, file } = options;
  // Before anything is looked at or set aside: a process that dies while waiting leaves the install as it was.
  const icon = options.iconUrl ? await fetchIcon(options.iconUrl, options.iconTimeoutMs ?? ICON_TIMEOUT_MS, options.fetch) : undefined;
  let found: Awaited<ReturnType<typeof lookAt>>;
  try {
    found = await lookAt(paths, id);
    if (found.foreignDesktop) throw new Error(`${found.desktop}: exists and was not made by gvmarket; not overwriting it`);
    // Without the registry, only the menu entry can say that the file is ours.
    if (found.ambiguous) throw new AmbiguousCopies(found.current, found.old);
    const ours = found.currentOwn && (options.owned || (found.content !== undefined && found.content.includes(execArgument(found.current))));
    if (found.currentExists && !ours) throw notInstalledByUs(found.current);
  } catch (error) {
    await rm(file, { force: true });
    throw error;
  }
  const { current: appImage, desktop } = found;
  // The previous version is set aside, not deleted, until the caller commits.
  const backup = join(paths.applicationsDir, `.gvmarket-${randomBytes(8).toString('hex')}.bak`);
  let hadPrevious = false;
  try {
    await mkdir(paths.applicationsDir, { recursive: true });
    hadPrevious = await rename(appImage, backup).then(
      () => true,
      (error: NodeJS.ErrnoException) => {
        if (error.code === 'ENOENT') return false;
        throw error;
      },
    );
  } catch (error) {
    // Nothing was set aside, so there is nothing to undo: what is there stays.
    await rm(file, { force: true });
    throw error;
  }
  let written: Awaited<ReturnType<typeof writeIcon>>;
  const undo = async (): Promise<void> => {
    // Over the new file, never deleting first: a failure here keeps one of the two in place.
    if (hadPrevious) await rename(backup, appImage);
    else await rm(appImage, { force: true });
    await written?.undo();
    // The menu entry goes back to what it was: it may have pointed at the copy in ~/Applications.
    if (found.content === undefined) await rm(desktop, { force: true });
    else await writeAtomic(desktop, found.content);
  };
  try {
    await place(file, appImage, 0o755);
    written = icon && (await writeIcon(paths, id, icon));
    await writeAtomic(desktop, desktopEntry(id, name, appImage, written?.file));
    return {
      appImage,
      desktop,
      iconInstalled: written !== undefined,
      commit: async () => {
        await rm(backup, { force: true });
        if (options.owned && found.oldOwn) await rm(found.old, { force: true });
      },
      undo,
    };
  } catch (error) {
    await rm(file, { force: true });
    await undo().catch(() => undefined);
    throw error;
  }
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

/**
 * Deletes only what the id determines, in both places, and never a file that is not gvmarket's (see `lookAt`); the
 * .desktop only when it carries the marker. Missing files are fine. For an id the registry lists as an AppImage.
 * Returns the two files when it could not tell which one is gvmarket's and kept both.
 */
export async function removeAppImage(paths: ClientPaths, id: string): Promise<{ current: string; old: string } | undefined> {
  const found = await lookAt(paths, id);
  if (found.currentOwn) await rm(found.current, { force: true });
  if (found.oldOwn) await rm(found.old, { force: true });
  if (found.content !== undefined && !found.foreignDesktop) await rm(found.desktop, { force: true });
  let names: string[] = [];
  try {
    names = await readdir(paths.iconsDir);
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code !== 'ENOENT') throw error;
  }
  for (const name of names) {
    if (/^[a-z0-9]{1,5}$/.test(name.slice(id.length + 1)) && name.startsWith(`${id}.`)) await rm(join(paths.iconsDir, name), { force: true });
  }
  return found.ambiguous ? { current: found.current, old: found.old } : undefined;
}
