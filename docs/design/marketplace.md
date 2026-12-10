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
