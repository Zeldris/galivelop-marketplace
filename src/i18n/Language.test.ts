import { describe, expect, it } from 'vitest';
import { LANGUAGES } from '../data/types';
import { languageBase, languageFromPath } from './Language';

describe('language in the address', () => {
  it('each language reads back from its base, and Spanish has no prefix', () => {
    for (const language of LANGUAGES) {
      expect(languageFromPath(languageBase(language))).toBe(language === 'es' ? null : language);
    }
  });
});
