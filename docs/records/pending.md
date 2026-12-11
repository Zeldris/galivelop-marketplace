# Pendiente

Lo que queda abierto; la bitácora solo apunta aquí. Se añade y se quita en este archivo.

## Pendiente

- (revisión MK2) `.gitignore`: `node_modules/` no ignora el enlace que `worktreeLinks` crea en los worktrees; quitar la barra.
- (revisión MK2) `.claude/gw.json`: `languages.ui` es es, en y la decisión 13 pide es, gl, en; falta `gl`.
- (revisión MK3) `schema/examples/galivelop-image-generator.json:18` y `schema/examples/galivelop-workflow.json:18`: requisitos y órdenes sin fecha ni fuente.
- (revisión MK3) `src/generator/validate.test.ts`: el comentario de los nombres de release dice dos versiones y terminal tiene una.
- (MK8) galivelop-voice-generator no tiene licencia, y `license` es obligatoria en el manifiesto (pedida en `P-r3rscf`).
- (MK8) Instalador-WMF-Tarkor no tiene releases (pedida en `P-zm2rhx`).
- (MK8) galivelop-shared-dealer v0.1.0 no publica `SHA256SUMS` (pedido en `P-wffbca`).
- (revisión MK4) `src/generator/release.ts` (`parseChecksums`): una línea `<hash>  ./archivo` se guarda con el `./` y la descarga sale sin sha256 y sin aviso.
- (revisión MK4) `src/generator/github.ts`: la versión de la API (`2022-11-28`) y el límite `per_page` 100 van sin fecha ni fuente.
- (revisión MK4) Los tags `-preview`, `-pre.1` o `-dev` sin la marca prerelease de GitHub cuentan como estables; la decisión 21 solo nombra a, b y rc.
- (revisión MK5) `src/styles/brand-rules.test.ts:128,139`: solo mira la primera declaración de cada línea; recorrerlas con `matchAll`.
- (revisión MK5) `src/styles/brand-rules.test.ts:92`: un selector `#add` cuenta como color y `color: red` pasa; buscar solo en valores, con los nombrados.
- (revisión MK5) `src/brand/check.ts:24`: el aviso debe pedir `git fetch` en el Portal antes de `brand:sync`, que copia su `origin/main` local.
- (MK6) Sin probar en un navegador: clic, atrás y adelante, cambio de idioma, teclado y anchos de menos de 500 px. Lo comprueba la persona, en local o cuando Pages publique.
- (revisión MK6) `src/components/Header.tsx`: la explicación de «Beta» solo está en `title`; no llega con teclado ni táctil.
- (revisión MK6) Los `href` y `src` del catálogo no se filtran por esquema; hoy el generador solo da https.
- (MK7) El cron diario de `pages.yml` no está probado: mirar que haya corrido (el despliegue a mano funciona desde 2026-12-11).
- (revisión MK7) `src/generator/generate.ts`: la prueba de humo cuenta como «no se pudo leer de GitHub» cualquier excepción que no sea `ProductError`, también un fallo del generador.
- (revisión MK7) En el CI un repo privado de otro repositorio responde 404 y hace fallar la prueba de humo; el caso «private repository» de `run.test.ts` no refleja eso.
- (MK8) El `$id` del esquema apunta a `main`, donde no está hasta publicar la 0.1.0; las Peticiones citan el commit `d71f8d9`.
- (revisión MK20) `src/generator/validate.ts` (`describe`): el tipo repetido se anuncia como `must contain at least 0 and no more than 1 valid item(s)`.
- (revisión MK20) `src/generator/validate.ts` (`validateProductList`): los repos repetidos por mayúsculas no se avisan hasta que la lista pasa el esquema.
- (revisión MK20) Un tipo inválido sin `asset` da dos errores (`enum` e `instructions` obligatorias).
- (revisión MK10) `src/App.tsx`: si `catalog.json` no carga, `document.title` no se actualiza al navegar ni al cambiar de idioma.
- (revisión MK10) `src/seo/pages.ts`: `DEFAULT_SITE` repite la ruta del `base` de `vite.config.ts`; con `BASE_PATH=/` sin `SITE_URL`, canonical y sitemap apuntan a la dirección de Pages.
- (revisión MK10) `src/seo/title.ts` y `pages.ts`: los límites 60, 50 y 160 de título y descripción van sin fecha ni fuente.
- (MK11) `docs/authors-guide.md`: la orden de PowerShell para `SHA256SUMS` no se ha ejecutado (no hay `pwsh`); la comprueba la persona en un Windows; no bloquea la 0.2.0 (Q-32).
- (revisión MK12) `src/client/catalog.ts` (`chooseDownload`): ante dos `script` (catálogo ajeno) elige la primera aunque no tenga asset.
- (revisión MK12) `src/client/catalog.ts`: `DEFAULT_CATALOG_URL` repite la dirección de `DEFAULT_SITE` (`src/seo/pages.ts`).
- (revisión MK12) `src/client/catalog.ts` (`CONTROL`): deja pasar U+200B a U+200D, U+FEFF, U+061C y U+2028/2029; `registry.ts` lo reutiliza.
- (revisión MK12) `src/client/catalog.ts`: `REPO` acepta segmentos `.` y `..`; `response.text()` no limita el tamaño.
- (revisión MK12) `src/client/registry.ts`: sin bloqueo entre leer y escribir; dos `install` a la vez pierden una entrada.
- (revisión MK12 C) `src/client/cli.ts`: con EOF en stdin durante `readline.question` la promesa no se resuelve (Node sale con 13); escuchar `close` y resolver `false`.
- (revisión MK12 C) `src/client/cli.ts`: `confirm`, `runScript` e `isTTY` sin test; un test de humo con stdin no TTY.
- (revisión MK12 C) `src/client/messages.ts`: la clave `missingId` no se usa.
- (revisión MK12 C) `src/client/commands.ts` (`remove`): borra los archivos y luego escribe el registro; sin test del fallo de escritura.
- (revisión MK12 C) `src/client/commands.ts` (`update` de un script): `installScript` sustituye el script guardado antes de preguntar si se ejecuta; el registro conserva el tag viejo si se dice no.
- (revisión MK12 C) `confirmRun` no muestra sha256 ni tamaño.
- (revisión MK12 D) `scripts/build-client.ts`: `out`, `src/client/cli.ts` y `node_modules/.bin/postject` son rutas relativas al directorio actual; sacar la raíz de `import.meta.dirname`.
- (revisión MK12 D) `scripts/build-client.ts`: la construcción del ejecutable no tiene test ni la cubre el check; un test que corra el binario con `--help`.
- (revisión MK12 D) `scripts/build-client.ts`: el UUID del fuse de Node SEA va sin fuente ni fecha (nodejs.org/api/single-executable-applications); el ejecutable lleva el Node de quien lo construye (~125 MB) y `postject` avisa de `.note.100`.
