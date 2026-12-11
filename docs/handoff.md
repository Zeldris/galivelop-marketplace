<!-- galivelop-workflow v0.10.2 -->
# Bitácora (traspaso)

> Léela entera al empezar cualquier sesión. Lo que no está subido no existe: commit + push en cada punto estable,
> con esta bitácora actualizada en el mismo commit. El flujo nunca la sobrescribe una vez creada.

## Estado actual

| Campo | Valor |
|---|---|
| **Rama** | `claude/mk2-skeleton`, sale de `version/0.1.0` |
| **Fase / tarea** | MK2 (esqueleto Vite + React + TS), sin empezar. Presupuesto de compactaciones: 1 |
| **Último punto estable** | PR #2 (diseño MK1) fusionado en `version/0.1.0` |
| **Siguiente paso** | Empezar MK2 según `docs/roadmap.md` y las decisiones 11, 13 y 24 de `docs/design/marketplace.md` |
| **Check** | `python3 .claude/gw/scripts/ci-local.py --validate`: verde (aún no hay código ni tests propios: deuda hasta que exista) |

## Para la próxima publicación

PR de `version/0.1.0` a `main` con la instalación del workflow, tras las tres fases de «Antes de ir a `main`».

## Hecho (5 últimas)

1. 2026-12-11 — MK1: diseño del marketplace, roadmap hasta la 1.0.0 (fin de la beta), GVSDealer activado y repo registrado.
2. 2026-12-10 — Repo público creado y workflow v0.10.2 instalado, con licencia MIT.

## Pendiente

Lo pendiente está en [`docs/records/pending.md`](records/pending.md); se añade y se quita allí.

## Comprobar el estado

- Últimos commits: `git fetch origin <rama> && git log --oneline -5 origin/<rama>`.
- El check: `python3 .claude/gw/scripts/ci-local.py --validate`.
- Flujo bien montado: `python3 .claude/gw/scripts/doctor.py`.
- Estado de la bitácora tal como lo recibe una sesión nueva: `python3 .claude/gw/scripts/recover.py --state`.
