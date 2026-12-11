<!-- galivelop-workflow v0.10.2 -->
# Bitácora (traspaso)

> Léela entera al empezar cualquier sesión. Lo que no está subido no existe: commit + push en cada punto estable,
> con esta bitácora actualizada en el mismo commit. El flujo nunca la sobrescribe una vez creada.

## Estado actual

| Campo | Valor |
|---|---|
| **Rama** | `claude/mk7-pages`, sale de `claude/mk6-page` (MK2 a MK6 aún sin PR) |
| **Fase / tarea** | MK7 (Action de Pages) hecha y revisada (nada grave; los leves, en pendientes). Presupuesto de compactaciones: 0. Preguntas abiertas: Q-28 y Q-29 |
| **Último punto estable** | MK2 a MK7 en `claude/mk7-pages`, con un solo PR a `version/0.1.0` |
| **Siguiente paso** | Fusionar el PR a `version/0.1.0` (CI en verde y confirmación de la persona) y MK8, que espera a Q-28 |
| **Check** | `bash .claude/gw/scripts/check.sh` (workflows, tests, tipos, build), antes `npm ci`: verde |

## Para la próxima publicación

PR de `version/0.1.0` a `main` con la instalación del workflow, tras las tres fases de «Antes de ir a `main`».

## Hecho (5 últimas)

1. 2026-12-11 — MK7: `pages.yml` (cron diario y a mano, solo desde `main`) y prueba de humo `--smoke` en los PR.
2. 2026-12-11 — MK6: página con portada, detalle, plataforma detectada, es/gl/en y «Beta»; `/gl/` y `/en/` en el build.
3. 2026-12-11 — MK5: tokens, logo y fuentes copiados del Portal (`npm run brand:sync` y `brand:check`) y `docs/marca.md`.
4. 2026-12-11 — MK4: generador de `catalog.json` (`npm run catalog`) con última entrada buena y avisos.
5. 2026-12-11 — MK3: esquemas del manifiesto y de `products.json`, manifiestos de ejemplo, tipos compartidos y validador con ajv.

## Pendiente

Lo pendiente está en [`docs/records/pending.md`](records/pending.md); se añade y se quita allí.

## Comprobar el estado

- Últimos commits: `git fetch origin <rama> && git log --oneline -5 origin/<rama>`.
- El check: `bash .claude/gw/scripts/check.sh`.
- Flujo bien montado: `python3 .claude/gw/scripts/doctor.py`.
- Estado de la bitácora tal como lo recibe una sesión nueva: `python3 .claude/gw/scripts/recover.py --state`.
