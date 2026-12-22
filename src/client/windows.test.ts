import { describe, expect, it } from 'vitest';
import { readUninstallString, runInstaller } from './windows.ts';

// parseUninstallCommand, systemRoot, powershellPath and elevatedArgs: fixtures/client/windows.json, in shared.fixtures.test.ts.

describe('readUninstallString', () => {
  const env = { SystemRoot: 'C:\\WINDOWS' };
  const powershell = 'C:\\WINDOWS\\System32\\WindowsPowerShell\\v1.0\\powershell.exe';
  it('reads the first key that answers, user hive first, through PowerShell by its full path', async () => {
    const scripts: string[] = [];
    const commands: string[] = [];
    const result = await readUninstallString('demo', async (command, args) => {
      commands.push(command);
      scripts.push(args[3] as string);
      return scripts.length === 1 ? { code: 1, stdout: '' } : { code: 0, stdout: '"C:\\a\\u.exe" /x' };
    }, env);
    expect(result).toBe('"C:\\a\\u.exe" /x');
    expect(commands).toEqual([powershell, powershell]);
    expect(scripts[0]).toContain("Get-ItemProperty -LiteralPath 'Registry::HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\demo' -Name 'UninstallString'");
    expect(scripts[1]).toContain("-LiteralPath 'Registry::HKEY_LOCAL_MACHINE\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\demo'");
  });
  it('keeps a path with letters outside ASCII: PowerShell writes it in UTF-8', async () => {
    let script = '';
    const result = await readUninstallString('demo', async (_command, args) => {
      script = args[3] as string;
      return { code: 0, stdout: '\uFEFF"C:\\Users\\José\\AppData\\Local\\Demo\\Uninstall.exe" /currentuser\r\n' };
    }, env);
    expect(result).toBe('"C:\\Users\\José\\AppData\\Local\\Demo\\Uninstall.exe" /currentuser');
    expect(script).toContain('[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false');
    expect(script).toContain("$ErrorActionPreference = 'Stop'");
  });
  it('is undefined when no key answers, the value is empty or PowerShell cannot run', async () => {
    expect(await readUninstallString('demo', async () => ({ code: 1, stdout: '' }), env)).toBeUndefined();
    expect(await readUninstallString('demo', async () => ({ code: 0, stdout: '\r\n' }), env)).toBeUndefined();
    expect(await readUninstallString('demo', async () => { throw new Error('no powershell'); }, env)).toBeUndefined();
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
