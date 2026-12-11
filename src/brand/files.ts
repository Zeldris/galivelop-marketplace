// What is copied from the Portal's brand, and the stamp that records from which commit (src/brand/portal-stamp.json).
import { createHash } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

export const PORTAL_REPO = 'Zeldris/Portal-Galivelop';
export const STAMP_PATH = 'src/brand/portal-stamp.json';
export const ROOT = fileURLToPath(new URL('../../', import.meta.url));

/** `source`: path in the Portal; `path`: the copy here. Copies are byte-exact and are never edited by hand. */
export const BRAND_FILES = [
  { source: 'src/estilos/base.css', path: 'src/styles/portal/base.css' },
  { source: 'front/tokens.json', path: 'src/styles/portal/tokens.json' },
  { source: 'public/marca/gv-logo.svg', path: 'public/brand/gv-logo.svg' },
  { source: 'public/marca/gv-logo-512.png', path: 'public/brand/gv-logo-512.png' },
] as const;

export interface Stamp {
  repo: string;
  commit: string;
  files: { source: string; path: string; sha256: string }[];
}

export const sha256 = (content: Uint8Array): string => createHash('sha256').update(content).digest('hex');

export async function readStamp(root: string): Promise<Stamp> {
  return JSON.parse(await readFile(join(root, STAMP_PATH), 'utf8')) as Stamp;
}
