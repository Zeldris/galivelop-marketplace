# Pendiente

Lo que queda abierto; la bitácora solo apunta aquí. Se añade y se quita en este archivo.

## Pendiente

- (revisión MK2) `.gitignore`: `node_modules/` no ignora el enlace que `worktreeLinks` crea en los worktrees; quitar la barra.
- (revisión MK2) `.claude/gw.json`: `languages.ui` es es, en y la decisión 13 pide es, gl, en; falta `gl`.
- (revisión MK3, MK20) `schema/galivelop-product.schema.json:47`: se puede repetir el tipo de instalación dentro de una plataforma.
- (revisión MK3, MK20) `schema/products.schema.json:13`: no detecta duplicados que solo cambian mayúsculas.
- (revisión MK3, MK20) `src/generator/validate.ts:15`: un tipo inválido da dos errores de enum contradictorios.
- (revisión MK3, MK20) `src/data/types.ts:38`: `platforms` acepta `nsis` en `linux-x64` y `appimage` o `deb` en `windows-x64`.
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
- (MK10) Las páginas de producto salen por `404.html` con estado 404, y `/gl/` y `/en/` llevan `lang="es"` y el título fijo hasta que corre el JS.
- (revisión MK6) `src/components/Header.tsx`: la explicación de «Beta» solo está en `title`; no llega con teclado ni táctil.
- (revisión MK6) Los `href` y `src` del catálogo no se filtran por esquema; hoy el generador solo da https.
- (MK7) Pages sin activar en el repo y `pages.yml` solo publica desde `main`: tras llegar allí, activar Pages (origen «GitHub Actions»), lanzar el workflow y comprobar la web. El cron y el despliegue no están probados.
- (revisión MK7) `.github/workflows/pages.yml`: el filtro `paths` de la prueba de humo no incluye `src/data/**`, `package.json`, `package-lock.json` ni `tsconfig*.json`.
- (revisión MK7) `src/generator/generate.ts`: la prueba de humo cuenta como «no se pudo leer de GitHub» cualquier excepción que no sea `ProductError`, también un fallo del generador.
- (revisión MK7) En el CI un repo privado de otro repositorio responde 404 y hace fallar la prueba de humo; el caso «private repository» de `run.test.ts` no refleja eso.
- (revisión MK7) `pages.yml`: si la web publicada da 404 y a la vez falla la API, se publica un catálogo vacío en verde.
- (revisión MK7) `pages.yml`: `concurrency` solo está en `deploy`; una ejecución con un build más antiguo puede desplegar la última. Moverlo al workflow.
- (MK8) El `$id` del esquema apunta a `main`, donde no está hasta publicar la 0.1.0; las Peticiones citan el commit `d71f8d9`.
