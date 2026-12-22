// The cases of fixtures/client/, which the Rust core of the desktop app (desktop/nucleo) runs too, so they cannot drift.
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest';
import type { Language, Platform } from '../data/types.ts';
import { typeChanged } from './commands.ts';
import { desktopEntry, execArgument, MARKER } from './install.ts';
import { message, MESSAGES, pickLanguage, type MessageKey } from './messages.ts';
import { appImagePath, clientPaths, desktopPath, iconPath, oldAppImagePath } from './paths.ts';
import { findEntry, PACKAGE_NAME, parseRegistry, withEntry, withoutEntry, writeRegistry, type Registry, type RegistryEntry } from './registry.ts';
import { elevatedArgs, parseUninstallCommand, powershellPath, readUninstallString, systemRoot } from './windows.ts';

// A paths case runs with the `node:path` of its platform (what TS does on that system), whatever the host is.
const flavor = vi.hoisted(() => ({ current: undefined as 'posix' | 'win32' | undefined }));
vi.mock('node:path', async (importOriginal) => {
  const actual = await importOriginal<typeof import('node:path')>();
  const pick = () => (flavor.current ? actual[flavor.current] : actual);
  return {
    ...actual,
    default: actual,
    join: (...parts: string[]) => pick().join(...parts),
    isAbsolute: (path: string) => pick().isAbsolute(path),
  };
});

type Expected = { ok: unknown } | { error: string };
interface Case {
  name: string;
  input: any;
  expected: Expected;
}
type Runner = (input: any) => unknown;

let folder: string;
beforeAll(() => {
  folder = mkdtempSync(join(tmpdir(), 'gvmarket-shared-'));
});
afterAll(() => rmSync(folder, { recursive: true, force: true }));

let written = 0;
const serialize = async (registry: Registry): Promise<string> => {
  const file = join(folder, `${written++}.json`);
  await writeRegistry(file, registry);
  return readFileSync(file, 'utf8');
};

const onPlatform = <T>(input: { env: Record<string, string>; home: string; platform: Platform }, work: (paths: ReturnType<typeof clientPaths>) => T): T => {
  flavor.current = input.platform === 'windows-x64' ? 'win32' : 'posix';
  try {
    return work(clientPaths(input.env, input.home, input.platform));
  } finally {
    flavor.current = undefined;
  }
};

const suites: Record<string, Record<string, Runner>> = {
  'registry.json': {
    parseRegistry: (value) => parseRegistry(value),
    findEntry: ({ registry, id }) => findEntry(parseRegistry(registry), id) ?? null,
    withEntry: ({ registry, entry }) => serialize(withEntry(parseRegistry(registry), entry as RegistryEntry)),
    withoutEntry: ({ registry, id }) => serialize(withoutEntry(parseRegistry(registry), id)),
    serializeRegistry: (value) => serialize(value),
    packageName: (name) => PACKAGE_NAME.test(name),
  },
  'paths.json': {
    clientPaths: (input) => onPlatform(input, (paths) => paths),
    appImagePath: (input) => onPlatform(input, (paths) => appImagePath(paths, input.id)),
    oldAppImagePath: (input) => onPlatform(input, (paths) => oldAppImagePath(paths, input.id)),
    desktopPath: (input) => onPlatform(input, (paths) => desktopPath(paths, input.id)),
    iconPath: (input) => onPlatform(input, (paths) => iconPath(paths, input.id, input.extension)),
  },
  'messages.json': {
    pickLanguage: (env) => pickLanguage(env),
    message: ({ language, key, values }) => message(language as Language, key as MessageKey, values),
  },
  'desktop.json': {
    marker: () => MARKER,
    execArgument: (path) => execArgument(path),
    desktopEntry: ({ id, name, appImage, icon }) => desktopEntry(id, name, appImage, icon),
    typeChanged: ({ kind, installed }) => typeChanged(kind, installed),
  },
  'windows.json': {
    parseUninstallCommand: (value) => parseUninstallCommand(value) ?? null,
    systemRoot: (env) => systemRoot(env),
    powershellPath: (env) => powershellPath(env),
    elevatedArgs: ({ file, args }) => elevatedArgs(file, args),
    // The input is what PowerShell answers to each script; null, that it does not start.
    readUninstallString: async (replies: ({ code: number; stdout: string } | null)[]) => {
      let calls = 0;
      const lookup = await readUninstallString('demo', async () => {
        const reply = replies[calls++];
        if (!reply) throw new Error('no powershell');
        return reply;
      });
      return { lookup, calls };
    },
    readUninstallScripts: async (id) => {
      const scripts: unknown[] = [];
      await readUninstallString(id, async (_command, args) => (scripts.push(args[3]), { code: 1, stdout: '' }));
      return scripts;
    },
  },
};

const load = (file: string) => JSON.parse(readFileSync(new URL(`../../fixtures/client/${file}`, import.meta.url), 'utf8'));

describe.each(Object.entries(suites))('fixtures/client/%s', (file, runners) => {
  const fixtures = load(file);

  it('has exactly the lists tested here', () => {
    const extra = file === 'messages.json' ? ['dictionaries'] : [];
    expect(Object.keys(fixtures).sort()).toEqual([...Object.keys(runners), ...extra].sort());
  });

  it.each(Object.entries(runners))('%s', async (name, run) => {
    const cases: Case[] = fixtures[name];
    expect(cases.length, `${name}: no cases`).toBeGreaterThan(0);
    for (const { name: title, input, expected } of cases) {
      let got: Expected;
      try {
        got = { ok: await run(input) };
      } catch (error) {
        got = { error: (error as Error).message };
      }
      expect(got, title).toStrictEqual(expected);
    }
  });
});

it('has the same three dictionaries as the fixtures', () => {
  expect(MESSAGES).toStrictEqual(load('messages.json').dictionaries);
});
