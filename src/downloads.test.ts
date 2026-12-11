import { describe, expect, it } from 'vitest';
import { formatDate, formatSize, mainDownload } from './downloads';
import { product } from './test/fixtures';

describe('mainDownload', () => {
  it('is the first download with a file of the detected platform', () => {
    expect(mainDownload(product, 'linux-x64')?.asset.name).toBe('demo.AppImage');
    expect(mainDownload(product, 'windows-x64')?.asset.name).toBe('demo-setup.exe');
  });

  it('is none without a platform, without downloads for it or with only instructions', () => {
    expect(mainDownload(product, null)).toBeNull();
    expect(mainDownload({ ...product, platforms: {} }, 'linux-x64')).toBeNull();
    const scriptOnly = { type: 'script' as const, instructions: { es: 'a', gl: 'b', en: 'c' } };
    const platforms = { 'linux-x64': [scriptOnly] };
    expect(mainDownload({ ...product, platforms }, 'linux-x64')).toBeNull();
  });
});

describe('formatSize', () => {
  it.each([
    [0, '0 B'],
    [999, '999 B'],
    [1000, '1 kB'],
    [1_500_000, '1.5 MB'],
    [999_999, '1 MB'],
    [2_340_000_000, '2.3 GB'],
  ])('%i bytes', (bytes, expected) => {
    expect(formatSize(bytes, 'en')).toBe(expected);
  });

  it('writes the decimals of the language', () => {
    expect(formatSize(1_500_000, 'es')).toBe('1,5 MB');
    expect(formatSize(1_500_000, 'gl')).toBe('1,5 MB');
  });
});

describe('formatDate', () => {
  it('writes the UTC day in the language', () => {
    expect(formatDate('2026-03-05T23:30:00Z', 'en')).toBe('March 5, 2026');
    expect(formatDate('2026-03-05T23:30:00Z', 'es')).toBe('5 de marzo de 2026');
  });
});
