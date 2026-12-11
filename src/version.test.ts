import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

const read = (name: string) => readFileSync(new URL(`../${name}`, import.meta.url), 'utf8');
const { version } = JSON.parse(read('package.json')) as { version: string };

describe('release version', () => {
  it('README states the version of package.json', () => {
    expect(read('README.md').match(/^Status: (\d+\.\d+\.\d+)/m)?.[1]).toBe(version);
  });

  it('the first CHANGELOG release is the version of package.json', () => {
    expect(read('CHANGELOG.md').match(/^## (\d+\.\d+\.\d+)/m)?.[1]).toBe(version);
  });
});
