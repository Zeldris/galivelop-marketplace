// The title of each page: the build writes it in the HTML and the app sets it again, so both come from here.

import type { Language } from '../data/types.ts';
import { fill } from '../i18n/fill.ts';
import { texts } from '../i18n/texts.ts';

/** Longest title search results show whole. */
const TITLE_MAX = 60;

/** Without a product name, the home title. */
export function pageTitle(language: Language, name?: string): string {
  if (name === undefined) return texts[language]['home.pageTitle'];
  const title = fill(texts[language]['product.pageTitle'], { name });
  return title.length <= TITLE_MAX ? title : name;
}
