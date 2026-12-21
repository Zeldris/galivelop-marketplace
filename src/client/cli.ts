// gvmarket entry point: wires the real environment into the commands.
import { homedir } from 'node:os';
import { run, type Deps } from './commands.ts';
import { capture, confirm, hasCommand, runScript } from './terminal.ts';
import { readUninstallString, runInstaller } from './windows.ts';

const deps: Deps = {
  env: process.env,
  home: homedir(),
  fetch: globalThis.fetch,
  stdout: (text) => void process.stdout.write(text),
  stderr: (text) => void process.stderr.write(text),
  confirm,
  isTTY: Boolean(process.stdin.isTTY && process.stderr.isTTY),
  runScript,
  hasCommand: (name) => hasCommand(name),
  capture,
  platform: process.platform === 'win32' ? 'windows-x64' : 'linux-x64',
  runInstaller: (file, args, verify) => runInstaller(file, args, runScript, process.env, verify),
  uninstallString: (id) => readUninstallString(id, capture),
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
