// Copies the brand files from a local checkout of the Portal, as they are at a git ref. The checkout is only read.
import { execFileSync } from 'node:child_process';
import { mkdir, writeFile } from 'node:fs/promises';
import { dirname, join, resolve } from 'node:path';
import { parseArgs } from 'node:util';
import { BRAND_FILES, PORTAL_REPO, sha256, STAMP_PATH, type Stamp } from './files.ts';

/** Inside a git hook, GIT_DIR and friends would point git at this repository instead of the one given with -C. */
export function gitEnv(env: NodeJS.ProcessEnv = process.env): NodeJS.ProcessEnv {
  return Object.fromEntries(Object.entries(env).filter(([name]) => !name.startsWith('GIT_')));
}

function git(portal: string, args: string[], failure: string): Buffer {
  try {
    return execFileSync('git', ['-C', portal, ...args], {
      env: gitEnv(),
      stdio: ['ignore', 'pipe', 'pipe'],
      maxBuffer: 64 * 1024 * 1024,
    });
  } catch (error) {
    const stderr = (error as { stderr?: Buffer }).stderr?.toString().trim();
    throw new Error(`${failure}${stderr ? ` (git: ${stderr})` : ''}`);
  }
}

/** Writes the copies and the stamp under `root`. Everything is read first: on any read error nothing is written. */
export async function sync(argv: string[], root: string, log: (line: string) => void): Promise<Stamp> {
  const { values } = parseArgs({
    args: argv,
    options: {
      portal: { type: 'string', default: '../Portal-Galivelop' },
      ref: { type: 'string', default: 'origin/main' },
    },
  });
  const portal = resolve(root, values.portal);
  git(portal, ['rev-parse', '--git-dir'], `no git checkout of the Portal at ${portal} (use --portal <checkout>)`);
  const commit = git(
    portal,
    ['rev-parse', '--verify', '--end-of-options', `${values.ref}^{commit}`],
    `unknown ref "${values.ref}" in ${portal}`,
  )
    .toString()
    .trim();
  const contents = BRAND_FILES.map(({ source, path }) => ({
    source,
    path,
    content: git(portal, ['cat-file', 'blob', `${commit}:${source}`], `${source} does not exist at ${values.ref}`),
  }));

  const stamp: Stamp = {
    repo: PORTAL_REPO,
    commit,
    files: contents.map(({ source, path, content }) => ({ source, path, sha256: sha256(content) })),
  };
  for (const { path, content } of contents) {
    await mkdir(dirname(join(root, path)), { recursive: true });
    await writeFile(join(root, path), content);
  }
  await mkdir(dirname(join(root, STAMP_PATH)), { recursive: true });
  await writeFile(join(root, STAMP_PATH), `${JSON.stringify(stamp, null, 2)}\n`);
  log(`${stamp.files.length} brand files copied from ${PORTAL_REPO} at ${commit}.`);
  return stamp;
}
