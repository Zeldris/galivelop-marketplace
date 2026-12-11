import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { Page, type PageProps } from './App';
import type { CatalogState } from './catalog';
import { LANGUAGES, type Language } from './data/types';
import { LanguageProvider } from './i18n/Language';
import { texts } from './i18n/texts';
import { routeAddress } from './routing';
import { catalog, product } from './test/fixtures';

const ready: CatalogState = { status: 'ready', catalog };
const detail = { page: 'product', id: 'demo' } as const;

function render(props: Partial<PageProps> = {}, language: Language = 'es') {
  return renderToStaticMarkup(
    <LanguageProvider language={language} changeLanguage={() => {}}>
      <Page
        catalog={ready}
        route={{ page: 'home' }}
        platform={null}
        navigate={() => {}}
        {...props}
      />
    </LanguageProvider>,
  );
}

describe('page', () => {
  it.each(LANGUAGES)('shows the Beta badge and marks %s', (language) => {
    const html = render({}, language);
    expect(html).toContain(texts[language]['beta.badge']);
    expect(html).toContain(`lang="${language}" aria-pressed="true"`);
  });

  it.each(LANGUAGES)('says in %s that the catalog is loading, failed or empty', (language) => {
    expect(render({ catalog: { status: 'loading' } }, language)).toContain(
      texts[language]['catalog.loading'],
    );
    expect(render({ catalog: { status: 'failed' } }, language)).toContain(
      texts[language]['catalog.failed'],
    );
    const empty: CatalogState = { status: 'ready', catalog: { ...catalog, products: [] } };
    expect(render({ catalog: empty }, language)).toContain(texts[language]['home.empty']);
  });

  it('shows a card per product linking to its detail', () => {
    const html = render({}, 'gl');
    expect(html).toContain(`href="${routeAddress('gl', detail)}"`);
    expect(html).toContain(product.description.gl);
    expect(html).toContain('Versión 1.2.3');
    expect(html).toContain(`src="${product.icon}"`);
  });

  it('shows the detail with every download', () => {
    const html = render({ route: detail });
    for (const text of [
      'Versión 1.2.3',
      '5 de marzo de 2026',
      'MIT',
      `href="${product.website}"`,
      `href="${product.releaseUrl}"`,
      'demo.AppImage',
      'demo-setup.exe',
      '1,5 MB',
      'ab'.repeat(32),
      'Ejecuta el guion',
    ]) {
      expect(html).toContain(text);
    }
    // No platform detected: only the list.
    expect(html).not.toContain('boton-primario');
    expect(html).toContain(texts.es['product.downloads']);
  });

  it('puts the download of the detected platform first, once, with the others below', () => {
    const html = render({ route: detail, platform: 'windows-x64' });
    expect(html).toMatch(
      /class="boton boton-primario" href="https:\/\/example.test\/demo-setup.exe"/,
    );
    expect(html.split('href="https://example.test/demo-setup.exe"')).toHaveLength(2);
    expect(html).toContain(texts.es['product.others']);
    expect(html.indexOf('boton-primario')).toBeLessThan(html.indexOf('demo.AppImage'));
  });

  it('shows no main button when the platform has no file', () => {
    const windowsOnly = {
      ...catalog,
      products: [{ ...product, platforms: { 'windows-x64': product.platforms['windows-x64'] } }],
    };
    const html = render({
      route: detail,
      platform: 'linux-x64',
      catalog: { status: 'ready', catalog: windowsOnly },
    });
    expect(html).not.toContain('boton-primario');
    expect(html).toContain('demo-setup.exe');
  });

  it('does not make a download link out of one without a file', () => {
    const instructions = { es: 'Instala el complemento', gl: 'x', en: 'y' };
    const plugin = { type: 'plugin' as const, instructions };
    const pluginOnly = {
      ...catalog,
      products: [{ ...product, platforms: { 'linux-x64': [plugin] } }],
    };
    const html = render({
      route: detail,
      platform: 'linux-x64',
      catalog: { status: 'ready', catalog: pluginOnly },
    });
    expect(html).toContain('Instala el complemento');
    expect(html).not.toContain('boton-primario');
    expect(html).not.toContain('class="descarga-archivo"');
  });

  it.each(LANGUAGES)('says in %s that an id is unknown, with a link home', (language) => {
    const html = render({ route: { page: 'product', id: 'nope' } }, language);
    expect(html).toContain(texts[language]['notFound.text']);
    expect(html).toContain(`href="${routeAddress(language, { page: 'home' })}"`);
  });
});
