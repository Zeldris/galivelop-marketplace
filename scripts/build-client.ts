// Builds dist-client/gvmarket (Linux x86_64) or dist-client/gvmarket.exe (Windows x86_64): an executable (Node SEA) that needs no Node installed.
// Each one is built on its own system: the executable carries the Node binary of whoever builds it.
// Bundles src/client/cli.ts to one CommonJS file, makes a SEA blob, copies this Node binary and injects the blob.
import { execFileSync } from 'node:child_process';
import { copyFileSync, chmodSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { build } from 'vite';

if ((process.platform !== 'linux' && process.platform !== 'win32') || process.arch !== 'x64') {
  throw new Error(`gvmarket is built for linux x64 and windows x64 only; this is ${process.platform} ${process.arch}`);
}
const windows = process.platform === 'win32';

// Paths come from the repository root, not from the current directory.
const root = join(import.meta.dirname, '..');
const out = join(root, 'dist-client');
const bundle = join(out, 'gvmarket.cjs');
const config = join(out, 'sea-config.json');
const blob = join(out, 'gvmarket.blob');
const exe = join(out, windows ? 'gvmarket.exe' : 'gvmarket');

rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });

await build({
  root,
  configFile: false,
  publicDir: false,
  logLevel: 'warn',
  build: {
    ssr: join(root, 'src/client/cli.ts'),
    outDir: out,
    emptyOutDir: false,
    minify: false,
    target: 'node22',
    rollupOptions: { output: { format: 'cjs', entryFileNames: 'gvmarket.cjs', codeSplitting: false } },
  },
  ssr: { noExternal: true },
});

writeFileSync(config, JSON.stringify({ main: bundle, output: blob, disableExperimentalSEAWarning: true }));
execFileSync(process.execPath, ['--experimental-sea-config', config], { stdio: 'inherit' });
// The executable carries the Node binary of whoever builds it (~125 MB). postject warns about `.note.100`; that is expected.
copyFileSync(process.execPath, exe);
if (!windows) chmodSync(exe, 0o755);
// postject runs through node, not through node_modules/.bin, which on Windows holds .cmd files.
// The fuse UUID is fixed by Node: https://nodejs.org/api/single-executable-applications (checked 2026-12-11).
execFileSync(
  process.execPath,
  [join(root, 'node_modules/postject/dist/cli.js'), exe, 'NODE_SEA_BLOB', blob, '--sentinel-fuse', 'NODE_SEA_FUSE_fce680ab2cc467b6e072b8b5df1996b2'],
  { stdio: 'inherit' },
);
for (const file of [bundle, config, blob]) rmSync(file);
console.log(`built ${exe}`);
