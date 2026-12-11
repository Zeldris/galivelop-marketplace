import { describe, expect, it } from 'vitest';
import { detectPlatform } from './platform';

const CHROME = 'AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36';

describe('detectPlatform', () => {
  it.each([
    ['Windows', `Mozilla/5.0 (Windows NT 10.0; Win64; x64) ${CHROME}`, 'Win32', 'windows-x64'],
    ['desktop Linux', `Mozilla/5.0 (X11; Linux x86_64) ${CHROME}`, 'Linux x86_64', 'linux-x64'],
    [
      'SteamOS (Firefox)',
      'Mozilla/5.0 (X11; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0',
      'Linux x86_64',
      'linux-x64',
    ],
    ['macOS', `Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) ${CHROME}`, 'MacIntel', null],
    ['Android', `Mozilla/5.0 (Linux; Android 10; K) ${CHROME}`, 'Linux armv81', null],
    [
      'Android asking for the desktop site',
      `Mozilla/5.0 (X11; Linux x86_64) ${CHROME}`,
      'Linux aarch64',
      null,
    ],
    ['iPhone', 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X)', 'iPhone', null],
    ['ARM Linux', 'Mozilla/5.0 (X11; Linux aarch64; rv:140.0) Firefox/140.0', 'Linux aarch64', null],
    ['ChromeOS', `Mozilla/5.0 (X11; CrOS x86_64 14541.0.0) ${CHROME}`, 'Linux x86_64', null],
    ['unknown', 'curl/8.0', '', null],
  ])('%s', (_name, userAgent, platform, expected) => {
    expect(detectPlatform({ userAgent, platform })).toBe(expected);
  });
});
