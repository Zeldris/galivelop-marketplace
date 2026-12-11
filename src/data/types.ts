// Data model shared by the page and, later, the catalog generator (Node): no imports and no DOM here.

export const LANGUAGES = ['es', 'gl', 'en'] as const;
export type Language = (typeof LANGUAGES)[number];

/** A text in the three languages of the site. */
export type LocalizedText = Record<Language, string>;
