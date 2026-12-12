import { describe, expect, it } from 'vitest';
import { elevatedArgs, parseUninstallCommand, readUninstallString, runInstaller } from './windows.ts';

describe('parseUninstallCommand', () => {
  it('takes a quoted absolute exe with its plain switches and makes it silent', () => {
    expect(parseUninstallCommand('"C:\\Program Files\\Demo\\Uninstall Demo.exe" /allusers')).toEqual({
      file: 'C:\\Program Files\\Demo\\Uninstall Demo.exe',
      args: ['/allusers', '/S'],
    });
  });
  it('takes an unquoted one and never repeats /S', () => {
    expect(parseUninstallCommand('C:\\demo\\unins.exe /S')).toEqual({ file: 'C:\\demo\\unins.exe', args: ['/S'] });
  });
  it.each([
    'unins.exe',
    '\\\\server\\share\\unins.exe',
    'C:\\demo\\unins.bat',
    'cmd /c del C:\\x',
    '"C:\\demo\\unins.exe" --flag',
    'C:\\demo\\unins.exe /A=1',
    '"C:\\de\u202emo\\unins.exe"',
    '',
  ])('refuses %j', (value) => {
    expect(parseUninstallCommand(value)).toBeUndefined();
  });
});

describe('readUninstallString', () => {
  const output = (value: string) => `\r\nHKEY_CURRENT_USER\\Software\\X\r\n    UninstallString    REG_SZ    ${value}\r\n\r\n`;
  it('reads the first key that answers, user hive first', async () => {
    const asked: string[] = [];
    const result = await readUninstallString('demo', async (_command, args) => {
      asked.push(args[1] as string);
      return asked.length === 1 ? { code: 1, stdout: '' } : { code: 0, stdout: output('"C:\\a\\u.exe" /x') };
    });
    expect(result).toBe('"C:\\a\\u.exe" /x');
    expect(asked[0]).toBe('HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\demo');
    expect(asked[1]).toBe('HKLM\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\demo');
  });
  it('is undefined when no key answers or reg cannot run', async () => {
    expect(await readUninstallString('demo', async () => ({ code: 1, stdout: '' }))).toBeUndefined();
    expect(await readUninstallString('demo', async () => { throw new Error('no reg'); })).toBeUndefined();
  });
  it('refuses an id that is not one', async () => {
    await expect(readUninstallString('..\\x', async () => ({ code: 0, stdout: '' }))).rejects.toThrow('not a valid product id');
  });
});

describe('elevatedArgs', () => {
  it('builds a PowerShell call that asks Windows for administrator rights', () => {
    const args = elevatedArgs('C:\\Users\\a b\\demo.exe', ['/S']);
    expect(args.slice(0, 3)).toEqual(['-NoProfile', '-NonInteractive', '-Command']);
    expect(args[3]).toBe("$p = Start-Process -FilePath 'C:\\Users\\a b\\demo.exe' -ArgumentList '/S' -Verb RunAs -Wait -PassThru; exit $p.ExitCode");
  });
  it('refuses a path that could leave the quotes, and switches that are not plain', () => {
    expect(() => elevatedArgs("C:\\o'brien\\demo.exe", ['/S'])).toThrow('administrator rights');
    expect(() => elevatedArgs('relative.exe', [])).toThrow('administrator rights');
    expect(() => elevatedArgs('C:\\demo.exe', ['/S; calc'])).toThrow('not plain');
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
    });
    expect(code).toBe(7);
    expect(calls).toEqual(['C:\\a.exe', 'powershell.exe']);
  });
  it('any other failure to start it is an error', async () => {
    await expect(runInstaller('C:\\a.exe', [], async () => { throw failing('ENOENT'); })).rejects.toThrow('ENOENT');
  });
});
