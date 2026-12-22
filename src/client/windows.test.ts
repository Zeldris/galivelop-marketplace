import { describe, expect, it } from 'vitest';
import { readUninstallString, runInstaller } from './windows.ts';

// parseUninstallCommand, systemRoot, powershellPath, elevatedArgs, and the scripts and answers of readUninstallString: fixtures/client/windows.json, in shared.fixtures.test.ts.

describe('readUninstallString', () => {
  const env = { SystemRoot: 'C:\\WINDOWS' };
  const powershell = 'C:\\WINDOWS\\System32\\WindowsPowerShell\\v1.0\\powershell.exe';
  it('runs PowerShell by its full path, without a profile and without questions', async () => {
    const calls: string[][] = [];
    await readUninstallString('demo', async (command, args) => (calls.push([command, ...args.slice(0, 3)]), { code: 1, stdout: '' }), env);
    expect(calls).toEqual(Array(3).fill([powershell, '-NoProfile', '-NonInteractive', '-Command']));
  });
  it('refuses an id that is not one, before running anything', async () => {
    let ran = false;
    const capture = async () => ((ran = true), { code: 0, stdout: '' });
    await expect(readUninstallString("x'; calc; '", capture)).rejects.toThrow('not a valid product id');
    await expect(readUninstallString('..\\x', capture)).rejects.toThrow('not a valid product id');
    expect(ran).toBe(false);
  });
});

describe('runInstaller', () => {
  const failing = (code: string) => Object.assign(new Error(code), { code });
  it('runs the file directly when Windows lets it', async () => {
    const calls: string[] = [];
    expect(await runInstaller('C:\\a.exe', ['/S'], async (command) => (calls.push(command), 0))).toBe(0);
    expect(calls).toEqual(['C:\\a.exe']);
  });
  it('runs it through PowerShell when it needs administrator rights', async () => {
    const calls: string[] = [];
    const code = await runInstaller('C:\\a.exe', ['/S'], async (command) => {
      calls.push(command);
      if (command === 'C:\\a.exe') throw failing('UNKNOWN');
      return 7;
    }, { SystemRoot: 'E:\\Windows' });
    expect(code).toBe(7);
    expect(calls).toEqual(['C:\\a.exe', 'E:\\Windows\\System32\\WindowsPowerShell\\v1.0\\powershell.exe']);
  });
  it('does not run it elevated when the file changed', async () => {
    const calls: string[] = [];
    const run = async (command: string) => {
      calls.push(command);
      throw failing('UNKNOWN');
    };
    await expect(runInstaller('C:\\a.exe', ['/S'], run, {}, async () => false)).rejects.toThrow('changed before running it with administrator rights');
    expect(calls).toEqual(['C:\\a.exe']);
  });
  it('any other failure to start it is an error', async () => {
    await expect(runInstaller('C:\\a.exe', [], async () => { throw failing('ENOENT'); })).rejects.toThrow('ENOENT');
  });
});
