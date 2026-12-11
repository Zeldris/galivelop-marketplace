// The real terminal pieces of gvmarket, apart from cli.ts so they can be tested.
import { execFile, spawn } from 'node:child_process';
import { constants } from 'node:fs';
import { access } from 'node:fs/promises';
import { delimiter, isAbsolute, join } from 'node:path';
import { createInterface } from 'node:readline/promises';
import type { Readable } from 'node:stream';

export async function confirm(prompt: string, input: Readable = process.stdin): Promise<boolean> {
  const readline = createInterface({ input, output: process.stderr });
  try {
    // EOF on stdin closes the interface without answering: that is a no.
    const closed = new Promise<null>((resolve) => readline.once('close', () => resolve(null)));
    const answer = await Promise.race([readline.question(`${prompt} [y/N] `), closed]);
    if (answer === null) return false;
    return ['y', 'yes', 's', 'si', 'sí'].includes(answer.trim().toLowerCase());
  } finally {
    readline.close();
  }
}

export const runScript = (command: string, args: string[]): Promise<number> =>
  new Promise((resolve, reject) => {
    const child = spawn(command, args, { stdio: 'inherit' });
    child.on('error', reject);
    child.on('close', (code) => resolve(code ?? 1));
  });


/** Whether `name` is an executable file in one of the absolute folders of PATH. */
export async function hasCommand(name: string, path = process.env.PATH ?? ''): Promise<boolean> {
  for (const folder of path.split(delimiter)) {
    if (!folder || !isAbsolute(folder)) continue;
    try {
      await access(join(folder, name), constants.X_OK);
      return true;
    } catch {
      // next folder
    }
  }
  return false;
}

/** Runs `command` with `args`, without a shell, and resolves with its exit code and standard output. */
export const capture = (command: string, args: string[]): Promise<{ code: number; stdout: string }> =>
  new Promise((resolve, reject) => {
    execFile(command, args, { encoding: 'utf8', maxBuffer: 1024 * 1024 }, (error, stdout) => {
      if (error && typeof error.code !== 'number') reject(error);
      else resolve({ code: error ? (error.code as unknown as number) : 0, stdout });
    });
  });
