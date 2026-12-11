# Retro: publicación de la 0.1.0 (MK1 a MK8)

**Estado:** pendiente de que la persona decida P1 a P6.

## Gasto (gw-opt-tokens, 2026-12-11)

Once sesiones del proyecto: contexto medio de 55k a 100k tokens por llamada, ninguna compactación, de 6 a 66 llamadas
por sesión. La última (MK8, desde la revisión de MK7): 26 llamadas, 83k de media, 2,17 M de entrada con 96 % de caché
y un 25 % de arranque fijo del sistema. Todo queda bajo el umbral de 150k: no se propone ningún cambio de gasto.

## Revisión (fase 1)

Desde la última revisión de bloque (MK7) solo cambian dos líneas de icono en `schema/examples/`: SHIP, sin hallazgos.

## Propuestas

- **P1. README antes del PR a `main`.** Dice «Status: just started, no installers yet», y es la portada que verá quien
  llegue con la 0.1.0. Cambiarlo por el estado real: beta 0.1.0, catálogo y página; las descargas salen de las releases
  de cada producto. Riesgo: ninguno.
- **P2. `CHANGELOG.md` con la entrada 0.1.0.** No existe, y esta es la primera publicación, la que anuncia
  `gvsd announce 0.1.0`. Riesgo: ninguno.
- **P3. `.claude/gw.json`: `taskId` y `plan`.** `taskId` es `[A-Z]{2,5}-\d+` y los ids son `MK8`: no casan, y
  `handoff.py next-id MK` falla porque no hay `plan`. Poner `taskId: "MK\\d+"` y `plan` con `docs/roadmap.md`,
  comprobando `next-id` después. Riesgo: ninguno.
- **P4. Regla de proyecto en `REVIEW.md`** (de los hallazgos de MK3, MK4 y MK6): «Lo que viene de un manifiesto o de
  GitHub es dato ajeno: se valida (caracteres, esquema de URL, repetidos), las expresiones regulares sobre ello no
  tienen retroceso explosivo, y cada caso lleva su test». Riesgo: ninguno.
- **P5. `branchCheck: "full"`.** `doctor.py` avisa de que `related` sin `relatedTests` corre el check entero en cada
  push; el check tarda 29 s, así que se declara lo que ya pasa. Riesgo: ninguno.
- **P6. Barrido, MK20 en la `0.2.0`** (lista abajo).

## Barrido

MK20: esquema del manifiesto y su validación, antes de que MK16 lo congele. Leves de `docs/records/pending.md`:

- `schema/galivelop-product.schema.json`: se puede repetir el tipo de instalación dentro de una plataforma.
- `schema/products.schema.json`: no detecta duplicados que solo cambian mayúsculas.
- `src/generator/validate.ts`: un tipo inválido da dos errores de enum contradictorios.
- `src/data/types.ts`: `platforms` acepta `nsis` en `linux-x64` y `appimage` o `deb` en `windows-x64`.

## Sin propuesta

- El aviso de `doctor.py` sobre el prefijo de `gvsd-inbox` y `gvsd-send`: renombrarlas las separaría de su origen.

## For Galivelop-workflow

- `doctor.py` podría avisar cuando `taskId` no casa con ningún id del roadmap.
