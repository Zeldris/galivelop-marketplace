# Pendiente

Lo que queda abierto; la bitácora solo apunta aquí. Se añade y se quita en este archivo.

## Pendiente

- (revisión MK2) `.gitignore`: `node_modules/` no ignora el enlace que `worktreeLinks` crea en los worktrees; quitar la barra.
- (revisión MK2) El build solo genera `index.html` y `404.html`: en Pages `/gl/` y `/en/` responden 404. Generar sus páginas y ajustar el comentario de `src/main.tsx` (MK6 o MK10).
- (revisión MK2) `.claude/gw.json`: `languages.ui` es es, en y la decisión 13 pide es, gl, en; falta `gl`.
- (revisión MK3) `schema/galivelop-product.schema.json:47`: se puede repetir el tipo de instalación dentro de una plataforma.
- (revisión MK3) `schema/products.schema.json:13`: no detecta duplicados que solo cambian mayúsculas.
- (revisión MK3) `src/generator/validate.ts:15`: un tipo inválido da dos errores de enum contradictorios.
- (revisión MK3) `src/data/types.ts:38`: `platforms` acepta `nsis` en `linux-x64` y `appimage` o `deb` en `windows-x64`.
- (revisión MK3) `schema/examples/galivelop-image-generator.json:18` y `schema/examples/galivelop-workflow.json:18`: requisitos y órdenes sin fecha ni fuente.
- (revisión MK3) `src/generator/validate.test.ts`: el comentario de los nombres de release dice dos versiones y terminal tiene una.
- (revisión MK3) Los ejemplos de image-generator y workflow apuntan a `docs/icon.png`, que no existe: corregir antes de usarlos en MK8.
- (MK8) galivelop-voice-generator no tiene licencia, y `license` es obligatoria en el manifiesto.
- (MK8) Instalador-WMF-Tarkor no tiene releases.
- (MK8) galivelop-shared-dealer v0.1.0 no publica `SHA256SUMS`.
- (revisión MK4) `src/generator/release.ts` (`parseChecksums`): una línea `<hash>  ./archivo` se guarda con el `./` y la descarga sale sin sha256 y sin aviso.
- (revisión MK4) `src/generator/github.ts`: la versión de la API (`2022-11-28`) y el límite `per_page` 100 van sin fecha ni fuente.
- (revisión MK4) Los tags `-preview`, `-pre.1` o `-dev` sin la marca prerelease de GitHub cuentan como estables; la decisión 21 solo nombra a, b y rc.
- (MK7) La Action tiene que pasar siempre `--previous` (sin él y con la API caída sale un catálogo vacío con código 0) y llevar una prueba de humo de `npm run catalog` contra GitHub real.
- (revisión MK5, antes de MK6) `src/styles/brand-rules.test.ts:41`: sin `;` en la última declaración, `valueOf` lee tras la `}` y `border-radius: 0` falla; cortar en `;` o `}`.
- (revisión MK5) `src/styles/brand-rules.test.ts:128,139`: solo mira la primera declaración de cada línea; recorrerlas con `matchAll`.
- (revisión MK5) `src/styles/brand-rules.test.ts:92`: un selector `#add` cuenta como color y `color: red` pasa; buscar solo en valores, con los nombrados.
- (revisión MK5) `src/brand/check.ts:24`: el aviso debe pedir `git fetch` en el Portal antes de `brand:sync`, que copia su `origin/main` local.
