// The real terminal pieces of gvmarket, apart from cli.ts so they can be tested.
import { spawn } from 'node:child_process';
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

