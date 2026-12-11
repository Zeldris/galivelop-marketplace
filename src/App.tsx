import { LANGUAGES } from './data/types';
import { useLanguage } from './i18n/Language';

export function App() {
  const { language, changeLanguage, t } = useLanguage();
  return (
    <main>
      <h1>{t('home.title')}</h1>
      <p>{t('home.soon')}</p>
      <div role="group" aria-label={t('language.label')}>
        {LANGUAGES.map((option) => (
          <button
            key={option}
            type="button"
            lang={option}
            aria-pressed={option === language}
            onClick={() => changeLanguage(option)}
          >
            {option.toUpperCase()}
          </button>
        ))}
      </div>
    </main>
  );
}
