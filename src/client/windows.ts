// The Windows pieces of gvmarket (decisions 37-40): finding the uninstaller in the registry of Windows, running an
// NSIS installer silently and, when Windows asks for administrator rights, running it through PowerShell.
import { win32 } from 'node:path';
import { CONTROL, isValidId } from './catalog.ts';
import { runScript } from './terminal.ts';

type Capture = (command: string, args: string[]) => Promise<{ code: number; stdout: string }>;

const UNINSTALL = 'Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall';

/**
 * The `UninstallString` of the product, from `reg query` of the key named as the product id (decision 37), in the
 * user's hive and then the machine's (both views). Undefined when there is none or `reg` fails.
 */
export async function readUninstallString(id: string, capture: Capture): Promise<string | undefined> {
  if (!isValidId(id)) throw new Error(`'${id}': not a valid product id`);
  const keys = [`HKCU\\${UNINSTALL}\\${id}`, `HKLM\\${UNINSTALL}\\${id}`, `HKLM\\Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\${id}`];
  for (const key of keys) {
    const result = await capture('reg', ['query', key, '/v', 'UninstallString']).catch(() => undefined);
    if (result?.code !== 0) continue;
    const found = /^[ \t]+UninstallString[ \t]+REG_(?:EXPAND_)?SZ[ \t]+(.+?)[ \t]*$/m.exec(result.stdout);
    if (found?.[1]) return found[1];
  }
  return undefined;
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

/** The PowerShell arguments that start `file` asking Windows for administrator rights (UAC) and wait for it. */
export function elevatedArgs(file: string, args: string[]): string[] {
  // Single quotes in PowerShell expand nothing: only the quote itself and control characters could get out.
  if (!/^[A-Za-z]:\\[^'\u0000-\u001f]+$/.test(file)) throw new Error(`'${file}': cannot be started with administrator rights`);
  if (!args.every((arg) => /^\/[A-Za-z]+$/.test(arg))) throw new Error('installer switches: not plain');
  const list = args.length > 0 ? ` -ArgumentList ${args.map((arg) => `'${arg}'`).join(',')}` : '';
  return ['-NoProfile', '-NonInteractive', '-Command', `$p = Start-Process -FilePath '${file}'${list} -Verb RunAs -Wait -PassThru; exit $p.ExitCode`];
}

/**
 * Runs an installer or uninstaller and resolves with its exit code. An executable that asks for administrator rights
 * cannot be started directly (Windows answers with an error before it starts): it is started again through PowerShell,
 * so Windows asks the person (decision 39); gvmarket never raises its own rights.
 */
export async function runInstaller(file: string, args: string[], run: typeof runScript = runScript): Promise<number> {
  try {
    return await run(file, args);
  } catch (error) {
    const code = (error as NodeJS.ErrnoException).code;
    if (code !== 'EACCES' && code !== 'UNKNOWN') throw error;
    return run('powershell.exe', elevatedArgs(file, args));
  }
}
