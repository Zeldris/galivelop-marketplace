<!-- galivelop-workflow v0.10.2 -->
# Bitácora (traspaso)

> Léela entera al empezar cualquier sesión. Lo que no está subido no existe: commit + push en cada punto estable,
> con esta bitácora actualizada en el mismo commit. El flujo nunca la sobrescribe una vez creada.

## Estado actual

| Campo | Valor |
|---|---|
| **Rama** | `claude/mk4-catalog`, sale de `claude/mk3-manifest` (MK2 y MK3 aún sin PR) |
| **Fase / tarea** | MK4 (generador de `catalog.json`) hecho y revisado: 2 hallazgos medios arreglados (regex lentas), los leves en `docs/records/pending.md`. Presupuesto de compactaciones: 0. Preguntas abiertas: Q-28 y Q-29 |
| **Último punto estable** | MK4 en `claude/mk4-catalog`, sin PR (MK2 y MK3 tampoco) |
| **Siguiente paso** | MK5, marca: `docs/marca.md` que remite al Portal, copia de tokens, logo y fuentes con su commit apuntado, y check de deriva |
| **Check** | `bash .claude/gw/scripts/check.sh` (workflows, tests, tipos, build), antes `npm ci`: verde |

## Para la próxima publicación

PR de `version/0.1.0` a `main` con la instalación del workflow, tras las tres fases de «Antes de ir a `main`».

## Hecho (5 últimas)

1. 2026-12-11 — MK4: generador de `catalog.json` (`npm run catalog`) con última entrada buena y avisos.
2. 2026-12-11 — MK3: esquemas del manifiesto y de `products.json`, manifiestos de ejemplo, tipos compartidos y validador con ajv.
3. 2026-12-11 — MK2: esqueleto Vite + React + TS con el i18n del Portal (es, gl, en) y `npm run check` en el check y el CI.
4. 2026-12-11 — MK1: diseño del marketplace, roadmap hasta la 1.0.0 (fin de la beta), GVSDealer activado y repo registrado.
5. 2026-12-10 — Repo público creado y workflow v0.10.2 instalado, con licencia MIT.

## Pendiente

Lo pendiente está en [`docs/records/pending.md`](records/pending.md); se añade y se quita allí.

## Comprobar el estado

- Últimos commits: `git fetch origin <rama> && git log --oneline -5 origin/<rama>`.
- El check: `bash .claude/gw/scripts/check.sh`.
- Flujo bien montado: `python3 .claude/gw/scripts/doctor.py`.
- Estado de la bitácora tal como lo recibe una sesión nueva: `python3 .claude/gw/scripts/recover.py --state`.
