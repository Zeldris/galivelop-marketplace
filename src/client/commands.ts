// The gvmarket commands as functions of injected pieces (environment, fetch, terminal, script runner): no global is touched here.
import { createHash } from 'node:crypto';
import { mkdir, readFile, rename, rm } from 'node:fs/promises';
import { join } from 'node:path';
import { isDeepStrictEqual } from 'node:util';
import type { CatalogDownload, CatalogProduct, Language, Platform } from '../data/types.ts';
import type { Fetch } from '../generator/github.ts';
import { chooseDownload, CONTROL, DEFAULT_CATALOG_URL, isValidId, loadCatalog } from './catalog.ts';
import { downloadAsset } from './download.ts';
import { installAppImage, installScript, migrateAppImage, removeAppImage, AmbiguousCopies } from './install.ts';
import { message, pickLanguage, type MessageKey } from './messages.ts';
import { clientPaths, type ClientPaths } from './paths.ts';
import { parseUninstallCommand, type UninstallLookup } from './windows.ts';
import { findEntry, PACKAGE_NAME, readRegistry, withEntry, withoutEntry, withRegistryLock, writeRegistry, type Registry, type RegistryEntry } from './registry.ts';

export interface Deps {
  env: Record<string, string | undefined>;
  /** Absolute home folder. */
  home: string;
  fetch: Fetch;
  stdout: (text: string) => void;
  stderr: (text: string) => void;
  /** Asks a yes/no question on the terminal. Only called when `isTTY`. */
  confirm: (prompt: string) => Promise<boolean>;
  isTTY: boolean;
  /** Runs `command` with `args` showing its output; resolves with the exit code. */
  runScript: (command: string, args: string[]) => Promise<number>;
  /** Whether an executable `name` is on PATH. */
  hasCommand: (name: string) => Promise<boolean>;
  /** Runs `command` with `args` without a shell; resolves with the exit code and the standard output. */
  capture: (command: string, args: string[]) => Promise<{ code: number; stdout: string }>;
  /** Where gvmarket runs (decision 38). */
  platform: Platform;
  /** Runs an NSIS installer or uninstaller; resolves with the exit code. Asks Windows for administrator rights when it needs them (decision 39). */
  /** `verify` is asked again right before a retry with administrator rights; false means the file must not run. */
  runInstaller: (file: string, args: string[], verify?: () => Promise<boolean>) => Promise<number>;
  /** Looks for the `UninstallString` that the product left in the Windows registry under its id (decision 37). */
  uninstallString: (id: string) => Promise<UninstallLookup>;
}

export interface Options {
  catalog?: string;
}

class Context {
  readonly language: Language;
  readonly paths: ClientPaths;
  readonly deps: Deps;
  readonly options: Options;
  constructor(deps: Deps, options: Options) {
    this.deps = deps;
    this.options = options;
    this.language = pickLanguage(deps.env);
    this.paths = clientPaths(deps.env, deps.home, deps.platform);
  }
  t(key: MessageKey, values?: Record<string, string | number>): string {
    return message(this.language, key, values);
  }
  out(key: MessageKey, values?: Record<string, string | number>): void {
    this.deps.stdout(`${this.t(key, values)}\n`);
  }
  err(key: MessageKey, values?: Record<string, string | number>): void {
    this.deps.stderr(`${this.t(key, values)}\n`);
  }
  /** Confirmation exists only on a terminal; without one the answer is no, and nothing skips it. */
  async ask(key: MessageKey, values?: Record<string, string | number>): Promise<boolean> {
    if (!this.deps.isTTY) {
      this.err('noTerminal');
      return false;
    }
    return this.deps.confirm(this.t(key, values));
  }
  /** How to run apt as root, when apt and dpkg-deb are here (decisions 33-34): pkexec, else sudo on a terminal; undefined otherwise. Asked once per run. */
  private elevation?: Promise<string | undefined>;
  elevate(): Promise<string | undefined> {
    this.elevation ??= (async () => {
      const { hasCommand } = this.deps;
      if (!(await hasCommand('apt')) || !(await hasCommand('dpkg-deb'))) return undefined;
      if (await hasCommand('pkexec')) return 'pkexec';
      if (this.deps.isTTY && (await hasCommand('sudo'))) return 'sudo';
      return undefined;
    })();
    return this.elevation;
  }
  catalog() {
    return loadCatalog(this.options.catalog ?? DEFAULT_CATALOG_URL, this.deps.fetch);
  }
}

const fail = (context: Context, key: MessageKey, values?: Record<string, string | number>): number => {
  context.err('error', { reason: context.t(key, values) });
  return 1;
};

function showInstructions(context: Context, product: CatalogProduct): void {
  for (const item of product.platforms[context.deps.platform] ?? []) {
    if (item.instructions) context.deps.stdout(`${item.instructions[context.language]}\n`);
  }
}

/** Downloads and installs one product; returns the exit code. The registry is written only after a success.
 * With `updating`, an update that is not completed (instructions only, script not run) is a failure (code 1), not a success. */
async function installProduct(context: Context, product: CatalogProduct, updating = false): Promise<number> {
  const choice = chooseDownload(product, { platform: context.deps.platform, debTools: (await context.elevate()) !== undefined });
  if (choice.kind === 'unsupported') {
    context.err('unsupported', { id: product.id, url: product.releaseUrl });
    showInstructions(context, product);
    return 1;
  }
  if (choice.kind === 'debInstructions' || choice.kind === 'plugin') {
    // Only instructions: not a failure on install (decisions 34-35), but an update that did not happen is.
    if (choice.kind === 'plugin') context.out('pluginInstructions', { id: product.id, url: product.releaseUrl });
    else context.out('debToolsMissing');
    if (choice.download.instructions) context.deps.stdout(`${choice.download.instructions[context.language]}\n`);
    if (choice.kind === 'debInstructions') context.out('debInstructionsOnly', { url: product.releaseUrl });
    return updating ? 1 : 0;
  }
  const { download } = choice;
  if (!download.asset) {
    // A script with instructions only.
    context.out('scriptInstructions');
    if (download.instructions) context.deps.stdout(`${download.instructions[context.language]}\n`);
    return updating ? 1 : 0;
  }
  const { asset } = download;
  if (!asset.sha256) {
    context.err('noSha', { name: asset.name });
    if (!(await context.ask('confirmNoSha'))) {
      context.out('cancelled');
      return 1;
    }
  }
  context.out('downloading', { name: asset.name });
  const { file } = await downloadAsset(asset, { fetch: context.deps.fetch, dir: join(context.paths.dataDir, 'tmp') });
  const entry = (type: RegistryEntry['type']): RegistryEntry => ({
    id: product.id,
    type,
    version: product.version,
    tag: product.tag,
    installedAt: new Date().toISOString(),
  });
  if (choice.kind === 'appimage') {
    const installed = await installAppImage({
      paths: context.paths,
      id: product.id,
      name: product.name,
      file,
      iconUrl: product.icon,
      fetch: context.deps.fetch,
      owned: findEntry(await readRegistry(context.paths.registry), product.id)?.type === 'appimage',
    });
    try {
      // Read again right before writing: another run may have changed the registry while this one downloaded.
      await updateRegistry(context, (current) => withEntry(current, entry('appimage')));
    } catch (error) {
      await installed.undo().catch(() => undefined);
      throw error;
    }
    await installed.commit();
    context.out('installed', { id: product.id, version: product.version, path: installed.appImage });
    return 0;
  }
  const details = { sha256: asset.sha256 ?? '?', size: asset.size };
  if (choice.kind === 'deb') return installDeb(context, product, file, asset.name, details, entry('deb'), updating);
  if (choice.kind === 'nsis') return installNsis(context, product, file, asset.name, details, entry('nsis'), choice.download.instructions);
  // An update asks before replacing the saved script: a no leaves the old file and the old registry tag together.
  if (updating && !(await context.ask('confirmRun', details))) {
    await rm(file, { force: true });
    context.out('scriptNotRun');
    return 1;
  }
  const path = await installScript({ paths: context.paths, id: product.id, file, name: asset.name });
  context.out('scriptSaved', { path });
  if (!updating && !(await context.ask('confirmRun', details))) {
    context.out('scriptNotRun');
    return 0;
  }
  const shebang = (await readFile(path)).subarray(0, 2).toString('latin1') === '#!';
  const code = shebang ? await context.deps.runScript(path, []) : await context.deps.runScript('bash', [path]);
  if (code !== 0) {
    context.err('scriptFailed', { code });
    return 1;
  }
  await updateRegistry(context, (current) => withEntry(current, entry('script')));
  context.out('scriptDone', { id: product.id, version: product.version });
  return 0;
}

const sha256Of = async (file: string): Promise<string> => createHash('sha256').update(await readFile(file)).digest('hex');

const shown = (value: string): string => value.replace(new RegExp(CONTROL.source, 'gu'), '?').slice(0, 100);

/**
 * Decision 33: the package name comes from the file (`dpkg-deb -f`), is checked, and apt installs the file by its
 * absolute path after a yes; never `dpkg -i`, never without asking, never through a shell.
 */
async function installDeb(
  context: Context,
  product: CatalogProduct,
  downloaded: string,
  name: string,
  details: { sha256: string; size: number },
  entry: RegistryEntry,
  updating: boolean,
): Promise<number> {
  const folder = join(context.paths.dataDir, 'debs');
  // apt wants a .deb name; the name comes from the id only, and the path is absolute so it never reads as an option.
  const file = join(folder, `${product.id}.deb`);
  try {
    if (!isValidId(product.id)) throw new Error(`'${product.id}': not a valid product id`);
    await mkdir(folder, { recursive: true });
    await rename(downloaded, file);
    // Hashed before it is read: the package shown, the one confirmed and the one apt gets must be the same file, the catalog's when it gives its sha256.
    const before = await sha256Of(file);
    if (details.sha256 !== '?' && before !== details.sha256) return fail(context, 'debChanged', { package: shown(name) });
    const field = await context.deps.capture('dpkg-deb', ['-f', file, 'Package']);
    const packageName = field.stdout.trim();
    if (field.code !== 0 || !PACKAGE_NAME.test(packageName)) return fail(context, 'badPackage', { name, package: shown(packageName) });
    // An update keeps the package that was registered: a deb of another package would leave the old one installed and untracked.
    const registered = updating ? findEntry(await readRegistry(context.paths.registry), product.id)?.package : undefined;
    if (registered !== undefined && registered !== packageName) return fail(context, 'debPackageChanged', { id: product.id, registered, package: packageName });
    context.out('debPackage', { name, package: packageName });
    // The file lives where the user's other processes can write while the question is open: apt gets it only if it is still the one that was read.
    if (!(await context.ask('confirmDeb', { package: packageName, ...details }))) {
      context.out('debNotInstalled');
      return 1;
    }
    if ((await sha256Of(file)) !== before) return fail(context, 'debChanged', { package: packageName });
    const elevate = (await context.elevate()) as string;
    const code = await context.deps.runScript(elevate, ['apt', 'install', file]);
    if (code !== 0) {
      context.err('debFailed', { code });
      return 1;
    }
    try {
      await updateRegistry(context, (current) => withEntry(current, { ...entry, package: packageName }));
    } catch (error) {
      // apt has already installed it: say so, so the person can remove it by hand.
      return fail(context, 'debNotRegistered', { package: packageName, reason: error instanceof Error ? error.message : String(error) });
    }
    context.out('debDone', { id: product.id, version: product.version, package: packageName });
    return 0;
  } finally {
    await rm(downloaded, { force: true });
    await rm(file, { force: true });
  }
}

/**
 * Decision 38: the installer is run as it is, silently (`/S`), only after a yes and only if it is still the file that
 * was downloaded; never through a shell. The entry is written after a success.
 */
async function installNsis(
  context: Context,
  product: CatalogProduct,
  downloaded: string,
  name: string,
  details: { sha256: string; size: number },
  entry: RegistryEntry,
  instructions: CatalogDownload['instructions'],
): Promise<number> {
  const folder = join(context.paths.dataDir, 'installers');
  const file = join(folder, `${product.id}.exe`);
  try {
    if (!isValidId(product.id)) throw new Error(`'${product.id}': not a valid product id`);
    await mkdir(folder, { recursive: true });
    await rename(downloaded, file);
    // The file lives where the user's other processes can write while the question is open.
    // It must be the catalog's file (when the catalog gives its sha256), not only the same file as before the question.
    const before = await sha256Of(file);
    const expected = details.sha256 === '?' ? before : details.sha256;
    if (before !== expected) return fail(context, 'nsisChanged', { id: product.id });
    if (!(await context.ask('confirmNsis', { name, ...details }))) {
      context.out('nsisNotInstalled');
      return 1;
    }
    const unchanged = async () => (await sha256Of(file)) === expected;
    if (!(await unchanged())) return fail(context, 'nsisChanged', { id: product.id });
    const code = await context.deps.runInstaller(file, ['/S'], unchanged);
    if (code !== 0) {
      context.err('nsisFailed', { code });
      if (instructions) context.deps.stdout(`${instructions[context.language]}\n`);
      return 1;
    }
    try {
      await updateRegistry(context, (current) => withEntry(current, entry));
    } catch (error) {
      return fail(context, 'nsisNotRegistered', { id: product.id, reason: error instanceof Error ? error.message : String(error) });
    }
    context.out('nsisDone', { id: product.id, version: product.version });
    return 0;
  } finally {
    await rm(downloaded, { force: true });
    await rm(file, { force: true });
  }
}

/** Read-modify-write of the registry under the lock; `change` returning undefined leaves it untouched. */
async function updateRegistry(context: Context, change: (registry: Registry) => Registry | undefined, after?: () => Promise<void>): Promise<void> {
  const file = context.paths.registry;
  await withRegistryLock(file, async () => {
    const next = change(await readRegistry(file));
    if (!next) return;
    await writeRegistry(file, next);
    await after?.();
  });
}

/** Decision 41: brings an AppImage left in ~/Applications to its folder, under the registry lock; false when it failed. */
async function moveOld(context: Context, id: string): Promise<boolean> {
  try {
    const file = context.paths.registry;
    const moved = await withRegistryLock(file, async () =>
      findEntry(await readRegistry(file), id)?.type === 'appimage' ? migrateAppImage(context.paths, id) : undefined,
    );
    if (moved) context.out('moved', { id, from: moved.from, path: moved.to });
    return true;
  } catch (error) {
    // A failed move of one product does not stop the others.
    if (error instanceof AmbiguousCopies) context.err('ambiguous', { id, current: error.current, old: error.old });
    else context.err('error', { reason: (error as Error).message });
    return false;
  }
}

async function guarded(deps: Deps, options: Options, body: (context: Context) => Promise<number>): Promise<number> {
  let context: Context | undefined;
  try {
    context = new Context(deps, options);
    return await body(context);
  } catch (error) {
    deps.stderr(`${message(context?.language ?? pickLanguage(deps.env), 'error', { reason: (error as Error).message })}\n`);
    return 1;
  }
}

export function list(deps: Deps, options: Options = {}): Promise<number> {
  return guarded(deps, options, async (context) => {
    const catalog = await context.catalog();
    const registry = await readRegistry(context.paths.registry);
    if (catalog.products.length === 0) context.out('noProducts');
    for (const product of catalog.products) {
      const entry = findEntry(registry, product.id);
      const state = !entry
        ? context.t('stateNone')
        : entry.tag === product.tag
          ? context.t('stateInstalled')
          : context.t('stateUpdate', { installed: entry.version });
      context.out('listLine', { id: product.id, version: product.version, name: product.name, state });
    }
    return 0;
  });
}

export function install(id: string, deps: Deps, options: Options = {}): Promise<number> {
  return guarded(deps, options, async (context) => {
    const product = (await context.catalog()).products.find((item) => item.id === id);
    if (!product) return fail(context, 'unknownProduct', { id });
    return installProduct(context, product);
  });
}

export function update(id: string | undefined, deps: Deps, options: Options = {}): Promise<number> {
  return guarded(deps, options, async (context) => {
    const catalog = await context.catalog();
    const registry = await readRegistry(context.paths.registry);
    const entries = id === undefined ? registry.products : [findEntry(registry, id)];
    if (id !== undefined && !entries[0]) return fail(context, 'notInstalled', { id });
    if (entries.length === 0) {
      context.out('nothingToUpdate');
      return 0;
    }
    let status = 0;
    for (const entry of entries) {
      if (!entry) continue;
      // Before the catalog is looked at: products up to date or gone from it move too.
      if (entry.type === 'appimage' && !(await moveOld(context, entry.id))) {
        status = 1;
        continue;
      }
      const product = catalog.products.find((item) => item.id === entry.id);
      if (!product) {
        status = fail(context, 'unknownProduct', { id: entry.id });
      } else if (product.tag === entry.tag) {
        context.out('upToDate', { id: entry.id, version: entry.version });
      } else if (await changed(context, product, entry)) {
        status = 1;
      } else {
        context.out('updating', { id: entry.id, from: entry.version, to: product.version });
        // A failed update of one product does not stop the others.
        const code = await installProduct(context, product, true).catch((error: Error) => {
          context.deps.stderr(`${context.t('error', { reason: error.message })}\n`);
          return 1;
        });
        if (code !== 0) status = code;
      }
    }
    return status;
  });
}

/** Reports and returns true when the catalog's choice cannot update `entry`: a deb on a system without its tools is not a change of kind. */
async function changed(context: Context, product: CatalogProduct, entry: RegistryEntry): Promise<boolean> {
  const debTools = (await context.elevate()) !== undefined;
  const { kind } = chooseDownload(product, { platform: context.deps.platform, debTools });
  if (entry.type === 'deb' && !debTools && kind === 'script') {
    fail(context, 'debUpdateToolsMissing', { id: entry.id });
    return true;
  }
  if (!typeChanged(kind, entry.type)) return false;
  fail(context, 'typeChanged', { id: entry.id });
  return true;
}

/** An installed kind that the catalog now offers as another installable kind. A deb without tools falls to its
 * instructions or to a script; neither replaces an installed deb. */
export function typeChanged(kind: string, installed: RegistryEntry['type']): boolean {
  if (installed === 'deb' && kind === 'script') return true;
  return ['appimage', 'deb', 'nsis', 'script'].includes(kind) && kind !== installed;
}

export function remove(id: string, deps: Deps, options: Options = {}): Promise<number> {
  return guarded(deps, options, async (context) => {
    if (!isValidId(id)) return fail(context, 'notInstalled', { id });
    const found = findEntry(await readRegistry(context.paths.registry), id);
    if (found?.type === 'deb') return removeDeb(context, found);
    if (found?.type === 'nsis') return removeNsis(context, found);
    let failure: number | undefined;
    let kept: { current: string; old: string } | undefined;
    // Registry first: if writing it fails nothing was deleted; if deleting fails afterwards only loose files remain, never an entry without its files.
    await updateRegistry(context, (registry) => {
      const entry = findEntry(registry, id);
      if (!entry) failure = fail(context, 'notInstalled', { id });
      else if (entry.type === 'script') failure = fail(context, 'cannotRemoveScript', { id });
      else if (entry.type === 'deb' || entry.type === 'nsis') failure = fail(context, 'notInstalled', { id }); // became a deb or nsis meanwhile: run remove again
      else return withoutEntry(registry, id);
      return undefined;
      // The files go while the lock is still held: a concurrent install of the same id cannot have its new files deleted.
    }, async () => {
      kept = await removeAppImage(context.paths, id);
    });
    if (failure !== undefined) return failure;
    context.out('removed', { id });
    if (kept) context.err('keptBoth', kept);
    return 0;
  });
}

/** `apt remove <package>` after a yes, outside the registry lock (apt may wait long for a password); the entry goes only if apt succeeded and it is still the same. */
async function removeDeb(context: Context, entry: RegistryEntry): Promise<number> {
  const { id } = entry;
  const name = entry.package ?? '';
  // readRegistry already checked it; checked again right before it reaches a command line.
  if (!PACKAGE_NAME.test(name)) return fail(context, 'badPackage', { name: id, package: shown(name) });
  const elevate = await context.elevate();
  if (!elevate) return fail(context, 'cannotRemoveDeb', { id });
  if (!(await context.ask('confirmRemoveDeb', { package: name }))) {
    context.out('cancelled');
    return 1;
  }
  const code = await context.deps.runScript(elevate, ['apt', 'remove', name]);
  if (code !== 0) return fail(context, 'removeFailed', { code });
  await updateRegistry(context, (registry) => {
    const current = findEntry(registry, id);
    return current?.type === 'deb' && current.package === name ? withoutEntry(registry, id) : undefined;
  });
  context.out('removed', { id });
  return 0;
}

/**
 * Decision 37: the uninstaller is the one the product left in the Windows registry under its id, run silently after a
 * yes, outside the registry lock; the entry goes only if it exited with 0 and is still the same. NSIS uninstallers may
 * hand over to a copy of themselves and exit before it ends: that cannot be told from here.
 */
async function removeNsis(context: Context, entry: RegistryEntry): Promise<number> {
  const { id } = entry;
  const lookup = await context.deps.uninstallString(id);
  if (lookup.kind === 'missing') return forgetNsis(context, entry);
  const uninstall = lookup.kind === 'found' ? parseUninstallCommand(lookup.value) : undefined;
  if (!uninstall) return fail(context, 'cannotRemoveNsis', { id });
  if (!(await context.ask('confirmRemoveNsis', { id }))) {
    context.out('cancelled');
    return 1;
  }
  const code = await context.deps.runInstaller(uninstall.file, uninstall.args);
  if (code !== 0) return fail(context, 'removeFailed', { code });
  await updateRegistry(context, (registry) => (findEntry(registry, id)?.type === 'nsis' ? withoutEntry(registry, id) : undefined));
  context.out('removed', { id });
  return 0;
}

/** Windows has no uninstall key of the product (decision 37): after a yes only the entry goes, if it is still the same one. */
async function forgetNsis(context: Context, entry: RegistryEntry): Promise<number> {
  const { id } = entry;
  if (!(await context.ask('confirmForgetNsis', { id }))) {
    context.out('cancelled');
    return 1;
  }
  let changed = false;
  await updateRegistry(context, (registry) => {
    const current = findEntry(registry, id);
    // Whole: the same product installed again meanwhile has another date.
    changed = current !== undefined && !isDeepStrictEqual(current, entry);
    return current && !changed ? withoutEntry(registry, id) : undefined;
  });
  if (changed) return fail(context, 'registryChanged', { id });
  context.out('removed', { id });
  return 0;
}

export type Parsed = { command: 'list' | 'update' | 'install' | 'remove'; id?: string; options: Options } | { error: 'usage' };

/** `argv` without node and the script. Anything unexpected is a usage error. */
export function parseArgs(argv: string[]): Parsed {
  const words: string[] = [];
  const options: Options = {};
  for (let index = 0; index < argv.length; index++) {
    const arg = argv[index] as string;
    if (arg === '--catalog') {
      const value = argv[++index];
      if (!value || options.catalog !== undefined) return { error: 'usage' };
      options.catalog = value;
    } else if (arg.startsWith('--catalog=')) {
      if (options.catalog !== undefined || arg.length === 10) return { error: 'usage' };
      options.catalog = arg.slice(10);
    } else if (arg.startsWith('-')) {
      return { error: 'usage' };
    } else {
      words.push(arg);
    }
  }
  const [command, id, ...rest] = words;
  if (rest.length > 0) return { error: 'usage' };
  if (command === 'list' && id === undefined) return { command, options };
  if (command === 'update') return id === undefined ? { command, options } : { command, id, options };
  if ((command === 'install' || command === 'remove') && id !== undefined) return { command, id, options };
  return { error: 'usage' };
}

/** Runs one command line; returns the exit code (2 for a usage error). */
export async function run(argv: string[], deps: Deps): Promise<number> {
  const parsed = parseArgs(argv);
  if ('error' in parsed) {
    deps.stderr(`${message(pickLanguage(deps.env), 'usage')}\n`);
    return 2;
  }
  const { command, id, options } = parsed;
  if (command === 'list') return list(deps, options);
  if (command === 'update') return update(id, deps, options);
  if (command === 'install') return install(id as string, deps, options);
  return remove(id as string, deps, options);
}
