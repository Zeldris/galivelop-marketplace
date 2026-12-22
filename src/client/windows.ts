// The Windows pieces of gvmarket (decisions 37-40): finding the uninstaller in the registry of Windows, running an
// NSIS installer silently and, when Windows asks for administrator rights, running it through PowerShell.
import { win32 } from 'node:path';
import { CONTROL, isValidId } from './catalog.ts';
import { runScript } from './terminal.ts';

type Capture = (command: string, args: string[]) => Promise<{ code: number; stdout: string }>;

/**
 * The Windows folder, from `SystemRoot` when it is an absolute path with a drive letter, else `C:\Windows`. Windows
 * tools are started by their full path: by name, the search would look in the current folder first.
 */
export function systemRoot(env: NodeJS.ProcessEnv = process.env): string {
  const root = env.SystemRoot ?? env.SYSTEMROOT;
  return root && /^[A-Za-z]:\\/.test(root) && !CONTROL.test(root) ? win32.normalize(root) : 'C:\\Windows';
}

/** The full path of Windows PowerShell under the Windows folder. */
export const powershellPath = (env: NodeJS.ProcessEnv = process.env): string =>
  win32.join(systemRoot(env), 'System32', 'WindowsPowerShell', 'v1.0', 'powershell.exe');

/** Where an uninstall key may be: the user's hive and then the machine's, both views. */
const BRANCHES = [
  { hive: 'CurrentUser', name: 'HKEY_CURRENT_USER', software: 'Software' },
  { hive: 'LocalMachine', name: 'HKEY_LOCAL_MACHINE', software: 'Software' },
  { hive: 'LocalMachine', name: 'HKEY_LOCAL_MACHINE', software: 'Software\\WOW6432Node' },
] as const;

/** What the script answers when the key does not exist. PowerShell also exits 1 for reasons of its own, so it takes a code and a text. */
const NO_KEY = { code: 3, stdout: 'no key' };

/**
 * The PowerShell script that writes the `UninstallString` of the key `id` in UTF-8 and exits 0; when it is certain
 * that the key does not exist, it answers `NO_KEY`; anything else (no value, no permission, any error) exits 1.
 * Certain is listing its parent and not seeing it: opening a missing key and other failures look the same.
 * `reg query` is not used: it writes to a pipe in the console code page, so a path such as `C:\Users\José` would not
 * survive.
 */
function readValueScript({ hive, name, software }: (typeof BRANCHES)[number], id: string): string {
  const parent = `${software}\\Microsoft\\Windows\\CurrentVersion`;
  return [
    "$ErrorActionPreference = 'Stop'",
    '[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false',
    `try { $c = [Microsoft.Win32.Registry]::${hive}.OpenSubKey('${parent}'); if ($null -eq $c) { throw 'unreadable' }; $missing = $c.GetSubKeyNames() -notcontains 'Uninstall'; if (-not $missing) { $u = $c.OpenSubKey('Uninstall'); if ($null -eq $u) { throw 'unreadable' }; $missing = $u.GetSubKeyNames() -notcontains '${id}' } } catch { exit 1 }`,
    `if ($missing) { [Console]::Out.Write('${NO_KEY.stdout}'); exit ${NO_KEY.code} }`,
    `try { $v = (Get-ItemProperty -LiteralPath 'Registry::${name}\\${parent}\\Uninstall\\${id}' -Name 'UninstallString').UninstallString } catch { exit 1 }`,
    "if ($v -isnot [string] -or $v -eq '') { exit 1 }",
    '[Console]::Out.Write($v)',
    'exit 0',
  ].join('; ');
}

/** `missing`: every place was read and the key is in none. `unknown`: some place could not be read, or its key has no value. */
export type UninstallLookup = { kind: 'found'; value: string } | { kind: 'missing' } | { kind: 'unknown' };

/**
 * The `UninstallString` of the product, from the key named as the product id (decision 37), in the user's hive and
 * then the machine's (both views), read through PowerShell.
 */
export async function readUninstallString(id: string, capture: Capture, env: NodeJS.ProcessEnv = process.env): Promise<UninstallLookup> {
  // The id goes inside single quotes of the script: only a valid id (lowercase letters, digits and dashes) gets there.
  if (!isValidId(id)) throw new Error(`'${id}': not a valid product id`);
  let missing = 0;
  for (const branch of BRANCHES) {
    const result = await capture(powershellPath(env), ['-NoProfile', '-NonInteractive', '-Command', readValueScript(branch, id)]).catch(() => undefined);
    const value = result?.stdout.replace(/^\uFEFF/, '').replace(/[\r\n]+$/, '') ?? '';
    if (result?.code === 0 && value.trim()) return { kind: 'found', value };
    if (result?.code === NO_KEY.code && value === NO_KEY.stdout) missing++;
  }
  return { kind: missing === BRANCHES.length ? 'missing' : 'unknown' };
}

/**
 * An `UninstallString` as a command to run without a shell: an absolute local `.exe`, quoted or not, with the
 * plain switches (`/currentuser`) it carries, and `/S` for silence. Anything else is refused (undefined).
 */
export function parseUninstallCommand(value: string): { file: string; args: string[] } | undefined {
  const text = value.trim();
  const found = /^"([^"]+)"((?:[ \t]+\/[A-Za-z]+)*)$/.exec(text) ?? /^(\S+\.exe)((?:[ \t]+\/[A-Za-z]+)*)$/i.exec(text);
  if (!found) return undefined;
  const file = found[1] as string;
  if (CONTROL.test(file) || !/^[A-Za-z]:\\/.test(file) || !/\.exe$/i.test(file) || !win32.isAbsolute(file)) return undefined;
  const args = (found[2] as string).split(/\s+/).filter((arg) => arg && arg.toLowerCase() !== '/s');
  return { file, args: [...args, '/S'] };
}

/**
 * The PowerShell arguments that start `file` asking Windows for administrator rights (UAC) and wait for it. Any
 * failure to start it (the person answers No, the file cannot run) or a missing exit code exits 1, never 0.
 */
export function elevatedArgs(file: string, args: string[]): string[] {
  // Single quotes in PowerShell expand nothing: only a quote and control characters could get out. PowerShell also
  // takes U+2018-U+201B as single quotes, so every one of them is doubled, which keeps it as a literal character.
  if (!/^[A-Za-z]:\\[^\u0000-\u001f\u007f]+$/.test(file)) throw new Error(`'${file}': cannot be started with administrator rights`);
  if (!args.every((arg) => /^\/[A-Za-z]+$/.test(arg))) throw new Error('installer switches: not plain');
  const quoted = file.replace(/['\u2018-\u201b]/g, (quote) => quote + quote);
  const list = args.length > 0 ? ` -ArgumentList ${args.map((arg) => `'${arg}'`).join(',')}` : '';
  const start = `$p = Start-Process -FilePath '${quoted}'${list} -Verb RunAs -Wait -PassThru`;
  // Without 'Stop', a refused UAC only ends the Start-Process statement: $p is $null and `exit $p.ExitCode` exits 0.
  return [
    '-NoProfile',
    '-NonInteractive',
    '-Command',
    `$ErrorActionPreference = 'Stop'; try { ${start} } catch { [Console]::Error.WriteLine($_.Exception.Message); exit 1 }; if ($null -eq $p -or $null -eq $p.ExitCode) { exit 1 }; exit $p.ExitCode`,
  ];
}

/**
 * Runs an installer or uninstaller and resolves with its exit code. An executable that asks for administrator rights
 * cannot be started directly (Windows answers with an error before it starts): it is started again through PowerShell,
 * so Windows asks the person (decision 39); gvmarket never raises its own rights.
 */
export async function runInstaller(
  file: string,
  args: string[],
  run: typeof runScript = runScript,
  env: NodeJS.ProcessEnv = process.env,
  verify?: () => Promise<boolean>,
): Promise<number> {
  try {
    return await run(file, args);
  } catch (error) {
    const code = (error as NodeJS.ErrnoException).code;
    if (code !== 'EACCES' && code !== 'UNKNOWN') throw error;
    // The person may take a while to answer: the file is checked again right before it runs with administrator rights.
    if (verify && !(await verify())) throw new Error(`'${file}': changed before running it with administrator rights; nothing was run`);
    return run(powershellPath(env), elevatedArgs(file, args));
  }
}
