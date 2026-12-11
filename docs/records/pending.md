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
