// gvmarket entry point: wires the real environment into the commands.
import { spawn } from 'node:child_process';
import { homedir } from 'node:os';
import { createInterface } from 'node:readline/promises';
import { run, type Deps } from './commands.ts';

async function confirm(prompt: string): Promise<boolean> {
  const readline = createInterface({ input: process.stdin, output: process.stderr });
  try {
    const answer = (await readline.question(`${prompt} [y/N] `)).trim().toLowerCase();
    return ['y', 'yes', 's', 'si', 'sí'].includes(answer);
  } finally {
    readline.close();
  }
}

const runScript = (command: string, args: string[]): Promise<number> =>
  new Promise((resolve, reject) => {
    const child = spawn(command, args, { stdio: 'inherit' });
    child.on('error', reject);
    child.on('close', (code) => resolve(code ?? 1));
  });

const deps: Deps = {
  env: process.env,
  home: homedir(),
  fetch: globalThis.fetch,
  stdout: (text) => void process.stdout.write(text),
  stderr: (text) => void process.stderr.write(text),
  confirm,
  isTTY: Boolean(process.stdin.isTTY && process.stderr.isTTY),
  runScript,
};

// No top-level await: the executable is bundled as CommonJS.
run(process.argv.slice(2), deps).then(
  (code) => {
    process.exitCode = code;
  },
  (error: unknown) => {
    process.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`);
    process.exitCode = 1;
  },
);
