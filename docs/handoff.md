<!-- galivelop-workflow v0.10.2 -->
# Bitácora (traspaso)

> Léela entera al empezar cualquier sesión. Lo que no está subido no existe: commit + push en cada punto estable,
> con esta bitácora actualizada en el mismo commit. El flujo nunca la sobrescribe una vez creada.

## Estado actual

| Campo | Valor |
|---|---|
| **Rama** | `claude/v050-mk15`, desde `version/0.5.0` (`4cebede`, PR 22 fusionado) |
| **Fase / tarea** | 0.4.0 en `main` (PR 21, 2026-12-21, sin subir `package.json` ni etiquetar, como la 0.3.0). Empieza la 0.5.0: MK25, MK26, MK15. MK9 en espera de otros repos. Presupuesto de compactaciones: 1 |
| **Último punto estable** | `main` en `55d7cab` (0.4.0, PR 21, CI verde) |
| **Siguiente paso** | MK15 (plan de 7 pasos en `docs/design/marketplace.md`, «App de escritorio (MK15)»; Q-39 a Q-41 contestadas). Pasos 1 (esqueleto), 2 (núcleo puro) y 3 (núcleo con efectos: `https`, `descarga`, `carga`, `json`, `archivo_registro`) hechos y revisados. Del paso 4 (contrato en el diseño) están hechos y revisados `ejecutor`, `ejecutor_sistema`, `appimage`, `disco` y `windows`; la base de `ordenes.rs` (tipos, `list`, AppImage y `script`) está hecha, revisada y arreglada en `agent/MK15-ordenes`, **sin unir** a `claude/v050-mk15`. Sobre su `a987117`, dos `gw-worker` escriben `ordenes/deb.rs` (`agent/MK15-deb`) y `ordenes/nsis.rs` (`agent/MK15-nsis`), ramas locales en `.claude/worktrees/` (`git worktree list`): mirar primero si tienen su commit `feat(MK15)`; si no, retomarlas. Falta: revisar cada una (`gw-reviewer`), arreglar, unir las tres a `claude/v050-mk15` desde el repo principal (`merge-branch.sh`, la última con el check completo), subir, CI y la revisión de bloque del paso 4 (desde `eeec0df`). Luego, paso 5 (UI). Los pendientes de cada paso están en `docs/records/pending.md`. Cargo, siempre por `bash desktop/cargo.sh`. Presupuesto de compactaciones de MK15: 3 |
| **Check** | `bash .claude/gw/scripts/check.sh` (workflows, tests, tipos, build, y fmt, clippy y tests de `desktop/`), antes `npm ci`: verde |

Peticiones de MK8 (las sigue MK9): terminal `P-ws75p0`, shared-dealer `P-wffbca`, image-generator `P-5p8wmc`,
workflow `P-7mh4cz`, voice-generator `P-r3rscf`, instalador-wmf-tarkor `P-zm2rhx`, Portal `P-37qzyb` (espera la 0.1.0).
Estado el 2026-12-11 (MK9, 17:00 UTC): terminal entregada (v1.1.2) y `P-ws75p0` cerrada. shared-dealer e image-generator
vistas, sin aceptar; workflow, voice-generator y instalador-wmf-tarkor sin acuse; Portal en espera de la web con producto.
2026-12-21: entregadas y comprobadas shared-dealer, image-generator, voice-generator y Portal; cerradas, con las dos del disco
(`P-1wrxaf`, `P-3h4zc1`). Nueva `P-8xgbng` (AppImage en `~/Desktop/galivelop-apps/`), aceptada por la persona (Q-38), es MK24.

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
