# Roadmap

Todo lo anterior a la `1.0.0` es **beta**: la página lo dice y el formato del manifiesto todavía puede cambiar. La
`1.0.0` cierra la beta. Diseño y decisiones: `docs/design/marketplace.md`.

Estado de cada fila: `pendiente`, `en curso` o `hecho (fecha)`; lo marca `python3 .claude/gw/scripts/roadmap.py done <id>`.

## `0.1.0` Beta: catálogo y página

| Id | Tarea | Estado |
|---|---|---|
| MK1 | Diseño: decisiones, glosario, ADR 0001, roadmap. | hecho (2026-12-11) |
| MK2 | Esqueleto Vite + React + TS como el Portal; `npm run check` (tipos, tests, build) en el check y en el CI. | hecho (2026-12-11) |
| MK3 | Esquema del manifiesto, `products.json` y manifiestos de ejemplo para los tests. | hecho (2026-12-11) |
| MK4 | Generador de `catalog.json`: última release estable, manifiesto en su tag, descargas por patrón, `SHA256SUMS`, última entrada buena y avisos. | hecho (2026-12-11) |
| MK5 | Marca: `docs/marca.md` que remite al Portal; copia de tokens, logo y fuentes con el commit del Portal apuntado; check de deriva. | hecho (2026-12-11) |
| MK6 | Página: portada, detalle, detección de plataforma, i18n como el Portal, distintivo «Beta». | hecho (2026-12-11) |
| MK7 | Action de Pages: cron diario y lanzamiento manual; avisos visibles. | hecho (2026-12-11) |
| MK8 | GVSDealer: Petición de manifiesto a cada producto, suscripción a sus anuncios, Petición al Portal para enlazar. | hecho (2026-12-11) |

## `0.2.0` Beta: todos los productos

| Id | Tarea | Estado |
|---|---|---|
| MK9 | Seguimiento de las Peticiones de MK8 hasta que cada producto público con release tenga manifiesto. | en curso |
| MK10 | SEO y vista previa de enlaces de la página (skill `gw-seo`). | hecho (2026-12-11) |
| MK11 | Guía para autores de productos: cómo escribir el manifiesto y publicar descargas y `SHA256SUMS`. | hecho (2026-12-11) |
| MK20 | Barrido del esquema del manifiesto y su validación: los leves de la revisión de MK3 marcados «MK20» en `docs/records/pending.md`. | hecho |

## `0.3.0` Beta: cliente en Linux

| Id | Tarea | Estado |
|---|---|---|
| MK12 | Cliente de línea de órdenes que lee `catalog.json`: listar, instalar, actualizar y quitar; comprueba la sha256. Tipos `appimage` y `script`. | hecho (2026-12-11) |
| MK21 | Barrido de `pages.yml`: los leves de la revisión de MK7 marcados «MK21» en `docs/records/pending.md`. | hecho (2026-12-11) |
| MK22 | Barrido de leves del cliente `gvmarket`: los de `src/client/catalog.ts`, `src/client/cli.ts` y `scripts/build-client.ts` marcados «revisión MK12» en `docs/records/pending.md` (la persona elige cuáles entran). | hecho (2026-12-11) |

## `0.4.0` Beta: cliente en Windows

| Id | Tarea | Estado |
|---|---|---|
| MK13 | Tipos `deb` y `plugin` en el cliente, según las decisiones 33-36 de `docs/design/marketplace.md`. Prueba en la Steam Deck (pendiente de máquina). | hecho (2026-12-12) |
| MK14 | Tipo `nsis` y el cliente en Windows x64. Prueba en una máquina Windows (pendiente de máquina). | hecho salvo la prueba en Windows (2026-12-12) |
| MK23 | Barrido de leves de `src/generator/validate.ts` (de la revisión MK20: `describe`, `validateProductList`, tipo inválido sin `asset`) y test que corra el binario de `gvmarket` con `--help` (leve de `scripts/build-client.ts`). | hecho (2026-12-12) |
| MK24 | AppImage en `~/Desktop/galivelop-apps/` (Petición `P-8xgbng`): `gvmarket` los instala ahí, el menú, el icono y la actualización apuntan a esa ruta y lo ya instalado en `~/Applications` se mueve al actualizar; cada uno con el logo o monograma de su app (Marketplace: GVMK, `#1a85c8`, versión cuadrada; receta en `scripts/monogramas.py` del Portal). | hecho (2026-12-21) |

## `0.5.0` Beta: app de escritorio

| Id | Tarea | Estado |
|---|---|---|
| MK25 | Barrido de leves de `src/client/commands.ts` (`installDeb`, `removeDeb`, `apt` sin `-y`, `typeChanged`, `installNsis`, desinstalador NSIS que sale antes): los marcados «MK13» y «revisión MK13/MK14» en `docs/records/pending.md` (la persona elige cuáles entran). | pendiente |
| MK26 | Trabajo de CI en `windows-latest` (workflow aparte) que construya `gvmarket.exe` y lo publique en la release. | pendiente |
| MK15 | App de escritorio del cliente con la marca del Portal, empaquetada como los demás productos (AppImage, deb, NSIS). Su AppImage va a `~/Desktop/galivelop-apps/` y lleva el monograma `public/brand/gvmk.svg` como icono de archivo, menú y ventana (`P-8xgbng`). | pendiente |
| MK27 | Skill de vídeo `gw-media-video` 0.3.1 de `galivelop-social-manage` (Petición `P-yggv8g`, aceptada por la persona el 2026-12-22): carpeta entera y sin cambios desde el commit `6d6d8e1`, con `CREDITS.md` y `LICENSE-brag.txt`, y apartado `## Motivo` (piezas en un estante) en `docs/marca.md`. Sin hacer ningún vídeo. En su propia rama, tras el paso 4 de MK15. | pendiente |

## `0.9.0` Beta: estabilización

| Id | Tarea | Estado |
|---|---|---|
| MK16 | Esquema del manifiesto `v1` congelado: desde aquí solo se amplía sin romper. | pendiente |
| MK17 | `SHA256SUMS` obligatorio para entrar en el catálogo. | pendiente |
| MK18 | Repaso de errores y documentación de usuario. | pendiente |

## `1.0.0` Fin de la beta

| Id | Tarea | Estado |
|---|---|---|
| MK19 | Quitar el distintivo «Beta», publicar la release estable y anunciarla por GVSDealer. | pendiente |
