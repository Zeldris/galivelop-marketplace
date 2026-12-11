import { describe, expect, it } from 'vitest';
import schema from '../../schema/galivelop-product.schema.json' with { type: 'json' };
import { LANGUAGES } from '../data/types.ts';
import { texts } from '../i18n/texts.ts';
import { product } from '../test/fixtures.ts';
import { DEFAULT_SITE, productDescription, RESERVED, sitePages, siteUrl } from './pages.ts';
import { pageTitle } from './title.ts';

const template =
  '<!doctype html>\n<html lang="es">\n  <head>\n    <title>Galivelop Marketplace</title>\n  </head>\n' +
  '  <body>\n    <div id="root"></div>\n  </body>\n</html>\n';
const site = 'https://example.test/market/';

const described = (text: string) => ({ ...product, description: { es: text, gl: text, en: text } });

describe('siteUrl', () => {
  it('ends in one slash and has a default', () => {
    expect(siteUrl('https://example.test/market')).toBe(site);
    expect(siteUrl(`${site}/`)).toBe(site);
    expect(siteUrl(undefined)).toBe(DEFAULT_SITE);
    expect(siteUrl('')).toBe(DEFAULT_SITE);
  });

  it('rejects what is not a web address', () => {
    expect(() => siteUrl('file:///tmp/site')).toThrow('not the address of a site');
    expect(() => siteUrl('/market/')).toThrow('Invalid URL');
  });
});

describe('pageTitle', () => {
  it('differs in each language', () => {
    for (const name of [undefined, 'Demo']) {
      expect(new Set(LANGUAGES.map((language) => pageTitle(language, name))).size).toBe(3);
    }
  });

  it('drops the site name when it does not fit in 60 characters', () => {
    expect(pageTitle('es', 'Demo')).toBe('Demo en Galivelop Marketplace');
    const long = 'A product with a very long name indeed';
    expect(pageTitle('es', long)).toBe(long);
  });
});

describe('productDescription', () => {
  it('completes a short one with a sentence of its language', () => {
    for (const language of LANGUAGES) {
      const text = productDescription(described('A'), language);
      expect(text.startsWith('A. ')).toBe(true);
      expect(text).toContain('Demo');
      expect(text.length).toBeGreaterThanOrEqual(50);
    }
  });

  it('cuts a long one at a word boundary', () => {
    const text = productDescription(described(`${'palabra '.repeat(40)}fin`), 'es');
    expect(text.length).toBeLessThanOrEqual(160);
    expect(text).toMatch(/^(palabra )*palabra…$/);
  });

  it('cuts a single huge word', () => {
    expect(productDescription(described('x'.repeat(300)), 'es')).toBe(`${'x'.repeat(159)}…`);
  });
});

describe('sitePages', () => {
  const files = sitePages(template, [product], site);

  it('writes home and product pages in the three languages, 404, sitemap and robots', () => {
    expect([...files.keys()].sort()).toEqual(
      [
        '404.html',
        'demo/index.html',
        'en/demo/index.html',
        'en/index.html',
        'gl/demo/index.html',
        'gl/index.html',
        'index.html',
        'robots.txt',
        'sitemap.xml',
      ].sort(),
    );
  });

  it('gives each page its language, addresses, preview and static text', () => {
    const page = files.get('gl/demo/index.html')!;
    expect(page).toContain('<html lang="gl">');
    expect(page).toContain(`<title>${pageTitle('gl', 'Demo')}</title>`);
    expect(page).toContain(`<link rel="canonical" href="${site}gl/demo/" />`);
    expect(page).toContain(`hreflang="en" href="${site}en/demo/"`);
    expect(page).toContain(`hreflang="x-default" href="${site}demo/"`);
    expect(page).toContain('property="og:locale" content="gl_ES"');
    expect(page).toContain(`property="og:image" content="${site}brand/gv-logo-512.png"`);
    expect(page).toContain('<div id="root"><h1>Demo</h1><p>Produto de proba</p></div>');
    expect(files.get('index.html')).toContain(`<p>${texts.es['home.intro']}</p>`);
  });

  it('keeps the 404 page out of search results, and only it', () => {
    expect(files.get('404.html')).toContain('<meta name="robots" content="noindex" />');
    expect(files.get('index.html')).not.toContain('noindex');
  });

  it('lists every page in the sitemap, with a date only for products', () => {
    const sitemap = files.get('sitemap.xml')!;
    expect(sitemap.match(/<url>/g)).toHaveLength(6);
    expect(sitemap).toContain(`<url><loc>${site}</loc></url>`);
    expect(sitemap).toContain(`<url><loc>${site}en/demo/</loc><lastmod>2026-03-05</lastmod></url>`);
    expect(files.get('robots.txt')).toContain(`Sitemap: ${site}sitemap.xml`);
  });

  it('escapes what comes from the catalog', () => {
    const name = `<script>"&'$&`;
    const hostile = { ...described('</p><img src=x onerror=alert(1)>'), name };
    const page = sitePages(template, [hostile], site).get('demo/index.html')!;
    expect(page).not.toContain('<script>');
    expect(page).not.toContain('<img');
    expect(page).toContain('<h1>&lt;script&gt;&quot;&amp;&#39;$&amp;</h1>');
  });

  it.each(['../out', 'a/b', '..', 'gl', 'assets', 'Demo', ''])('rejects the product id %j', (id) => {
    expect(() => sitePages(template, [{ ...product, id }], site)).toThrow('product id not allowed');
  });

  it('reserves the same ids as the manifest schema', () => {
    expect(RESERVED).toEqual(schema.properties.id.not.enum);
    expect(() => sitePages(template, [{ ...product, id: 'es' }], site)).not.toThrow();
  });

  it('rejects a repeated id', () => {
    expect(() => sitePages(template, [product, product], site)).toThrow('product id not allowed');
  });

  it('fails on a page without the expected marks', () => {
    expect(() => sitePages('<html lang="es"></html>', [], site)).toThrow('not found');
  });
});
