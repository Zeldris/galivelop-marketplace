import { LANGUAGES } from '../data/types';
import { useLanguage } from '../i18n/Language';
import { Link, type Navigate } from './Link';

export function Header({ navigate }: { navigate: Navigate }) {
  const { language, changeLanguage, t } = useLanguage();
  return (
    <header className="cabecera">
      <a className="saltar" href="#content">
        {t('nav.skip')}
      </a>
      <div className="contenedor cabecera-fila">
        <Link
          to={{ page: 'home' }}
          navigate={navigate}
          className="cabecera-logo"
          aria-label={t('nav.home')}
        >
          <span className="logo">
            <img src={`${import.meta.env.BASE_URL}brand/gv-logo.svg`} alt="" width={36} height={36} />
            <span className="logo-texto">
              <span className="logo-gali">Gali</span>velop
            </span>
          </span>
        </Link>
        <span className="beta" title={t('beta.hint')}>
          {t('beta.badge')}
        </span>
        <div className="idiomas" role="group" aria-label={t('language.label')}>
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
      </div>
    </header>
  );
}
