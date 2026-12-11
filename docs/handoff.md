<!-- galivelop-workflow v0.10.2 -->
# Bitácora (traspaso)

> Léela entera al empezar cualquier sesión. Lo que no está subido no existe: commit + push en cada punto estable,
> con esta bitácora actualizada en el mismo commit. El flujo nunca la sobrescribe una vez creada.

## Estado actual

| Campo | Valor |
|---|---|
| **Rama** | `claude/mk5-brand`, sale de `claude/mk4-catalog` (MK2, MK3 y MK4 aún sin PR) |
| **Fase / tarea** | MK5 (marca del Portal con sello y aviso de deriva) hecho y revisado: 4 hallazgos leves en `docs/records/pending.md`. Presupuesto de compactaciones: 0. Preguntas abiertas: Q-28 y Q-29 |
| **Último punto estable** | MK5 en `claude/mk5-brand`, sin PR (MK2 a MK4 tampoco) |
| **Siguiente paso** | MK6, página: portada, detalle, detección de plataforma, i18n como el Portal y distintivo «Beta»; antes, el arreglo de `valueOf` en pendientes. Tras `npm ci` |
| **Check** | `bash .claude/gw/scripts/check.sh` (workflows, tests, tipos, build), antes `npm ci`: verde |

## Para la próxima publicación

PR de `version/0.1.0` a `main` con la instalación del workflow, tras las tres fases de «Antes de ir a `main`».

## Hecho (5 últimas)

1. 2026-12-11 — MK5: tokens, logo y fuentes copiados del Portal (`npm run brand:sync` y `brand:check`) y `docs/marca.md`.
2. 2026-12-11 — MK4: generador de `catalog.json` (`npm run catalog`) con última entrada buena y avisos.
3. 2026-12-11 — MK3: esquemas del manifiesto y de `products.json`, manifiestos de ejemplo, tipos compartidos y validador con ajv.
4. 2026-12-11 — MK2: esqueleto Vite + React + TS con el i18n del Portal (es, gl, en) y `npm run check` en el check y el CI.
5. 2026-12-11 — MK1: diseño del marketplace, roadmap hasta la 1.0.0 (fin de la beta), GVSDealer activado y repo registrado.

## Pendiente

Lo pendiente está en [`docs/records/pending.md`](records/pending.md); se añade y se quita allí.

## Comprobar el estado

- Últimos commits: `git fetch origin <rama> && git log --oneline -5 origin/<rama>`.
- El check: `bash .claude/gw/scripts/check.sh`.
- Flujo bien montado: `python3 .claude/gw/scripts/doctor.py`.
- Estado de la bitácora tal como lo recibe una sesión nueva: `python3 .claude/gw/scripts/recover.py --state`.
