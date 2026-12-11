import { createContext, useContext, useEffect, useMemo, type ReactNode } from 'react';
import { LANGUAGES, type Language, type LocalizedText } from '../data/types';
import { fill } from './fill';
import { texts, type TextKey } from './texts';

// Same key as the Portal: both sites live on the same origin, so the chosen language carries over.
const STORAGE_KEY = 'galivelop.idioma';

const BASE = import.meta.env.BASE_URL;

/** Language set by the address: /gl/… and /en/…; without a prefix, null (Spanish). */
export function languageFromPath(pathname: string): Language | null {
  const rest = pathname.startsWith(BASE)
    ? pathname.slice(BASE.length)
    : pathname.replace(/^\//, '');
  const prefix = rest.split('/')[0];
  return prefix === 'gl' || prefix === 'en' ? prefix : null;
}

/** Base address of a language (Spanish has no prefix). */
export function languageBase(language: Language): string {
  return language === 'es' ? BASE : `${BASE}${language}/`;
}

/** Language on entry: the one of the address; without a prefix, the one chosen before or Spanish. */
export function initialLanguage(): Language {
  const fromPath = languageFromPath(location.pathname);
  if (fromPath) return fromPath;
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (saved && (LANGUAGES as readonly string[]).includes(saved)) return saved as Language;
  } catch {
    // No access to localStorage (private mode, etc.).
  }
  return 'es';
}

export function saveLanguage(language: Language) {
  try {
    localStorage.setItem(STORAGE_KEY, language);
  } catch {
    // It is kept only during the visit.
  }
}

interface LanguageContextValue {
  language: Language;
  changeLanguage: (language: Language) => void;
  /** Interface text, with {variables} replaced. */
  t: (key: TextKey, vars?: Record<string, string | number>) => string;
  /** Text of a piece of data in the current language. */
  tx: (text: LocalizedText) => string;
}

const LanguageContext = createContext<LanguageContextValue | null>(null);

export function LanguageProvider({
  language,
  changeLanguage,
  children,
}: {
  language: Language;
  changeLanguage: (language: Language) => void;
  children: ReactNode;
}) {
  useEffect(() => {
    document.documentElement.lang = language;
  }, [language]);

  const value = useMemo<LanguageContextValue>(
    () => ({
      language,
      changeLanguage,
      t: (key, vars) => fill(texts[language][key], vars),
      tx: (text) => text[language],
    }),
    [language, changeLanguage],
  );

  return <LanguageContext.Provider value={value}>{children}</LanguageContext.Provider>;
}

export function useLanguage(): LanguageContextValue {
  const context = useContext(LanguageContext);
  if (!context) throw new Error('useLanguage outside LanguageProvider');
  return context;
}
