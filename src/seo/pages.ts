// The files the build adds to the output of Vite, from its index.html and the catalog: no file access here.

import { LANGUAGES, type CatalogProduct, type Language } from '../data/types.ts';
import { fill } from '../i18n/fill.ts';
import { texts } from '../i18n/texts.ts';
import { pageTitle } from './title.ts';

export const DEFAULT_SITE = 'https://zeldris.github.io/galivelop-marketplace/';

const DESCRIPTION_MIN = 50;
const DESCRIPTION_MAX = 160;
const LOCALES: Record<Language, string> = { es: 'es_ES', gl: 'gl_ES', en: 'en_US' };
const IMAGE = { path: 'brand/gv-logo-512.png', size: '512' };
// Same rule as the manifest schema (a test compares them): the id becomes a folder of the site, next to the reserved ones.
const ID = /^[a-z0-9]+(-[a-z0-9]+)*$/;
export const RESERVED: readonly string[] = ['gl', 'en', 'assets', 'brand'];

/** Absolute base address of the site, ending in `/`. */
export function siteUrl(value: string | undefined): string {
  const text = value?.trim() || DEFAULT_SITE;
  const url = new URL(text);
  if ((url.protocol !== 'https:' && url.protocol !== 'http:') || url.search || url.hash) {
    throw new Error(`SITE_URL is not the address of a site: ${text}`);
  }
  return `${url.href.replace(/\/+$/, '')}/`;
}

const ENTITIES: Record<string, string> = { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' };

/** For HTML text and attributes, and for XML. */
function escape(text: string): string {
  return text.replace(/[&<>"']/g, (char) => ENTITIES[char]);
}

const oneLine = (text: string) => text.replace(/\s+/g, ' ').trim();

/** Cuts at a word boundary, with an ellipsis, when the text is over the limit. */
function cut(text: string): string {
  const chars = [...text];
  if (chars.length <= DESCRIPTION_MAX) return text;
  const room = chars.slice(0, DESCRIPTION_MAX).join('');
  const space = room.lastIndexOf(' ');
  // A single huge word would leave too little: then it is cut in the middle.
  const kept = space >= DESCRIPTION_MIN ? room.slice(0, space) : chars.slice(0, DESCRIPTION_MAX - 1).join('');
  return `${kept.replace(/[\s.,;:]+$/, '')}…`;
}

/** Meta description of a product: its own, completed when it is too short. */
export function productDescription(product: CatalogProduct, language: Language): string {
  let text = oneLine(product.description[language]);
  if ([...text].length < DESCRIPTION_MIN) {
    if (text && !/[.!?…]$/.test(text)) text += '.';
    const pad = fill(texts[language]['product.descriptionPad'], { name: oneLine(product.name) });
    text = text ? `${text} ${pad}` : pad;
  }
  return cut(text);
}

interface PageData {
  title: string;
  description: string;
  heading: string;
  paragraph: string;
}

function pageData(language: Language, product: CatalogProduct | undefined): PageData {
  const t = texts[language];
  if (!product) {
    return {
      title: pageTitle(language),
      description: t['home.description'],
      heading: t['home.title'],
      paragraph: t['home.intro'],
    };
  }
  return {
    title: pageTitle(language, product.name),
    description: productDescription(product, language),
    heading: product.name,
    paragraph: product.description[language],
  };
}

/** Address of a page: `<site>[gl/|en/][<id>/]`. */
function address(site: string, language: Language, id: string | undefined): string {
  return `${site}${language === 'es' ? '' : `${language}/`}${id === undefined ? '' : `${id}/`}`;
}

function headTags(site: string, language: Language, id: string | undefined, data: PageData): string {
  const url = address(site, language, id);
  const meta = (attribute: 'name' | 'property', key: string, content: string) =>
    `<meta ${attribute}="${key}" content="${escape(content)}" />`;
  const alternate = (hreflang: string, to: Language) =>
    `<link rel="alternate" hreflang="${hreflang}" href="${escape(address(site, to, id))}" />`;
  return [
    meta('name', 'description', data.description),
    `<link rel="canonical" href="${escape(url)}" />`,
    ...LANGUAGES.map((other) => alternate(other, other)),
    alternate('x-default', 'es'),
    meta('property', 'og:title', data.title),
    meta('property', 'og:description', data.description),
    meta('property', 'og:url', url),
    meta('property', 'og:type', 'website'),
    meta('property', 'og:site_name', texts[language]['home.title']),
    meta('property', 'og:locale', LOCALES[language]),
    ...LANGUAGES.filter((other) => other !== language).map((other) =>
      meta('property', 'og:locale:alternate', LOCALES[other]),
    ),
    meta('property', 'og:image', `${site}${IMAGE.path}`),
    meta('property', 'og:image:width', IMAGE.size),
    meta('property', 'og:image:height', IMAGE.size),
    meta('property', 'og:image:alt', texts[language]['seo.imageAlt']),
    meta('name', 'twitter:card', 'summary'),
  ]
    .map((tag) => `    ${tag}\n`)
    .join('');
}

/** Replaces a mark that the template must have. */
function put(html: string, mark: RegExp, value: (found: string) => string): string {
  if (!mark.test(html)) throw new Error(`index.html: ${mark} not found`);
  // A function: a `$` of the catalog is not a replacement pattern.
  return html.replace(mark, value);
}

function render(
  template: string,
  site: string,
  language: Language,
  product: CatalogProduct | undefined,
): string {
  const data = pageData(language, product);
  let html = put(template, /<html lang="[^"]*">/, () => `<html lang="${language}">`);
  html = put(html, /<title>[^<]*<\/title>/, () => `<title>${escape(data.title)}</title>`);
  html = put(html, /[ \t]*<\/head>/, (end) => headTags(site, language, product?.id, data) + end);
  return put(
    html,
    /<div id="root"><\/div>/,
    () => `<div id="root"><h1>${escape(data.heading)}</h1><p>${escape(data.paragraph)}</p></div>`,
  );
}

function checkIds(products: CatalogProduct[]) {
  const seen = new Set<string>();
  for (const { id } of products) {
    if (!ID.test(id) || RESERVED.includes(id) || seen.has(id)) {
      throw new Error(`catalog.json: product id not allowed: ${JSON.stringify(id)}`);
    }
    seen.add(id);
  }
}

/** Path inside the build folder → content, for every file to write. */
export function sitePages(template: string, products: CatalogProduct[], site: string): Map<string, string> {
  checkIds(products);
  const files = new Map<string, string>();
  const urls: string[] = [];
  for (const language of LANGUAGES) {
    for (const product of [undefined, ...products]) {
      const url = address(site, language, product?.id);
      files.set(`${url.slice(site.length)}index.html`, render(template, site, language, product));
      const lastmod = product
        ? `<lastmod>${new Date(product.publishedAt).toISOString().slice(0, 10)}</lastmod>`
        : '';
      urls.push(`  <url><loc>${escape(url)}</loc>${lastmod}</url>\n`);
    }
  }
  files.set(
    '404.html',
    put(files.get('index.html')!, /[ \t]*<\/head>/, (end) => `    <meta name="robots" content="noindex" />\n${end}`),
  );
  files.set(
    'sitemap.xml',
    '<?xml version="1.0" encoding="UTF-8"?>\n' +
      `<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${urls.join('')}</urlset>\n`,
  );
  files.set('robots.txt', `User-agent: *\nAllow: /\n\nSitemap: ${site}sitemap.xml\n`);
  return files;
}
