// The command line of the generator, with its dependencies injected for the tests.
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { dirname } from 'node:path';
import { parseArgs } from 'node:util';
import { generateCatalog } from './generate.ts';
import { createGitHub, type Fetch } from './github.ts';
import { loadPrevious } from './previous.ts';
import { validateProductList } from './validate.ts';

/** Counts the failures that another run may not have: network, 429, 5xx and a 403 from the rate limit. */
function watchTransient(fetch: Fetch) {
  const seen = { failures: 0 };
  const watched: Fetch = async (url, init) => {
    try {
      const response = await fetch(url, init);
      const { status, headers } = response;
      const limited = status === 403 && (headers.get('x-ratelimit-remaining') === '0' || headers.has('retry-after'));
      if (status === 429 || status >= 500 || limited) seen.failures++;
      // Read here, so a connection lost halfway through the body counts too.
      const body = await response.arrayBuffer();
      return new Response(body.byteLength ? body : null, { status, headers });
    } catch (error) {
      seen.failures++;
      throw error;
    }
  };
  return { fetch: watched, seen };
}

export interface Dependencies {
  fetch: Fetch;
  env: Record<string, string | undefined>;
  log: (line: string) => void;
  now: Date;
}

/** Writes the catalog and returns the exit code. */
export async function run(argv: string[], { fetch, env, log, now }: Dependencies): Promise<number> {
  const token = env.GITHUB_TOKEN?.trim() || undefined;
  const counts = { warning: 0, notice: 0 };
  // GitHub workflow command; an error text must never carry the token into the log.
  const command = (kind: 'error' | 'warning' | 'notice', message: string) => {
    const safe = token ? message.replaceAll(token, '***') : message;
    log(`::${kind}::${safe.replaceAll('%', '%25').replaceAll('\r', '%0D').replaceAll('\n', '%0A')}`);
  };
  const report = (kind: 'warning' | 'notice') => (message: string) => {
    counts[kind]++;
    command(kind, message);
  };

  try {
    const { values } = parseArgs({
      args: argv,
      options: {
        products: { type: 'string', default: 'products.json' },
        previous: { type: 'string' },
        out: { type: 'string', default: 'public/catalog.json' },
        // Also fail if a repository of the list could not be read from GitHub.
        smoke: { type: 'boolean', default: false },
      },
    });
    const list = validateProductList(JSON.parse(await readFile(values.products, 'utf8')));
    if (!list.ok) throw new Error(`invalid ${values.products}: ${list.errors.join('; ')}`);

    const previous = values.previous === undefined ? [] : await loadPrevious(values.previous, fetch);
    const api = watchTransient(fetch);
    let unreadable = 0;
    const catalog = await generateCatalog({
      repos: list.value.repos,
      previous,
      github: createGitHub(api.fetch, token),
      now,
      warn: report('warning'),
      notice: report('notice'),
      unreadable: () => unreadable++,
    });
    // With nothing to fall back on, a product missed by a passing failure would be published as gone.
    const listed = new Set(list.value.repos.map((repo) => repo.toLowerCase()));
    const fallback = previous.some((product) => listed.has(product.repo.toLowerCase()));
    if (values.previous !== undefined && !fallback && api.seen.failures > 0) {
      throw new Error(
        'no previous catalog entry for any repository of the list and GitHub failed temporarily ' +
          `(${api.seen.failures} requests): catalog not written`,
      );
    }
    await mkdir(dirname(values.out), { recursive: true });
    await writeFile(values.out, `${JSON.stringify(catalog, null, 2)}\n`);
    log(
      `${values.out}: ${catalog.products.length} products from ${list.value.repos.length} repositories, ` +
        `${counts.warning} warnings, ${counts.notice} notices.`,
    );
    if (values.smoke && unreadable > 0) {
      throw new Error(`smoke test: ${unreadable} of ${list.value.repos.length} repositories could not be read from GitHub`);
    }
    return 0;
  } catch (error) {
    command('error', error instanceof Error ? error.message : String(error));
    return 1;
  }
}
