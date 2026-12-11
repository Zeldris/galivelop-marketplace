import { PLATFORMS, type CatalogDownload, type CatalogProduct, type Platform } from '../data/types';
import { formatDate, formatSize, mainDownload } from '../downloads';
import { useLanguage } from '../i18n/Language';

const PLATFORM_NAMES: Record<Platform, string> = {
  'linux-x64': 'Linux (x86_64)',
  'windows-x64': 'Windows (x64)',
};

/** Size, sha256 and instructions of a download. */
function Details({ download }: { download: CatalogDownload }) {
  const { language, t, tx } = useLanguage();
  const { asset, instructions } = download;
  return (
    <dl className="descarga-datos">
      {asset && (
        <>
          <dt>{t('download.size')}</dt>
          <dd>{formatSize(asset.size, language)}</dd>
        </>
      )}
      {asset?.sha256 && (
        <>
          <dt>SHA-256</dt>
          <dd>
            <code>{asset.sha256}</code>
          </dd>
        </>
      )}
      {instructions && (
        <>
          <dt>{t('download.instructions')}</dt>
          <dd className="instrucciones">{tx(instructions)}</dd>
        </>
      )}
    </dl>
  );
}

export function Product({
  product,
  platform,
}: {
  product: CatalogProduct;
  platform: Platform | null;
}) {
  const { language, t, tx } = useLanguage();
  const main = mainDownload(product, platform);
  const groups = PLATFORMS.map((id) => ({
    id,
    downloads: (product.platforms[id] ?? []).filter((download) => download !== main),
  })).filter((group) => group.downloads.length > 0);

  return (
    <article>
      <div className="producto-cabeza">
        <img className="producto-icono" src={product.icon} alt="" width={72} height={72} />
        <h1>{product.name}</h1>
        <p className="dato">{t('product.version', { version: product.version })}</p>
        <p className="entrada">{tx(product.description)}</p>
        <dl className="producto-ficha">
          <dt>{t('product.published')}</dt>
          <dd>
            <time dateTime={product.publishedAt}>{formatDate(product.publishedAt, language)}</time>
          </dd>
          <dt>{t('product.license')}</dt>
          <dd>{product.license}</dd>
        </dl>
        <p className="producto-enlaces">
          <a href={product.website}>{t('product.website')}</a>
          <a href={product.releaseUrl}>{t('product.release')}</a>
        </p>
      </div>

      {main && platform && (
        <section className="descarga-principal">
          <a className="boton boton-primario" href={main.asset.url} download>
            {t('product.download', { system: PLATFORM_NAMES[platform] })}
          </a>
          <p className="descarga-archivo-nombre">{main.asset.name}</p>
          <Details download={main} />
        </section>
      )}

      {groups.length > 0 && (
        <section>
          <h2 className="producto-titulo">{t(main ? 'product.others' : 'product.downloads')}</h2>
          {groups.map((group) => (
            <div key={group.id} className="descargas-grupo">
              <h3>{PLATFORM_NAMES[group.id]}</h3>
              <ul className="descargas-lista">
                {group.downloads.map((download, i) => (
                  <li key={i} className="descarga">
                    <p className="descarga-tipo">{t(`type.${download.type}`)}</p>
                    {download.asset && (
                      <a className="descarga-archivo" href={download.asset.url} download>
                        {download.asset.name}
                      </a>
                    )}
                    <Details download={download} />
                  </li>
                ))}
              </ul>
            </div>
          ))}
        </section>
      )}
    </article>
  );
}
