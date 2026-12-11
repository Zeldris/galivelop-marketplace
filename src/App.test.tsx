import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { App } from './App';
import { LANGUAGES } from './data/types';
import { LanguageProvider } from './i18n/Language';
import { texts } from './i18n/texts';

describe('placeholder page', () => {
  it.each(LANGUAGES)('shows its texts in %s and marks that language', (language) => {
    const html = renderToStaticMarkup(
      <LanguageProvider language={language} changeLanguage={() => {}}>
        <App />
      </LanguageProvider>,
    );
    expect(html).toContain(texts[language]['home.soon']);
    expect(html).toContain(`lang="${language}" aria-pressed="true"`);
  });
});
