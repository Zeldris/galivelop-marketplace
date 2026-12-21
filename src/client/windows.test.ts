import { describe, expect, it } from 'vitest';
import { elevatedArgs, parseUninstallCommand, powershellPath, readUninstallString, runInstaller, systemRoot } from './windows.ts';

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

describe('systemRoot and powershellPath', () => {
  it('start Windows PowerShell by its full path under SystemRoot', () => {
    expect(powershellPath({ SystemRoot: 'D:\\Win' })).toBe('D:\\Win\\System32\\WindowsPowerShell\\v1.0\\powershell.exe');
  });
  it.each([{}, { SystemRoot: 'Windows' }, { SystemRoot: '\\Windows' }, { SystemRoot: '\\\\server\\share' }, { SystemRoot: '' }])(
    'fall back to C:\\Windows with %j',
    (env) => {
      expect(systemRoot(env)).toBe('C:\\Windows');
      expect(powershellPath(env)).toBe('C:\\Windows\\System32\\WindowsPowerShell\\v1.0\\powershell.exe');
    },
  );
});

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

describe('elevatedArgs', () => {
  it('builds a PowerShell call that asks Windows for administrator rights', () => {
    const args = elevatedArgs('C:\\Users\\a b\\demo.exe', ['/S']);
    expect(args.slice(0, 3)).toEqual(['-NoProfile', '-NonInteractive', '-Command']);
    expect(args[3]).toBe(
      "$ErrorActionPreference = 'Stop'; try { $p = Start-Process -FilePath 'C:\\Users\\a b\\demo.exe' -ArgumentList '/S' -Verb RunAs -Wait -PassThru } " +
        'catch { [Console]::Error.WriteLine($_.Exception.Message); exit 1 }; if ($null -eq $p -or $null -eq $p.ExitCode) { exit 1 }; exit $p.ExitCode',
    );
  });
  it('never exits 0 when the person answers No or the file cannot start', () => {
    const script = elevatedArgs('C:\\demo.exe', [])[3] as string;
    // A refused UAC is a non-terminating error unless 'Stop' turns it into one that the catch ends with 1.
    expect(script.startsWith("$ErrorActionPreference = 'Stop'; try { $p = Start-Process")).toBe(true);
    expect(script).toMatch(/catch \{[^}]*exit 1 \}/);
    expect(script).toContain('if ($null -eq $p -or $null -eq $p.ExitCode) { exit 1 }');
    expect(script.endsWith('exit $p.ExitCode')).toBe(true);
  });
  it('doubles every quote PowerShell takes as a single quote, so a path with one still works', () => {
    expect(elevatedArgs("C:\\o'brien\\demo.exe", ['/S'])[3]).toContain("-FilePath 'C:\\o''brien\\demo.exe' -ArgumentList");
    const evil = 'C:\\a\u2019; calc; \u2018\u201a\u201b.exe';
    expect(elevatedArgs(evil, [])[3]).toContain("-FilePath 'C:\\a\u2019\u2019; calc; \u2018\u2018\u201a\u201a\u201b\u201b.exe' -Verb");
  });
  it('refuses a path that could leave the quotes, and switches that are not plain', () => {
    expect(() => elevatedArgs('C:\\de\u0007mo.exe', ['/S'])).toThrow('administrator rights');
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
