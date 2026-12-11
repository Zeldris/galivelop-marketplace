# Retro: cliente gvmarket (MK12, trozos A a D)

**Estado:** pendiente de la decisión de la persona (ninguna propuesta decidida aún).

## Gasto (gw-opt-tokens, 2026-12-11)

Sesión de la revisión del trozo D: 10 llamadas, 49k de contexto medio (suelo 44k, techo 53k), 94 % de caché, ninguna
compactación; arranque fijo del sistema, el 42 % de la entrada. Más el subagente `gw-reviewer` (6 llamadas, 30k de
contexto medio). Bajo el umbral de 150k: no se propone ningún cambio de gasto.

## Revisión (fase 1)

Hecha por trozos (A a D). Los trozos C y D no dieron hallazgos graves ni medios; los leves están en
`docs/records/pending.md`.

## Propuestas

**P1. Barrido de leves del cliente (proyecto).** Tarea `MK22` (`handoff.py next-id MK`), para la siguiente versión no
empezada. `src/client/catalog.ts` es el script con más leves abiertos (4: `chooseDownload` con dos `script`,
`DEFAULT_CATALOG_URL` duplicada, `CONTROL` incompleto, `REPO` con `.`/`..` y sin tope de tamaño); le siguen
`src/client/cli.ts` (3: EOF en `readline.question`, `confirm`/`runScript`/`isTTY` sin test) y `scripts/build-client.ts`
(3: rutas relativas al directorio actual, sin test del ejecutable, UUID del fuse sin fuente). Se elige qué leves entran.
Riesgo de calidad: ninguno; cada arreglo lleva su test.

**P2. Test de humo del ejecutable (proyecto, automatizar).** `scripts/build-client.ts` no tiene test y el check no
construye el ejecutable: el binario solo se probó en local. Un test que lo construya y corra `--help`, o un paso del CI
en Linux. Riesgo: tiempo de CI; contrapeso, correrlo solo cuando cambian `src/client/` o el script.
Parte de lo anterior va en P1; se separa porque cambia el CI.

**P3. Lo que depende de otra máquina (proyecto, bitácora).** El ejecutable Node SEA solo se probó en Linux. Windows y
macOS quedan como pendiente de comprobar, con quién y dónde, en la bitácora (regla de `AGENTS.md`).

## Skills del flujo

`gw-selector`, `gw-orchestrate-dealer` y la revisión por trozos funcionaron sin fallo: sin propuesta.

## For Galivelop-workflow

Nada.
