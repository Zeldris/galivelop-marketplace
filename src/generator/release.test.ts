import { describe, expect, it } from 'vitest';
import { isPrereleaseTag, parseChecksums } from './release.ts';

// Hostile input from a product repository must not hang the build.
const elapsed = (run: () => void): number => {
  const start = performance.now();
  run();
  return performance.now() - start;
};

describe('isPrereleaseTag', () => {
  it('stays fast on a long tag that almost matches', () => {
    const tag = `1b${'1'.repeat(26)}x`;
    expect(elapsed(() => expect(isPrereleaseTag(tag)).toBe(false))).toBeLessThan(200);
  });

  it('recognizes numbered a and b suffixes', () => {
    for (const tag of ['v1.0.0b', 'v2.0.0a1', '1.0.0-b.2', '1.0.0b1-2+build']) expect(isPrereleaseTag(tag)).toBe(true);
  });
});

describe('parseChecksums', () => {
  const hash = 'A'.repeat(64);

  it('stays fast on a long line that does not match', () => {
    const line = `${hash}${' '.repeat(2000)}x\ry`;
    expect(elapsed(() => expect(parseChecksums(line).size).toBe(0))).toBeLessThan(200);
  });

  it('reads names with spaces, the binary mark and CRLF', () => {
    const sums = parseChecksums(`${hash} *a b.exe  \r\n`);
    expect(sums.get('a b.exe')).toBe(hash.toLowerCase());
  });
});
