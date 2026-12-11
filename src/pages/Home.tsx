import { Link, type Navigate } from '../components/Link';
import type { CatalogProduct } from '../data/types';
import { useLanguage } from '../i18n/Language';

export function Home({ products, navigate }: { products: CatalogProduct[]; navigate: Navigate }) {
  const { t, tx } = useLanguage();
  return (
    <>
      <h1>{t('home.title')}</h1>
      {products.length === 0 ? (
        <p className="aviso">{t('home.empty')}</p>
      ) : (
        <>
          <p className="entrada">{t('home.intro')}</p>
          <ul className="rejilla-productos">
            {products.map((product) => (
              <li key={product.id} className="tarjeta-producto">
                <img className="producto-icono" src={product.icon} alt="" width={48} height={48} />
                <h2>
                  {/* The link of the title covers the whole card (see marketplace.css). */}
                  <Link to={{ page: 'product', id: product.id }} navigate={navigate}>
                    {product.name}
                  </Link>
                </h2>
                <p className="dato">{t('product.version', { version: product.version })}</p>
                <p className="secundario">{tx(product.description)}</p>
              </li>
            ))}
          </ul>
        </>
      )}
    </>
  );
}
