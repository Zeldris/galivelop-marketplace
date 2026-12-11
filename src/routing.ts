// The address says which page is shown: <language base> is home and <language base><id>/ a product.

import type { Language } from './data/types';
import { languageBase, languageFromPath } from './i18n/Language';

const BASE = import.meta.env.BASE_URL;

export type Route = { page: 'home' } | { page: 'product'; id: string };

export function parseRoute(pathname: string): Route {
  const path = `${pathname}/` === BASE ? BASE : pathname;
  const rest = path.startsWith(BASE) ? path.slice(BASE.length) : path;
  const parts = rest.split('/').filter(Boolean);
  if (languageFromPath(path)) parts.shift();
  if (parts.at(-1) === 'index.html') parts.pop();
  return parts.length === 0 ? { page: 'home' } : { page: 'product', id: parts.join('/') };
}

export function routeAddress(language: Language, route: Route): string {
  const base = languageBase(language);
  return route.page === 'home' ? base : `${base}${route.id}/`;
}

/** Whether going to a route adds a history entry: not when the address is already the current one. */
export function needsPush(language: Language, route: Route, pathname: string): boolean {
  return routeAddress(language, route) !== pathname;
}

/** A click the page handles itself; with modifiers or other buttons the browser opens the link its way. */
export function isPlainClick(e: {
  button: number;
  metaKey: boolean;
  ctrlKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
}): boolean {
  return e.button === 0 && !e.metaKey && !e.ctrlKey && !e.shiftKey && !e.altKey;
}
