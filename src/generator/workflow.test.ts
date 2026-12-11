// Reads .github/workflows/pages.yml as text: no YAML parser among the dependencies.
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

const workflow = readFileSync(new URL('../../.github/workflows/pages.yml', import.meta.url), 'utf8');

describe('pages.yml', () => {
  it('runs the smoke test when anything the generator uses changes', () => {
    const list = /\n  pull_request:\n    paths:\n((?: {6}- .*\n)+)/.exec(workflow)?.[1] ?? '';
    const paths = [...list.matchAll(/- "(.*)"/g)].map((match) => match[1]);
    expect(paths).toEqual(
      expect.arrayContaining(['src/data/**', 'src/generator/**', 'package.json', 'package-lock.json', 'tsconfig*.json']),
    );
  });

  it('runs one whole publication at a time, apart from pull requests', () => {
    expect(workflow).toMatch(/^concurrency:\n  group: pages-\$\{\{ github\.ref \}\}\n  cancel-in-progress: false\n/m);
    // A job group would not order the builds.
    expect(workflow).not.toMatch(/^ +concurrency:/m);
  });
});
