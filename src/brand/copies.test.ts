import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { BRAND_FILES, PORTAL_REPO, readStamp, ROOT, sha256 } from './files.ts';

const stamp = await readStamp(ROOT);

describe('brand copies', () => {
  it('the stamp lists every brand file and its commit', () => {
    expect(stamp.repo).toBe(PORTAL_REPO);
    expect(stamp.commit).toMatch(/^[0-9a-f]{40}$/);
    expect(stamp.files.map(({ source, path }) => ({ source, path }))).toEqual(BRAND_FILES);
  });

  it.each(stamp.files)('$path is not edited by hand (see docs/marca.md)', ({ path, sha256: expected }) => {
    expect(sha256(readFileSync(join(ROOT, path)))).toBe(expected);
  });
});
