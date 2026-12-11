import '@fontsource-variable/big-shoulders-display';
import '@fontsource-variable/literata';
import '@fontsource-variable/jetbrains-mono';
import { StrictMode, useCallback, useEffect, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { App } from './App';
import type { Language } from './data/types';
import './styles/portal/base.css';
import {
  initialLanguage,
  languageBase,
  languageFromPath,
  LanguageProvider,
  saveLanguage,
} from './i18n/Language';

/** What follows the language base in the current address. */
function pathInLanguage(): string {
  const base = languageBase(languageFromPath(location.pathname) ?? 'es');
  return location.pathname.startsWith(base) ? location.pathname.slice(base.length) : '';
}

/**
 * Each language has its address (Spanish without a prefix, /gl/… and /en/…) so that search engines index all three.
 * Changing language changes the prefix and stays on the page.
 */
function Root() {
  const [language, setLanguage] = useState<Language>(() => {
    const initial = initialLanguage();
    // No prefix but another language chosen before: move to its address.
    if (!languageFromPath(location.pathname) && initial !== 'es') {
      history.replaceState(
        null,
        '',
        languageBase(initial) + pathInLanguage() + location.search + location.hash,
      );
    }
    return initial;
  });

  const changeLanguage = useCallback((next: Language) => {
    history.pushState(
      null,
      '',
      languageBase(next) + pathInLanguage() + location.search + location.hash,
    );
    saveLanguage(next);
    setLanguage(next);
  }, []);

  // Going back or forward between languages, the language follows the address.
  useEffect(() => {
    const follow = () => setLanguage(languageFromPath(location.pathname) ?? 'es');
    window.addEventListener('popstate', follow);
    return () => window.removeEventListener('popstate', follow);
  }, []);

  return (
    <LanguageProvider language={language} changeLanguage={changeLanguage}>
      <App />
    </LanguageProvider>
  );
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <Root />
  </StrictMode>,
);
