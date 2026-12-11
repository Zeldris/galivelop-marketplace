import { describe, expect, it } from 'vitest';
import { LANGUAGES } from './data/types';
import { isPlainClick, needsPush, parseRoute, routeAddress, type Route } from './routing';

const BASE = import.meta.env.BASE_URL;

describe('routing', () => {
  it('every route of every language reads back from its address', () => {
    const routes: Route[] = [{ page: 'home' }, { page: 'product', id: 'demo' }];
    for (const language of LANGUAGES) {
      for (const route of routes) expect(parseRoute(routeAddress(language, route))).toEqual(route);
    }
  });

  it('writes Spanish without a prefix', () => {
    expect(routeAddress('es', { page: 'product', id: 'demo' })).toBe(`${BASE}demo/`);
    expect(routeAddress('gl', { page: 'product', id: 'demo' })).toBe(`${BASE}gl/demo/`);
  });

  it('accepts addresses without the final slash or with index.html', () => {
    expect(parseRoute(`${BASE}en`)).toEqual({ page: 'home' });
    expect(parseRoute(`${BASE}gl/index.html`)).toEqual({ page: 'home' });
    expect(parseRoute(BASE.replace(/\/$/, '') || '/')).toEqual({ page: 'home' });
    expect(parseRoute(`${BASE}gl/demo`)).toEqual({ page: 'product', id: 'demo' });
  });

  it('keeps a longer path as an id that no product has', () => {
    expect(parseRoute(`${BASE}a/b/`)).toEqual({ page: 'product', id: 'a/b' });
  });

  it('adds no history entry for the address already shown', () => {
    expect(needsPush('es', { page: 'home' }, BASE)).toBe(false);
    expect(needsPush('gl', { page: 'product', id: 'demo' }, `${BASE}gl/demo/`)).toBe(false);
    expect(needsPush('es', { page: 'home' }, `${BASE}demo/`)).toBe(true);
    expect(needsPush('en', { page: 'home' }, BASE)).toBe(true);
  });

  it('leaves modified and non-primary clicks to the browser', () => {
    const plain = { button: 0, metaKey: false, ctrlKey: false, shiftKey: false, altKey: false };
    expect(isPlainClick(plain)).toBe(true);
    expect(isPlainClick({ ...plain, ctrlKey: true })).toBe(false);
    expect(isPlainClick({ ...plain, button: 1 })).toBe(false);
  });
});
