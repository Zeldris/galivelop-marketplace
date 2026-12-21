<!-- galivelop-workflow v0.10.2 -->
# Bitácora (traspaso)

> Léela entera al empezar cualquier sesión. Lo que no está subido no existe: commit + push en cada punto estable,
> con esta bitácora actualizada en el mismo commit. El flujo nunca la sobrescribe una vez creada.

## Estado actual

| Campo | Valor |
|---|---|
| **Rama** | `claude/v040-mk14`, desde `version/0.4.0` (`93e6453`, con MK13 y MK23 fusionados) |
| **Fase / tarea** | MK14 (tipo `nsis` y cliente en Windows): `src/client/windows.ts` (clave de desinstalación, `/S`, arranque con permisos por PowerShell), `platform` en `Deps`, `paths.ts` con `%LOCALAPPDATA%`, `build-client.ts` portable. MK9 en curso. Presupuesto de compactaciones: 1 |
| **Último punto estable** | `main` en `7c161d2` (0.3.0 fusionada, PR 15, CI verde) |
| **Siguiente paso** | MK14 hecho (decisiones 37-40) y revisado el 2026-12-21: los tres hallazgos arreglados en `src/client/windows.ts` (UAC cancelado sale con error, `UninstallString` leído con PowerShell en UTF-8, `powershell.exe` por su ruta bajo `SystemRoot`); los leves, en `docs/records/pending.md`. Arreglo revisado (`41d4b8b`, sin hallazgos) y PR a `version/0.4.0`. Siguiente: CI del PR en verde y fusionarlo con confirmación de la persona; decidir Q-38 (`P-8xgbng`). Pendiente de una máquina Windows (ver `docs/records/pending.md`). Luego, antes de `main`, las tres fases de `AGENTS.md`. MK9 sigue en curso (manifiestos de los demás productos) |
| **Check** | `bash .claude/gw/scripts/check.sh` (workflows, tests, tipos, build), antes `npm ci`: verde |

Peticiones de MK8 (las sigue MK9): terminal `P-ws75p0`, shared-dealer `P-wffbca`, image-generator `P-5p8wmc`,
workflow `P-7mh4cz`, voice-generator `P-r3rscf`, instalador-wmf-tarkor `P-zm2rhx`, Portal `P-37qzyb` (espera la 0.1.0).
Estado el 2026-12-11 (MK9, 17:00 UTC): terminal entregada (v1.1.2) y `P-ws75p0` cerrada. shared-dealer e image-generator
vistas, sin aceptar; workflow, voice-generator y instalador-wmf-tarkor sin acuse; Portal en espera de la web con producto.
2026-12-21: entregadas y comprobadas shared-dealer, image-generator, voice-generator y Portal; cerradas, con las dos del disco
(`P-1wrxaf`, `P-3h4zc1`). Nueva `P-8xgbng` (AppImage en `~/Desktop/galivelop-apps/`), pendiente de Q-38.

## Para la próxima publicación

0.2.0 publicada, etiquetada (`v0.2.0` sobre `54e9925`) y anunciada (`N-njrd1y`, 2026-12-11).

## Hecho (5 últimas)

1. 2026-12-11 — MK21: la prueba de humo mira más rutas, sin catálogo anterior un fallo pasajero de la API para el build y `concurrency` es del workflow.
2. 2026-12-11 — 0.2.0 en `main` y publicada: SEO (MK10), guía para autores (MK11), esquema más estricto (MK20).
3. 2026-12-11 — MK8: Petición de manifiesto a los seis productos, suscripción a sus anuncios y Petición al Portal.
4. 2026-12-11 — MK7: `pages.yml` (cron diario y a mano, solo desde `main`) y prueba de humo `--smoke` en los PR.
5. 2026-12-11 — MK6: página con portada, detalle, plataforma detectada, es/gl/en y «Beta»; `/gl/` y `/en/` en el build.

## Pendiente

Lo pendiente está en [`docs/records/pending.md`](records/pending.md); se añade y se quita allí.

## Comprobar el estado

- Últimos commits: `git fetch origin <rama> && git log --oneline -5 origin/<rama>`.
- El check: `bash .claude/gw/scripts/check.sh`.
- Flujo bien montado: `python3 .claude/gw/scripts/doctor.py`.
- Estado de la bitácora tal como lo recibe una sesión nueva: `python3 .claude/gw/scripts/recover.py --state`.
