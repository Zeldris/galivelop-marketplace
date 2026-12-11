// Drift check: the Portal's main against the stamp. It warns (GitHub Actions annotation) and never fails the build.
import type { Fetch } from '../generator/github.ts';
import { readStamp, sha256 } from './files.ts';

const TIMEOUT_MS = 15_000;

export async function check(root: string, fetch: Fetch, log: (line: string) => void): Promise<void> {
  const warn = (message: string) =>
    log(`::warning::${message.replaceAll('%', '%25').replaceAll('\r', '%0D').replaceAll('\n', '%0A')}`);
  const reason = (error: unknown) => {
    if (!(error instanceof Error)) return String(error);
    return error.cause instanceof Error ? `${error.message}: ${error.cause.message}` : error.message;
  };

  try {
    const stamp = await readStamp(root);
    const problems = await Promise.all(
      stamp.files.map(async ({ source, sha256: expected }) => {
        try {
          const url = `https://raw.githubusercontent.com/${stamp.repo}/main/${source}`;
          const response = await fetch(url, { signal: AbortSignal.timeout(TIMEOUT_MS) });
          if (!response.ok) return `brand check: ${source}: HTTP ${response.status}. Drift unknown.`;
          if (sha256(new Uint8Array(await response.arrayBuffer())) === expected) return undefined;
          return `brand drift: ${source} changed in ${stamp.repo} since ${stamp.commit.slice(0, 7)}. Run npm run brand:sync.`;
        } catch (error) {
          return `brand check: ${source}: ${reason(error)}. Drift unknown.`;
        }
      }),
    );
    const found = problems.filter((problem) => problem !== undefined);
    found.forEach(warn);
    if (!found.length) log(`brand check: ${stamp.files.length} files match ${stamp.repo} main.`);
  } catch (error) {
    warn(`brand check: ${reason(error)}`);
  }
}
