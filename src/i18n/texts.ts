// Interface texts. Spanish is the reference: Galician and English have the same keys (the types enforce it).

import type { Language } from '../data/types';

const es = {
  'home.title': 'Galivelop Marketplace',
  'home.soon': 'Pronto podrás descargar desde aquí los productos de Galivelop.',
  'language.label': 'Idioma',
};

export type TextKey = keyof typeof es;

const gl: Record<TextKey, string> = {
  'home.title': 'Galivelop Marketplace',
  'home.soon': 'Axiña poderás descargar desde aquí os produtos de Galivelop.',
  'language.label': 'Idioma',
};

const en: Record<TextKey, string> = {
  'home.title': 'Galivelop Marketplace',
  'home.soon': 'Soon you will be able to download the Galivelop products from here.',
  'language.label': 'Language',
};

export const texts: Record<Language, Record<TextKey, string>> = { es, gl, en };
