import { describe, expect, it } from 'vitest';
import { message, MESSAGES, pickLanguage } from './messages.ts';

describe('messages', () => {
  it('has the same keys in es, gl and en', () => {
    const keys = Object.keys(MESSAGES.en).sort();
    expect(Object.keys(MESSAGES.es).sort()).toEqual(keys);
    expect(Object.keys(MESSAGES.gl).sort()).toEqual(keys);
  });
  it('keeps the same placeholders in the three languages', () => {
    const holes = (text: string) => (text.match(/\{\w+\}/g) ?? []).sort();
    for (const key of Object.keys(MESSAGES.en) as (keyof typeof MESSAGES.en)[]) {
      expect(holes(MESSAGES.es[key]), key).toEqual(holes(MESSAGES.en[key]));
      expect(holes(MESSAGES.gl[key]), key).toEqual(holes(MESSAGES.en[key]));
    }
  });
  it('fills the values', () => {
    expect(message('es', 'removed', { id: 'x' })).toBe("Quitado 'x'.");
  });
});

describe('pickLanguage', () => {
  it('takes the first variable that is set and not empty', () => {
    expect(pickLanguage({ LC_ALL: 'gl_ES.UTF-8', LANG: 'es_ES' })).toBe('gl');
    expect(pickLanguage({ LC_ALL: '', LC_MESSAGES: 'es_ES.UTF-8', LANG: 'en_US' })).toBe('es');
    expect(pickLanguage({ LANG: 'es_ES.UTF-8' })).toBe('es');
  });
  it('falls back to en', () => {
    expect(pickLanguage({})).toBe('en');
    expect(pickLanguage({ LANG: 'fr_FR.UTF-8' })).toBe('en');
    expect(pickLanguage({ LC_ALL: 'C', LANG: 'es_ES' })).toBe('en');
  });
});
