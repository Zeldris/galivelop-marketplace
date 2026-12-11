// Pure rules about releases and their files.
import type { Release } from './github.ts';

const PRERELEASE_WORD = /(?<![a-z])(alpha|beta|rc)(?![a-z])/i;
// `a` and `b` only count right after the version number: v1.0.0b, v2.0.0a1.
// Tags and SHA256SUMS come from third parties: keep these regexes free of ambiguous repetition (backtracking).
const PRERELEASE_LETTER = /\d[-._]?[ab]([-._]?\d[\d._-]*)?(\+.*)?$/i;
const VERSION = /^v?(\d+(?:\.\d+)*)(?:[-+](\d+))?/i;

export const isPrereleaseTag = (tag: string): boolean => PRERELEASE_WORD.test(tag) || PRERELEASE_LETTER.test(tag);

function versionOf(tag: string): { numbers: number[]; build: number } | null {
  const match = VERSION.exec(tag);
  return match ? { numbers: match[1].split('.').map(Number), build: Number(match[2] ?? 0) } : null;
}

/** Positive when `a` is newer. A numeric tag outranks a non-numeric one; otherwise the publication date decides. */
function compare(a: Release, b: Release): number {
  const x = versionOf(a.tag_name);
  const y = versionOf(b.tag_name);
  if (x && y) {
    for (let i = 0; i < Math.max(x.numbers.length, y.numbers.length); i++) {
      const difference = (x.numbers[i] ?? 0) - (y.numbers[i] ?? 0);
      if (difference !== 0) return difference;
    }
    // The build number (1.2.3-4) only breaks ties, so 1.2.3-4 never outranks 1.2.3.1 or 1.2.4.
    if (x.build !== y.build) return x.build - y.build;
  } else if (x || y) {
    return x ? 1 : -1;
  }
  return Date.parse(a.published_at) - Date.parse(b.published_at);
}

export function latestStable(releases: Release[]): Release | undefined {
  return releases
    .filter((release) => !release.draft && !release.prerelease && !isPrereleaseTag(release.tag_name))
    .sort((a, b) => compare(b, a))[0];
}

/** `*` is the only wildcard; the whole name must match, case-sensitive. */
export function matchesPattern(pattern: string, name: string): boolean {
  const parts = pattern.split('*');
  if (parts.length === 1) return name === pattern;
  const first = parts[0];
  const last = parts[parts.length - 1];
  if (name.length < first.length + last.length || !name.startsWith(first) || !name.endsWith(last)) return false;
  let from = first.length;
  const end = name.length - last.length;
  for (const part of parts.slice(1, -1)) {
    const at = name.indexOf(part, from);
    if (at < 0 || at + part.length > end) return false;
    from = at + part.length;
  }
  return true;
}

/** File name to lowercase hash, from the lines `<hex> [*]name` of a SHA256SUMS file. */
export function parseChecksums(text: string): Map<string, string> {
  const sums = new Map<string, string>();
  for (const line of text.split('\n')) {
    const match = /^([0-9a-f]{64})[ \t]+\*?(\S.*)$/i.exec(line.trimEnd());
    if (match) sums.set(match[2], match[1].toLowerCase());
  }
  return sums;
}
