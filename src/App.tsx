import { useEffect, useRef, useState } from 'react';
import { loadCatalog, type CatalogState } from './catalog';
import { Header } from './components/Header';
import { Link, type Navigate } from './components/Link';
import type { Platform } from './data/types';
import { useLanguage } from './i18n/Language';
import { Home } from './pages/Home';
import { Product } from './pages/Product';
import type { Route } from './routing';
import { pageTitle } from './seo/title.ts';

export interface PageProps {
  catalog: CatalogState;
  route: Route;
  platform: Platform | null;
  navigate: Navigate;
}

function Content({ catalog, route, platform, navigate }: PageProps) {
  const { t } = useLanguage();
  if (catalog.status !== 'ready') {
    return (
      <>
        <h1>{t('home.title')}</h1>
        <p className="aviso" role={catalog.status === 'failed' ? 'alert' : 'status'}>
          {t(catalog.status === 'failed' ? 'catalog.failed' : 'catalog.loading')}
        </p>
      </>
    );
  }
  const { products } = catalog.catalog;
  if (route.page === 'home') return <Home products={products} navigate={navigate} />;
  const product = products.find((p) => p.id === route.id);
  if (product) return <Product product={product} platform={platform} />;
  return (
    <>
      <h1>{t('notFound.title')}</h1>
      <p className="aviso">{t('notFound.text')}</p>
      <p className="volver">
        <Link to={{ page: 'home' }} navigate={navigate}>
          {t('notFound.home')}
        </Link>
      </p>
    </>
  );
}

/** The whole page from its data: no effects, so that tests render it. */
export function Page(props: PageProps) {
  return (
    <>
      <Header navigate={props.navigate} />
      <main id="content" className="contenedor pagina" tabIndex={-1}>
        <Content {...props} />
      </main>
    </>
  );
}

export function App(props: Omit<PageProps, 'catalog'>) {
  const [catalog, setCatalog] = useState<CatalogState>({ status: 'loading' });
  useEffect(() => {
    loadCatalog(`${import.meta.env.BASE_URL}catalog.json`).then(
      (loaded) => setCatalog({ status: 'ready', catalog: loaded }),
      (error) => {
        console.error(error);
        setCatalog({ status: 'failed' });
      },
    );
  }, []);

  const { language } = useLanguage();
  const id = props.route.page === 'product' ? props.route.id : null;
  const name =
    catalog.status === 'ready' ? catalog.catalog.products.find((p) => p.id === id)?.name : undefined;
  const title = pageTitle(language, name);
  // Until the catalog is here, the title written by the build stays.
  const ready = catalog.status === 'ready';
  useEffect(() => {
    if (ready) document.title = title;
  }, [ready, title]);

  // After moving to another page, the keyboard and screen readers start at its content.
  const shown = useRef(id);
  useEffect(() => {
    if (shown.current === id) return;
    shown.current = id;
    document.getElementById('content')?.focus({ preventScroll: true });
  }, [id]);

  return <Page {...props} catalog={catalog} />;
}
