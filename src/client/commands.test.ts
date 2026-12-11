import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import type { CatalogAsset, CatalogDownload, CatalogProduct } from '../data/types.ts';
import { install, list, parseArgs, remove, run, update, type Deps } from './commands.ts';
import { appImagePath, clientPaths, type ClientPaths } from './paths.ts';
import { readRegistry, writeRegistry } from './registry.ts';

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
beforeEach(() => {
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

  it('an unsupported type only shows instructions and the release URL', async () => {
    const file = catalog([product('demo', 'v1.0.0', [{ type: 'plugin', instructions: text('use apt') }])]);
    expect(await install('demo', deps(), { catalog: file })).toBe(1);
    expect(out).toContain('https://x.test/rel/demo');
    expect(out).toContain('use apt en');
    expect(existsSync(paths.registry)).toBe(false);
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
    expect(ran).toEqual([[join(paths.dataDir, 'scripts', 'tool', 's.sh'), []]]);
    expect((await readRegistry(paths.registry)).products[0]).toMatchObject({ id: 'tool', type: 'script' });
  });

  it('uses bash when there is no shebang', async () => {
    content = 'echo hi\n';
    await install('tool', deps(), { catalog: catalog([script(body('echo hi\n', 's.sh'))]) });
    expect(ran[0]![0]).toBe('bash');
  });

  it('does not run without a terminal and does not register', async () => {
    content = '#!/bin/sh\n';
    tty = false;
    expect(await install('tool', deps(), { catalog: catalog([script(body('#!/bin/sh\n', 's.sh'))]) })).toBe(0);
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
