import type { Platform } from './data/types';

/** The platform of the visitor, from what the browser says; null when no download of the catalog fits. */
export function detectPlatform({
  userAgent,
  platform,
}: {
  userAgent: string;
  platform: string;
}): Platform | null {
  if (/Android|iPhone|iPad|iPod|Macintosh|Windows Phone|Xbox/.test(userAgent)) return null;
  // Some browsers ask for the desktop site with an x86_64 user agent; `navigator.platform` still says ARM.
  if (/\b(arm|aarch64)/i.test(platform)) return null;
  if (/Windows NT/.test(userAgent)) return 'windows-x64';
  return /Linux x86_64/.test(userAgent) ? 'linux-x64' : null;
}
