# Diseño del marketplace (MK1)

Decisiones tomadas en la sesión de diseño; las preguntas y respuestas completas están en `docs/questions.md`.

## Decisiones

| # | Decisión | Pregunta |
|---|---|---|
| 1 | Un **catálogo** (archivo de datos) es la única fuente. De él sale primero una **página web estática**; un cliente que instala y actualiza vendrá después y leerá el mismo catálogo. | Q-1 |
| 2 | Público general: cualquiera que quiera usar los productos. | Q-2 |
| 3 | Entran solo los productos **públicos** con algo instalable publicado; los demás, cuando publiquen; los privados, nunca. | Q-3 |
| 4 | Cada repo de producto publica su **manifiesto**; este repo guarda solo la lista de repos y los agrega. | Q-4 |
| 5 | Los binarios se quedan en las **releases de cada repo**; el marketplace solo enlaza. | Q-5 |
| 6 | Plataformas: Linux x86_64 (SteamOS incluido) y Windows x64. macOS, fuera por ahora. | Q-6 |
| 7 | El repo está registrado en GVSDealer como `marketplace`. | Q-7 |
| 8 | La página usa los **mismos estilos que Portal-Galivelop** (su `docs/marca.md`). | indicación de la persona |
| 9 | El marketplace tiene su `docs/marca.md`, que declara canónica la hoja del Portal y solo añade lo propio. | Q-8 |
| 10 | Los estilos se **copian** del Portal (tokens de `src/estilos/base.css` y `front/tokens.json`, logo), con el commit del Portal apuntado y un check que avisa de la deriva; fuentes con los mismos paquetes `@fontsource`. | Q-9 |
| 11 | Stack de la página: el del Portal, Vite + React + TypeScript, con su test de reglas de marca adaptado. | Q-10 |
| 12 | Se publica en GitHub Pages de este repo, enlazada desde el Portal. | Q-11 |
| 13 | Idiomas: los del Portal, con su mismo sistema i18n. | Q-12 |
| 14 | Manifiesto: `galivelop-product.json` en la raíz del repo de producto, leído en el tag de la última release. Campos: id, nombre, descripción por idioma, icono, licencia, web y, por plataforma, patrón del asset, tipo de instalación (`appimage`, `deb`, `nsis`, `script`, `plugin`) e instrucciones. | Q-13 |
| 15 | Una GitHub Action con cron diario y lanzamiento manual regenera catálogo y página; el marketplace se suscribe por GVSDealer a los anuncios de versión de los productos. | Q-14 |
| 16 | Cada producto recibe una Petición por GVSDealer (`gvsd-send`) para añadir su manifiesto. | Q-15 |
| 17 | En este repo, `products.json` lista los repos (`owner/nombre`); el build genera `catalog.json`, publicado en Pages junto a la página, con cada manifiesto resuelto: versión, fecha y, por asset, URL, tamaño y sha256 si existe. Es lo que leerá el cliente. | Q-16 |
| 18 | El esquema JSON del manifiesto vive en este repo. Un manifiesto inválido o una release sin el asset esperado no rompen el build: se conserva la última entrada buena y la Action deja un aviso visible. | Q-17 |
| 19 | La sha256 se muestra cuando el producto publica `SHA256SUMS`; el esquema la recomienda, no la exige. | Q-18 |
| 20 | Portada con una tarjeta por producto y una página de detalle por producto; el botón principal descarga para la plataforma detectada, con las demás debajo. | Q-19 |
| 21 | Solo la última release estable; las prereleases (a, b, rc) no se muestran. | Q-20 |
| 22 | Un producto sin manifiesto no aparece; no hay fichas escritas a mano. | Q-21 |
| 23 | La v0.1.0 tiene esquema, `products.json`, generador de `catalog.json`, página, Action de Pages, `docs/marca.md` y las Peticiones a los productos. El cliente que instala, en una versión posterior. | Q-22 |

## Tareas de la v0.1.0 (propuesta)

Cada una sale de `version/0.1.0` en su rama y vuelve por PR.

| Id | Tarea | Depende de |
|---|---|---|
| MK2 | Esqueleto Vite + React + TS como el Portal, `npm run check` (tipos, tests, build) en el check del proyecto y en el CI. | — |
| MK3 | Esquema del manifiesto (`schema/galivelop-product.schema.json`), `products.json` y manifiestos de ejemplo para los tests. | MK2 |
| MK4 | Generador de `catalog.json`: lista de repos, última release estable, manifiesto en su tag, assets por patrón, `SHA256SUMS`, última entrada buena y avisos. Tests con respuestas de la API grabadas. | MK3 |
| MK5 | Marca: `docs/marca.md` que remite al Portal; copia de tokens, logo y fuentes con el commit del Portal apuntado; check de deriva. | MK2 |
| MK6 | Página: portada, detalle, detección de plataforma, i18n como el Portal, test de reglas de marca adaptado. | MK4, MK5 |
| MK7 | Action de Pages: cron diario y lanzamiento manual, build del catálogo y la página, avisos visibles. | MK6 |
| MK8 | Por GVSDealer: Petición de manifiesto a cada producto, suscripción a sus anuncios y Petición al Portal para enlazar el marketplace. | MK3 |
