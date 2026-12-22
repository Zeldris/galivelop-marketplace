import { createHash } from 'node:crypto';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import type { CatalogAsset, CatalogDownload, CatalogProduct, Platform } from '../data/types.ts';
import { install, list, parseArgs, remove, run, update, type Deps } from './commands.ts';
import { appImagePath, clientPaths, type ClientPaths } from './paths.ts';
import { readRegistry, writeRegistry, type RegistryEntry } from './registry.ts';
import type { UninstallLookup } from './windows.ts';

let root: string;
let paths: ClientPaths;
let out: string;
let err: string;
let asked: string[];
let ran: [string, string[]][];
beforeEach(() => {
  root = mkdtempSync(join(tmpdir(), 'gvmarket-cmd-'));
  paths = clientPaths({}, root);
  out = '';
  err = '';
  asked = [];
  ran = [];
});
afterEach(() => rmSync(root, { recursive: true, force: true }));

const sha = (text: string) => createHash('sha256').update(text).digest('hex');
const text = (value: string) => ({ es: `${value} es`, gl: `${value} gl`, en: `${value} en` });

function product(id: string, tag: string, downloads: CatalogDownload[], extra: Partial<CatalogProduct> = {}): CatalogProduct {
  return {
    repo: 'o/r',
    id,
    name: id.toUpperCase(),
    description: text('d'),
    icon: 'https://x.test/i.png',
    license: 'MIT',
    website: 'https://x.test',
    version: tag.slice(1),
    tag,
    publishedAt: '2026-01-01',
    releaseUrl: `https://x.test/rel/${id}`,
    platforms: { 'linux-x64': downloads },
    ...extra,
  };
}

const body = (content: string, name = 'f') => ({ name, url: `https://x.test/${name}`, size: content.length, sha256: sha(content) });

function catalog(products: CatalogProduct[]): string {
  const file = join(root, 'catalog.json');
  writeFileSync(file, JSON.stringify({ schemaVersion: 1, beta: true, generatedAt: 'now', products }));
  return file;
}

let content = 'bits';
let tty = true;
let answer = true;
let scriptCode = 0;
/** Commands on the fake PATH; none by default, as on a Steam Deck. */
let commands: string[] = [];
let packageField = { code: 0, stdout: 'demo-app\n' };
let captured: [string, string[]][] = [];
let platform: Platform = 'linux-x64';
let installerRuns: [string, string[]][] = [];
let installerCode = 0;
let uninstall: UninstallLookup = { kind: 'unknown' };
beforeEach(() => {
  platform = 'linux-x64';
  installerRuns = [];
  installerCode = 0;
  uninstall = { kind: 'unknown' };
  commands = [];
  packageField = { code: 0, stdout: 'demo-app\n' };
  captured = [];
  content = 'bits';
  tty = true;
  answer = true;
  scriptCode = 0;
});

const deps = (): Deps => ({
  env: { LANG: 'en_US.UTF-8' },
  home: root,
  fetch: async (url) => (url.endsWith('.png') ? new Response('png') : new Response(content)),
  stdout: (value) => void (out += value),
  stderr: (value) => void (err += value),
  confirm: async (prompt) => {
    asked.push(prompt);
    return answer;
  },
  isTTY: tty,
  runScript: async (command, args) => {
    ran.push([command, args]);
    return scriptCode;
  },
  hasCommand: async (name) => commands.includes(name),
  capture: async (command, args) => {
    captured.push([command, args]);
    return packageField;
  },
  platform,
  runInstaller: async (file, args) => {
    installerRuns.push([file, args]);
    return installerCode;
  },
  uninstallString: async () => uninstall,
});

const app = (extra: Partial<CatalogProduct> = {}, asset: CatalogAsset = body('bits', 'a.AppImage')) =>
  product('demo', 'v1.0.0', [{ type: 'appimage', asset }], extra);

describe('install', () => {
  it('installs an AppImage and registers it with an ISO installedAt', async () => {
    const file = catalog([app()]);
    expect(await install('demo', deps(), { catalog: file })).toBe(0);
    expect(readFileSync(appImagePath(paths, 'demo'), 'utf8')).toBe('bits');
    const [entry] = (await readRegistry(paths.registry)).products;
    expect(entry).toMatchObject({ id: 'demo', type: 'appimage', version: '1.0.0', tag: 'v1.0.0' });
    expect(new Date(entry!.installedAt).toISOString()).toBe(entry!.installedAt);
    expect(asked).toEqual([]);
  });

  it('says the product is unknown with a non-zero code', async () => {
    expect(await install('nope', deps(), { catalog: catalog([app()]) })).toBe(1);
    expect(err).toContain("'nope' is not in the catalog");
  });

  it('without sha256 warns and asks; no terminal means no', async () => {
    const noSha = app({}, { name: 'a.AppImage', url: 'https://x.test/a', size: 4 });
    const file = catalog([noSha]);
    tty = false;
    expect(await install('demo', deps(), { catalog: file })).toBe(1);
    expect(err).toContain('no sha256');
    expect(err).toContain('No terminal');
    expect(asked).toEqual([]);
    expect(existsSync(appImagePath(paths, 'demo'))).toBe(false);
    tty = true;
    answer = false;
    expect(await install('demo', deps(), { catalog: file })).toBe(1);
    expect(asked).toHaveLength(1);
    expect(existsSync(appImagePath(paths, 'demo'))).toBe(false);
    answer = true;
    expect(await install('demo', deps(), { catalog: file })).toBe(0);
    expect(existsSync(appImagePath(paths, 'demo'))).toBe(true);
  });

  it('a failed download keeps the previous version and the registry', async () => {
    const file = catalog([app()]);
    await install('demo', deps(), { catalog: file });
    const before = JSON.stringify(await readRegistry(paths.registry));
    content = 'bad!';
    const newer = catalog([product('demo', 'v2.0.0', [{ type: 'appimage', asset: body('bits', 'a.AppImage') }])]);
    expect(await install('demo', deps(), { catalog: newer })).toBe(1);
    expect(err).toContain('sha256 does not match');
    expect(readFileSync(appImagePath(paths, 'demo'), 'utf8')).toBe('bits');
    expect(JSON.stringify(await readRegistry(paths.registry))).toBe(before);
  });

  it('a plugin only shows its instructions and the release URL, downloads and runs nothing, and is not a failure', async () => {
    const file = catalog([product('demo', 'v1.0.0', [{ type: 'plugin', instructions: text('copy it') }])]);
    let fetched = 0;
    expect(await install('demo', { ...deps(), fetch: async () => (fetched++, new Response('x')) }, { catalog: file })).toBe(0);
    expect(out).toContain("'demo' is a plugin");
    expect(out).toContain('https://x.test/rel/demo');
    expect(out).toContain('copy it en');
    expect([fetched, ran, captured, asked]).toEqual([0, [], [], []]);
    expect(existsSync(paths.registry)).toBe(false);
  });

  it('a failing .desktop leaves no orphan AppImage on a first install', async () => {
    mkdirSync(paths.desktopDir, { recursive: true });
    chmodSync(paths.desktopDir, 0o500);
    try {
      expect(await install('demo', deps(), { catalog: catalog([app()]) })).toBe(1);
    } finally {
      chmodSync(paths.desktopDir, 0o700);
    }
    expect(err).toContain('Error:');
    expect(existsSync(appImagePath(paths, 'demo'))).toBe(false);
    expect(existsSync(paths.registry)).toBe(false);
  });

  it('a failing registry leaves no orphan AppImage on a first install, and keeps the old one on an update', async () => {
    mkdirSync(paths.dataDir, { recursive: true });
    mkdirSync(join(paths.dataDir, 'tmp'));
    chmodSync(paths.dataDir, 0o500);
    try {
      expect(await install('demo', deps(), { catalog: catalog([app()]) })).toBe(1);
    } finally {
      chmodSync(paths.dataDir, 0o700);
    }
    expect(err).toContain('Error:');
    expect(existsSync(appImagePath(paths, 'demo'))).toBe(false);
    expect(existsSync(paths.desktopDir) ? readdirSync(paths.desktopDir) : []).toEqual([]);
    // update: old binary and old registry survive
    expect(await install('demo', deps(), { catalog: catalog([app()]) })).toBe(0);
    content = 'new!';
    const newer = catalog([product('demo', 'v2.0.0', [{ type: 'appimage', asset: body('new!', 'a.AppImage') }])]);
    chmodSync(paths.dataDir, 0o500);
    try {
      expect(await update('demo', deps(), { catalog: newer })).toBe(1);
    } finally {
      chmodSync(paths.dataDir, 0o700);
    }
    expect(readFileSync(appImagePath(paths, 'demo'), 'utf8')).toBe('bits');
    expect(readdirSync(paths.applicationsDir)).toEqual(['demo.AppImage']);
    expect((await readRegistry(paths.registry)).products[0]).toMatchObject({ tag: 'v1.0.0' });
  });

  it('does not overwrite an AppImage of the same name that gvmarket did not install', async () => {
    mkdirSync(paths.applicationsDir, { recursive: true });
    writeFileSync(appImagePath(paths, 'demo'), 'mine');
    expect(await install('demo', deps(), { catalog: catalog([app()]) })).toBe(1);
    expect(err).toContain('not installed by gvmarket');
    expect(readFileSync(appImagePath(paths, 'demo'), 'utf8')).toBe('mine');
  });

  it('a corrupt catalog changes nothing and fails', async () => {
    const file = join(root, 'bad.json');
    writeFileSync(file, '{');
    expect(await install('demo', deps(), { catalog: file })).toBe(1);
    expect(err).toContain('not valid JSON');
  });

  it('speaks the language of the environment', async () => {
    const d = { ...deps(), env: { LANG: 'gl_ES.UTF-8' } };
    await install('nope', d, { catalog: catalog([app()]) });
    expect(err).toContain('non está no catálogo');
  });
});

describe('install of a script', () => {
  const script = (asset = body('#!/bin/sh\nexit 0\n', 's.sh')) => product('tool', 'v1.0.0', [{ type: 'script', asset, instructions: text('by hand') }]);

  it('downloads, shows where it is, runs after confirming and registers on 0', async () => {
    content = '#!/bin/sh\nexit 0\n';
    expect(await install('tool', deps(), { catalog: catalog([script()]) })).toBe(0);
    expect(out).toContain(join(paths.dataDir, 'scripts', 'tool', 's.sh'));
    expect(asked).toEqual([`Run the script now? (sha256: ${sha(content)}, ${content.length} bytes)`]);
    expect(ran).toEqual([[join(paths.dataDir, 'scripts', 'tool', 's.sh'), []]]);
    expect((await readRegistry(paths.registry)).products[0]).toMatchObject({ id: 'tool', type: 'script' });
  });

  it('uses bash when there is no shebang', async () => {
    content = 'echo hi\n';
    await install('tool', deps(), { catalog: catalog([script(body('echo hi\n', 's.sh'))]) });
    expect(ran).toEqual([['bash', [join(paths.dataDir, 'scripts', 'tool', 's.sh')]]]);
  });

  it('on a terminal with the answer no it does not run and does not register', async () => {
    content = '#!/bin/sh\n';
    answer = false;
    expect(await install('tool', deps(), { catalog: catalog([script(body('#!/bin/sh\n', 's.sh'))]) })).toBe(0);
    expect(asked).toEqual([`Run the script now? (sha256: ${sha(content)}, ${content.length} bytes)`]);
    expect(ran).toEqual([]);
    expect(out).toContain('was not run');
    expect(existsSync(paths.registry)).toBe(false);
  });

  it('does not run without a terminal and does not register', async () => {
    content = '#!/bin/sh\n';
    tty = false;
    expect(await install('tool', deps(), { catalog: catalog([script(body('#!/bin/sh\n', 's.sh'))]) })).toBe(0);
    expect(asked).toEqual([]);
    expect(err).toContain('No terminal');
    expect(out).toContain('was not run');
    expect(ran).toEqual([]);
    expect(existsSync(paths.registry)).toBe(false);
  });

  it('does not register when it ends with a non-zero code', async () => {
    content = '#!/bin/sh\n';
    scriptCode = 3;
    expect(await install('tool', deps(), { catalog: catalog([script(body('#!/bin/sh\n', 's.sh'))]) })).toBe(1);
    expect(err).toContain('code 3');
    expect(existsSync(paths.registry)).toBe(false);
  });

  it('without asset shows the instructions and runs nothing', async () => {
    const file = catalog([product('tool', 'v1.0.0', [{ type: 'script', instructions: text('by hand') }])]);
    expect(await install('tool', deps(), { catalog: file })).toBe(0);
    expect(out).toContain('by hand en');
    expect(ran).toEqual([]);
  });
});

describe('list', () => {
  it('shows the state of each product', async () => {
    const file = catalog([app(), product('other', 'v1.0.0', [{ type: 'appimage', asset: body('bits') }])]);
    await install('demo', deps(), { catalog: file });
    out = '';
    expect(await list(deps(), { catalog: file })).toBe(0);
    expect(out).toContain('demo  1.0.0  DEMO [installed]');
    expect(out).toContain('other  1.0.0  OTHER [not installed]');
  });
});

describe('update', () => {
  it('updates when the tag differs and leaves up-to-date ones alone', async () => {
    await install('demo', deps(), { catalog: catalog([app()]) });
    out = '';
    expect(await update(undefined, deps(), { catalog: catalog([app()]) })).toBe(0);
    expect(out).toContain('up to date');
    content = 'new!';
    const newer = catalog([product('demo', 'v2.0.0', [{ type: 'appimage', asset: body('new!', 'a.AppImage') }])]);
    expect(await update('demo', deps(), { catalog: newer })).toBe(0);
    expect(readFileSync(appImagePath(paths, 'demo'), 'utf8')).toBe('new!');
    expect((await readRegistry(paths.registry)).products[0]).toMatchObject({ tag: 'v2.0.0', version: '2.0.0' });
  });

  it('a failed product does not stop the next one; the code is not 0', async () => {
    const one = (id: string, tag: string, c: string) => product(id, tag, [{ type: 'appimage', asset: body(c, `${id}.AppImage`) }]);
    content = 'one';
    await install('aaa', deps(), { catalog: catalog([one('aaa', 'v1', 'one')]) });
    await install('bbb', deps(), { catalog: catalog([one('bbb', 'v1', 'one')]) });
    content = 'two';
    // aaa's sha256 is of other content: it fails; bbb's matches
    const file = catalog([one('aaa', 'v2', 'zzz'), one('bbb', 'v2', 'two')]);
    expect(await update(undefined, deps(), { catalog: file })).toBe(1);
    expect(err).toContain('sha256 does not match');
    const [first, second] = (await readRegistry(paths.registry)).products;
    expect(first).toMatchObject({ id: 'aaa', tag: 'v1' });
    expect(second).toMatchObject({ id: 'bbb', tag: 'v2' });
    expect(readFileSync(appImagePath(paths, 'bbb'), 'utf8')).toBe('two');
    expect(readFileSync(appImagePath(paths, 'aaa'), 'utf8')).toBe('one');
  });

  it('an installed product missing from the catalog fails with its id', async () => {
    await install('demo', deps(), { catalog: catalog([app()]) });
    err = '';
    expect(await update(undefined, deps(), { catalog: catalog([]) })).toBe(1);
    expect(err).toContain("'demo' is not in the catalog");
  });

  it('refuses a change of kind and touches nothing', async () => {
    await install('demo', deps(), { catalog: catalog([app()]) });
    const before = JSON.stringify(await readRegistry(paths.registry));
    const changed = catalog([product('demo', 'v2.0.0', [{ type: 'script', asset: body('#!/bin/sh\n', 's.sh') }])]);
    expect(await update('demo', deps(), { catalog: changed })).toBe(1);
    expect(err).toContain('changed its kind of install');
    expect(ran).toEqual([]);
    expect(readFileSync(appImagePath(paths, 'demo'), 'utf8')).toBe('bits');
    expect(existsSync(join(paths.dataDir, 'scripts'))).toBe(false);
    expect(JSON.stringify(await readRegistry(paths.registry))).toBe(before);
  });

  describe('of a script', () => {
    const tool = (tag: string, extra: Partial<CatalogDownload> = {}) =>
      product('tool', tag, [{ type: 'script', asset: body('#!/bin/sh\n', 's.sh'), instructions: text('by hand'), ...extra }]);
    beforeEach(async () => {
      content = '#!/bin/sh\n';
      await install('tool', deps(), { catalog: catalog([tool('v1')]) });
      asked = [];
      ran = [];
      out = '';
    });

    it('runs the new script and registers the new tag', async () => {
      expect(await update('tool', deps(), { catalog: catalog([tool('v2')]) })).toBe(0);
      expect(ran).toHaveLength(1);
      expect((await readRegistry(paths.registry)).products[0]).toMatchObject({ tag: 'v2' });
    });

    it('a no keeps the saved script and the old tag; a yes replaces it', async () => {
      const file = join(paths.dataDir, 'scripts', 'tool', 's.sh');
      const v2 = (text: string) => product('tool', 'v2', [{ type: 'script', asset: body(text, 's.sh') }]);
      content = '#!/bin/sh\necho new\n';
      answer = false;
      expect(await update('tool', deps(), { catalog: catalog([v2(content)]) })).toBe(1);
      expect(readFileSync(file, 'utf8')).toBe('#!/bin/sh\n');
      expect((await readRegistry(paths.registry)).products[0]).toMatchObject({ tag: 'v1' });
      answer = true;
      expect(await update('tool', deps(), { catalog: catalog([v2(content)]) })).toBe(0);
      expect(readFileSync(file, 'utf8')).toBe(content);
    });

    it('an update not completed (answer no, no terminal, no asset) exits with 1 and keeps the old tag', async () => {
      answer = false;
      expect(await update('tool', deps(), { catalog: catalog([tool('v2')]) })).toBe(1);
      expect(out).toContain('was not run');
      tty = false;
      expect(await update('tool', deps(), { catalog: catalog([tool('v2')]) })).toBe(1);
      tty = true;
      const noAsset = catalog([product('tool', 'v2', [{ type: 'script', instructions: text('by hand') }])]);
      expect(await update('tool', deps(), { catalog: noAsset })).toBe(1);
      expect(out).toContain('by hand en');
      expect(ran).toEqual([]);
      expect((await readRegistry(paths.registry)).products[0]).toMatchObject({ tag: 'v1' });
    });
  });

  it('fails for a product that is not installed', async () => {
    expect(await update('demo', deps(), { catalog: catalog([app()]) })).toBe(1);
    expect(err).toContain("'demo' is not installed");
  });

  it('with nothing installed says so', async () => {
    expect(await update(undefined, deps(), { catalog: catalog([app()]) })).toBe(0);
    expect(out).toContain('Nothing to update');
  });
});

describe('remove', () => {
  it('removes an AppImage and its registry entry', async () => {
    const file = catalog([app()]);
    await install('demo', deps(), { catalog: file });
    expect(await remove('demo', deps(), { catalog: file })).toBe(0);
    expect(existsSync(appImagePath(paths, 'demo'))).toBe(false);
    expect((await readRegistry(paths.registry)).products).toEqual([]);
  });

  it('a registry write failure leaves the files and the entry as they were', async () => {
    const file = catalog([app()]);
    await install('demo', deps(), { catalog: file });
    const dir = dirname(paths.registry);
    chmodSync(dir, 0o500);
    try {
      expect(await remove('demo', deps(), { catalog: file })).toBe(1);
    } finally {
      chmodSync(dir, 0o700);
    }
    expect(existsSync(appImagePath(paths, 'demo'))).toBe(true);
    expect((await readRegistry(paths.registry)).products).toHaveLength(1);
  });

  it('refuses a script and a product that is not installed', async () => {
    await writeRegistry(paths.registry, {
      schemaVersion: 1,
      products: [{ id: 'tool', type: 'script', version: '1', tag: 'v1', installedAt: 'x' }],
    });
    mkdirSync(paths.applicationsDir, { recursive: true });
    expect(await remove('tool', deps())).toBe(1);
    expect(err).toContain('cannot remove it');
    expect((await readRegistry(paths.registry)).products).toHaveLength(1);
    err = '';
    expect(await remove('nope', deps())).toBe(1);
    expect(err).toContain("'nope' is not installed");
  });

  it('ignores an extra path field of the registry and leaves a script on disk', async () => {
    const victim = join(root, 'victim.txt');
    writeFileSync(victim, 'keep');
    await install('demo', deps(), { catalog: catalog([app()]) });
    const registry = JSON.parse(readFileSync(paths.registry, 'utf8'));
    registry.products[0].path = victim;
    writeFileSync(paths.registry, JSON.stringify(registry));
    expect(await remove('demo', deps())).toBe(0);
    expect(existsSync(victim)).toBe(true);
    expect(existsSync(appImagePath(paths, 'demo'))).toBe(false);
    // a script stays after a refused remove
    content = '#!/bin/sh\n';
    const tool = catalog([product('tool', 'v1', [{ type: 'script', asset: body('#!/bin/sh\n', 's.sh') }])]);
    await install('tool', deps(), { catalog: tool });
    expect(await remove('tool', deps())).toBe(1);
    expect(existsSync(join(paths.dataDir, 'scripts', 'tool', 's.sh'))).toBe(true);
  });

  it('never trusts an id with path parts', async () => {
    expect(await remove('../x', deps())).toBe(1);
    expect(err).toContain('is not installed');
  });
});

describe('parseArgs and run', () => {
  it('parses commands and --catalog', () => {
    expect(parseArgs(['install', 'demo', '--catalog', 'c.json'])).toEqual({ command: 'install', id: 'demo', options: { catalog: 'c.json' } });
    expect(parseArgs(['--catalog=https://x.test/c.json', 'list'])).toEqual({ command: 'list', options: { catalog: 'https://x.test/c.json' } });
    expect(parseArgs(['update'])).toEqual({ command: 'update', options: {} });
  });
  it('rejects the rest', () => {
    for (const argv of [[], ['nope'], ['install'], ['list', 'x'], ['remove', 'a', 'b'], ['list', '--yes'], ['list', '--catalog']]) {
      expect(parseArgs(argv), argv.join(' ')).toEqual({ error: 'usage' });
    }
  });
  it('prints the usage with code 2', async () => {
    expect(await run([], deps())).toBe(2);
    expect(err).toContain('Usage:');
  });
  it('runs a command', async () => {
    expect(await run(['list', '--catalog', catalog([app()])], deps())).toBe(0);
    expect(out).toContain('demo');
  });
});

describe('deb', () => {
  const debAsset = body('debbits', 'demo_1.0_amd64.deb');
  const debProduct = (downloads: CatalogDownload[] = [{ type: 'deb', asset: debAsset, instructions: text('sudo apt install it') }]) =>
    product('demo', 'v1.0.0', downloads);
  const debFile = () => join(paths.dataDir, 'debs', 'demo.deb');
  beforeEach(() => {
    content = 'debbits';
    commands = ['apt', 'dpkg-deb', 'pkexec'];
  });

  it('reads the package from the file, asks, installs with pkexec apt by absolute path and registers the package', async () => {
    expect(await install('demo', deps(), { catalog: catalog([debProduct()]) })).toBe(0);
    expect(captured).toEqual([['dpkg-deb', ['-f', debFile(), 'Package']]]);
    expect(ran).toEqual([['pkexec', ['apt', 'install', debFile()]]]);
    expect(debFile().startsWith('/')).toBe(true);
    expect(asked).toEqual([expect.stringContaining('Install the package demo-app with apt')]);
    expect((await readRegistry(paths.registry)).products[0]).toMatchObject({ id: 'demo', type: 'deb', package: 'demo-app', tag: 'v1.0.0' });
    expect(out).toContain("as the package demo-app");
    expect(readdirSync(join(paths.dataDir, 'debs'))).toEqual([]);
  });

  it('uses sudo on a terminal when there is no pkexec', async () => {
    commands = ['apt', 'dpkg-deb', 'sudo'];
    expect(await install('demo', deps(), { catalog: catalog([debProduct()]) })).toBe(0);
    expect(ran).toEqual([['sudo', ['apt', 'install', debFile()]]]);
  });

  it('a no installs nothing and registers nothing', async () => {
    answer = false;
    expect(await install('demo', deps(), { catalog: catalog([debProduct()]) })).toBe(1);
    expect(out).toContain('The package was not installed');
    expect(ran).toEqual([]);
    expect(existsSync(paths.registry)).toBe(false);
    expect(existsSync(debFile())).toBe(false);
  });

  it('without a terminal the answer is no', async () => {
    tty = false;
    expect(await install('demo', deps(), { catalog: catalog([debProduct()]) })).toBe(1);
    expect(err).toContain('No terminal');
    expect(ran).toEqual([]);
  });

  it.each([['-y'], ['Demo'], ['a'], ['demo;rm'], ['']])('refuses the package name %j from the file before asking', async (name) => {
    packageField = { code: 0, stdout: `${name}\n` };
    expect(await install('demo', deps(), { catalog: catalog([debProduct()]) })).toBe(1);
    expect(err).toContain('is not a valid Debian name');
    expect([asked, ran]).toEqual([[], []]);
    expect(existsSync(paths.registry)).toBe(false);
  });

  it('a failing dpkg-deb is refused the same way', async () => {
    packageField = { code: 2, stdout: 'demo-app' };
    expect(await install('demo', deps(), { catalog: catalog([debProduct()]) })).toBe(1);
    expect(err).toContain('is not a valid Debian name');
    expect(ran).toEqual([]);
  });

  it('a file swapped while the question is open is not installed', async () => {
    const swapping: Deps = {
      ...deps(),
      confirm: async (prompt) => {
        asked.push(prompt);
        writeFileSync(debFile(), 'another package');
        return true;
      },
    };
    expect(await install('demo', swapping, { catalog: catalog([debProduct()]) })).toBe(1);
    expect(err).toContain('changed while waiting');
    expect(ran).toEqual([]);
    expect(existsSync(paths.registry)).toBe(false);
  });

  it('a registry that cannot be written after apt says the package is installed', async () => {
    mkdirSync(paths.registry, { recursive: true }); // a directory where the file should go
    expect(await install('demo', deps(), { catalog: catalog([debProduct()]) })).toBe(1);
    expect(err).toContain('apt installed the package demo-app but it could not be registered');
  });

  it('a failing apt registers nothing', async () => {
    scriptCode = 100;
    expect(await install('demo', deps(), { catalog: catalog([debProduct()]) })).toBe(1);
    expect(err).toContain('apt ended with code 100');
    expect(existsSync(paths.registry)).toBe(false);
  });

  it('a wrong sha256 stops before dpkg-deb', async () => {
    content = 'evil!!!';
    expect(await install('demo', deps(), { catalog: catalog([debProduct()]) })).toBe(1);
    expect(err).toContain('sha256 does not match');
    expect([captured, ran]).toEqual([[], []]);
  });

  it.each([[['dpkg-deb', 'pkexec']], [['apt', 'pkexec']], [['apt', 'dpkg-deb']]])('with only %j, shows the instructions and exits 0', async (here) => {
    commands = here;
    expect(await install('demo', deps(), { catalog: catalog([debProduct()]) })).toBe(0);
    expect(out).toContain('has no apt and dpkg-deb');
    expect(out).toContain('sudo apt install it en');
    expect(out).toContain('https://x.test/rel/demo');
    expect([captured, ran, asked]).toEqual([[], [], []]);
  });

  it('without apt falls back to the script', async () => {
    commands = [];
    content = '#!/bin/sh\n';
    const file = catalog([debProduct([{ type: 'deb', asset: debAsset }, { type: 'script', asset: body('#!/bin/sh\n', 'i.sh') }])]);
    expect(await install('demo', deps(), { catalog: file })).toBe(0);
    expect(ran).toEqual([[join(paths.dataDir, 'scripts', 'demo', 'i.sh'), []]]);
  });

  it('with apt prefers the deb to the script', async () => {
    const file = catalog([debProduct([{ type: 'script', asset: body('x', 'i.sh') }, { type: 'deb', asset: debAsset }])]);
    expect(await install('demo', deps(), { catalog: file })).toBe(0);
    expect((await readRegistry(paths.registry)).products[0]?.type).toBe('deb');
  });

  const registered = (pkg = 'demo-app') =>
    writeRegistry(paths.registry, {
      schemaVersion: 1,
      products: [{ id: 'demo', type: 'deb', version: '1.0.0', tag: 'v1.0.0', installedAt: '2026-01-01T00:00:00.000Z', package: pkg }],
    });

  it('remove asks and runs apt remove with the registered package, then drops the entry', async () => {
    await registered();
    expect(await remove('demo', deps())).toBe(0);
    expect(asked).toEqual([expect.stringContaining('Remove the package demo-app')]);
    expect(ran).toEqual([['pkexec', ['apt', 'remove', 'demo-app']]]);
    expect((await readRegistry(paths.registry)).products).toEqual([]);
  });

  it('remove: a no, or a failing apt, keeps the entry', async () => {
    await registered();
    answer = false;
    expect(await remove('demo', deps())).toBe(1);
    expect(out).toContain('Cancelled');
    expect(ran).toEqual([]);
    answer = true;
    scriptCode = 1;
    expect(await remove('demo', deps())).toBe(1);
    expect(err).toContain('the product stays registered');
    expect((await readRegistry(paths.registry)).products).toHaveLength(1);
  });

  it('remove without apt says to remove it by hand and keeps the entry', async () => {
    await registered();
    commands = [];
    expect(await remove('demo', deps())).toBe(1);
    expect(err).toContain('remove it by hand');
    expect([asked, ran]).toEqual([[], []]);
    expect((await readRegistry(paths.registry)).products).toHaveLength(1);
  });

  it('remove refuses a registry with an invalid package name before running anything', async () => {
    mkdirSync(dirname(paths.registry), { recursive: true });
    writeFileSync(
      paths.registry,
      JSON.stringify({ schemaVersion: 1, products: [{ id: 'demo', type: 'deb', version: '1', tag: 'v1', installedAt: 'x', package: '--purge' }] }),
    );
    expect(await remove('demo', deps())).toBe(1);
    expect(err).toContain('package: not a Debian package name');
    expect(ran).toEqual([]);
  });

  it('update refuses a deb of another package than the registered one', async () => {
    await registered('old-app');
    expect(await update('demo', deps(), { catalog: catalog([product('demo', 'v2.0.0', [{ type: 'deb', asset: debAsset }])]) })).toBe(1);
    expect(err).toContain('was installed as the package old-app but this deb is the package demo-app');
    expect([asked, ran]).toEqual([[], []]);
    expect((await readRegistry(paths.registry)).products[0]).toMatchObject({ package: 'old-app', tag: 'v1.0.0' });
  });

  it('update of a deb without apt tools says the tools are missing, not a change of kind', async () => {
    await registered();
    commands = [];
    const file = catalog([product('demo', 'v2.0.0', [{ type: 'deb', asset: debAsset }, { type: 'script', asset: body('x', 'i.sh') }])]);
    expect(await update('demo', deps(), { catalog: file })).toBe(1);
    expect(err).toContain('gvmarket cannot update it here');
    expect(err).not.toContain('changed its kind');
    expect(ran).toEqual([]);
  });

  it('update of a deb that the catalog now offers as a script is a change of kind', async () => {
    await registered();
    const file = catalog([product('demo', 'v2.0.0', [{ type: 'script', asset: body('x', 'i.sh') }])]);
    expect(await update('demo', deps(), { catalog: file })).toBe(1);
    expect(err).toContain('changed its kind of install');
    expect(ran).toEqual([]);
  });
});

describe('nsis', () => {
  const win = () => clientPaths({}, root, 'windows-x64');
  const nsisProduct = (tag = 'v1.0.0', asset: CatalogAsset = body('bits', 'Setup.exe'), instructions = text('manual')) =>
    product('demo', tag, [], { platforms: { 'windows-x64': [{ type: 'nsis', asset, instructions }] } });
  beforeEach(() => {
    platform = 'windows-x64';
  });

  it('keeps its data under LOCALAPPDATA and asks before running the installer silently', async () => {
    expect(await install('demo', deps(), { catalog: catalog([nsisProduct()]) })).toBe(0);
    expect(asked).toHaveLength(1);
    expect(asked[0]).toContain('silently');
    expect(installerRuns).toEqual([[join(win().dataDir, 'installers', 'demo.exe'), ['/S']]]);
    const [entry] = (await readRegistry(win().registry)).products;
    expect(entry).toMatchObject({ id: 'demo', type: 'nsis', version: '1.0.0', tag: 'v1.0.0' });
    expect(existsSync(join(win().dataDir, 'installers', 'demo.exe'))).toBe(false);
    expect(ran).toEqual([]);
  });

  it('a no runs nothing and registers nothing', async () => {
    answer = false;
    expect(await install('demo', deps(), { catalog: catalog([nsisProduct()]) })).toBe(1);
    expect(out).toContain('installer was not run');
    expect(installerRuns).toEqual([]);
    expect((await readRegistry(win().registry)).products).toEqual([]);
  });

  it('without a terminal it is a no', async () => {
    tty = false;
    expect(await install('demo', deps(), { catalog: catalog([nsisProduct()]) })).toBe(1);
    expect(err).toContain('No terminal');
    expect(installerRuns).toEqual([]);
  });

  it('a wrong sha256 stops before anything is run', async () => {
    content = 'other';
    expect(await install('demo', deps(), { catalog: catalog([nsisProduct()]) })).toBe(1);
    expect(installerRuns).toEqual([]);
    expect(asked).toEqual([]);
  });

  it('checks the file against the catalog sha256 again before the elevated retry', async () => {
    let verified: boolean | undefined;
    const base = deps();
    const changing = {
      ...base,
      runInstaller: async (file: string, _args: string[], verify?: () => Promise<boolean>) => {
        writeFileSync(file, 'swapped');
        verified = await verify?.();
        return 0;
      },
    };
    await install('demo', changing, { catalog: catalog([nsisProduct()]) });
    expect(verified).toBe(false);
  });

  it('a failing installer is not registered and shows the instructions', async () => {
    installerCode = 5;
    expect(await install('demo', deps(), { catalog: catalog([nsisProduct()]) })).toBe(1);
    expect(err).toContain('ended with code 5');
    expect(out).toContain('manual en');
    expect((await readRegistry(win().registry)).products).toEqual([]);
  });

  it('on Windows a script is not run: only its instructions are shown', async () => {
    const script = product('demo', 'v1.0.0', [], { platforms: { 'windows-x64': [{ type: 'script', asset: body('x', 'i.ps1'), instructions: text('by hand') }] } });
    expect(await install('demo', deps(), { catalog: catalog([script]) })).toBe(1);
    expect(out).toContain('by hand en');
    expect(ran).toEqual([]);
    expect(installerRuns).toEqual([]);
  });

  it('on Linux the Windows download is not offered', async () => {
    platform = 'linux-x64';
    expect(await install('demo', deps(), { catalog: catalog([nsisProduct()]) })).toBe(1);
    expect(installerRuns).toEqual([]);
  });

  const registered = async () => {
    await install('demo', deps(), { catalog: catalog([nsisProduct()]) });
    installerRuns = [];
    asked = [];
  };

  it('remove runs the uninstaller of the Windows registry silently, after a yes, and forgets the entry', async () => {
    await registered();
    uninstall = { kind: 'found', value: '"C:\\Users\\a\\AppData\\Local\\Programs\\demo\\Uninstall demo.exe" /currentuser' };
    expect(await remove('demo', deps())).toBe(0);
    expect(installerRuns).toEqual([['C:\\Users\\a\\AppData\\Local\\Programs\\demo\\Uninstall demo.exe', ['/currentuser', '/S']]]);
    expect((await readRegistry(win().registry)).products).toEqual([]);
  });

  it('remove without a yes or with a failing uninstaller keeps the entry', async () => {
    await registered();
    uninstall = { kind: 'found', value: 'C:\\demo\\unins.exe' };
    answer = false;
    expect(await remove('demo', deps())).toBe(1);
    expect(installerRuns).toEqual([]);
    answer = true;
    installerCode = 3;
    expect(await remove('demo', deps())).toBe(1);
    expect(err).toContain('ended with code 3');
    expect((await readRegistry(win().registry)).products).toHaveLength(1);
  });

  it.each<[string, UninstallLookup]>([
    ['a key whose command is not an absolute .exe', { kind: 'found', value: 'cmd /c del /q C:\\x' }],
    ['a registry of Windows that could not be read', { kind: 'unknown' }],
  ])('remove with %s asks nothing and keeps the entry', async (_name, lookup) => {
    await registered();
    uninstall = lookup;
    expect(await remove('demo', deps())).toBe(1);
    expect(err).toContain("'demo' has no uninstaller that gvmarket can run");
    expect(asked).toEqual([]);
    expect(installerRuns).toEqual([]);
    expect((await readRegistry(win().registry)).products).toHaveLength(1);
  });

  it('remove without a key in Windows offers to forget the entry, and a yes removes only that one', async () => {
    await registered();
    const other: RegistryEntry = { id: 'other', type: 'nsis', version: '1', tag: 'v1', installedAt: 'x' };
    await writeRegistry(win().registry, { ...(await readRegistry(win().registry)), products: [...(await readRegistry(win().registry)).products, other] });
    uninstall = { kind: 'missing' };
    expect(await remove('demo', deps())).toBe(0);
    expect(asked).toEqual([expect.stringContaining("no uninstall key 'demo'")]);
    expect(installerRuns).toEqual([]);
    expect(out).toContain("Removed 'demo'");
    expect((await readRegistry(win().registry)).products).toEqual([other]);
  });

  it('remove without a key keeps the entry on a no, and without a terminal, where nothing is asked', async () => {
    await registered();
    uninstall = { kind: 'missing' };
    answer = false;
    expect(await remove('demo', deps())).toBe(1);
    expect(asked).toHaveLength(1);
    expect(out).toContain('Cancelled.');
    answer = true;
    tty = false;
    expect(await remove('demo', deps())).toBe(1);
    expect(asked).toHaveLength(1);
    expect(err).toContain('No terminal');
    expect((await readRegistry(win().registry)).products).toHaveLength(1);
  });

  it('remove without a key does not forget an entry that changed while asking', async () => {
    await registered();
    uninstall = { kind: 'missing' };
    const registry = await readRegistry(win().registry);
    const [entry] = registry.products as [RegistryEntry];
    // The second is the same product installed again.
    for (const now of [{ ...entry, type: 'appimage' as const }, { ...entry, installedAt: 'later' }]) {
      await writeRegistry(win().registry, registry);
      const confirm = async () => (await writeRegistry(win().registry, { ...registry, products: [now] }), true);
      err = '';
      out = '';
      expect(await remove('demo', { ...deps(), confirm })).toBe(1);
      expect(err).toContain("'demo' changed meanwhile");
      expect(out).toBe('');
      expect((await readRegistry(win().registry)).products).toEqual([now]);
    }
    // Another process already removed it: there is nothing left to do.
    await writeRegistry(win().registry, registry);
    const confirm = async () => (await writeRegistry(win().registry, { ...registry, products: [] }), true);
    expect(await remove('demo', { ...deps(), confirm })).toBe(0);
  });

  it('update installs the new tag and the same kind of install', async () => {
    await registered();
    expect(await update('demo', deps(), { catalog: catalog([nsisProduct('v2.0.0')]) })).toBe(0);
    expect(installerRuns).toHaveLength(1);
    expect((await readRegistry(win().registry)).products[0]).toMatchObject({ type: 'nsis', tag: 'v2.0.0' });
  });
});
