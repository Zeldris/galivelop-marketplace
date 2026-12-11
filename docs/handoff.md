<!-- galivelop-workflow v0.10.2 -->
# Bitácora (traspaso)

> Léela entera al empezar cualquier sesión. Lo que no está subido no existe: commit + push en cada punto estable,
> con esta bitácora actualizada en el mismo commit. El flujo nunca la sobrescribe una vez creada.

## Estado actual

| Campo | Valor |
|---|---|
| **Rama** | `claude/v010-release`, sale de `version/0.1.0` |
| **Fase / tarea** | Publicando la 0.1.0: fase 1 (SHIP) y retro escritas, check en verde; falta la decisión de la retro y la fase 3. Presupuesto de compactaciones: 1 |
| **Último punto estable** | `version/0.1.0` en `cfdbee2` |
| **Siguiente paso** | La persona decide la retro (`docs/records/retro-2026-12-11-publicacion-0.1.0.md`); aplicar, `reviewed.sh`, PR a `version/0.1.0` y PR de esta a `main` |
| **Check** | `bash .claude/gw/scripts/check.sh` (workflows, tests, tipos, build), antes `npm ci`: verde |

Peticiones de MK8 (las sigue MK9): terminal `P-ws75p0`, shared-dealer `P-wffbca`, image-generator `P-5p8wmc`,
workflow `P-7mh4cz`, voice-generator `P-r3rscf`, instalador-wmf-tarkor `P-zm2rhx`, Portal `P-37qzyb` (espera la 0.1.0).

## Para la próxima publicación

PR de `version/0.1.0` a `main` con la instalación del workflow, tras las tres fases de «Antes de ir a `main`».
Al publicar la 0.1.0: `gvsd announce 0.1.0` (la Petición `P-37qzyb` al Portal espera ese anuncio).

## Hecho (5 últimas)

1. 2026-12-11 — MK8: Petición de manifiesto a los seis productos, suscripción a sus anuncios y Petición al Portal.
2. 2026-12-11 — MK7: `pages.yml` (cron diario y a mano, solo desde `main`) y prueba de humo `--smoke` en los PR.
3. 2026-12-11 — MK6: página con portada, detalle, plataforma detectada, es/gl/en y «Beta»; `/gl/` y `/en/` en el build.
4. 2026-12-11 — MK5: tokens, logo y fuentes copiados del Portal (`npm run brand:sync` y `brand:check`) y `docs/marca.md`.
5. 2026-12-11 — MK4: generador de `catalog.json` (`npm run catalog`) con última entrada buena y avisos.

## Pendiente

Lo pendiente está en [`docs/records/pending.md`](records/pending.md); se añade y se quita allí.

## Comprobar el estado

- Últimos commits: `git fetch origin <rama> && git log --oneline -5 origin/<rama>`.
- El check: `bash .claude/gw/scripts/check.sh`.
- Flujo bien montado: `python3 .claude/gw/scripts/doctor.py`.
- Estado de la bitácora tal como lo recibe una sesión nueva: `python3 .claude/gw/scripts/recover.py --state`.
