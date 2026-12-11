<!-- galivelop-workflow v0.10.2 -->
# Bitácora (traspaso)

> Léela entera al empezar cualquier sesión. Lo que no está subido no existe: commit + push en cada punto estable,
> con esta bitácora actualizada en el mismo commit. El flujo nunca la sobrescribe una vez creada.

## Estado actual

| Campo | Valor |
|---|---|
| **Rama** | `claude/v030-mk9`, desde `version/0.3.0` |
| **Fase / tarea** | MK9 en curso: la 0.2.0 está en `main` (PR #11) y publicada en https://zeldris.github.io/galivelop-marketplace/ con GVTerm 1.1.2; faltan los manifiestos de los demás productos |
| **Último punto estable** | `main` en `54e9925` |
| **Siguiente paso** | La persona revisa la web y decide Q-33 (etiqueta `v0.2.0` y `gvsd announce 0.2.0`), y envía el sitemap en Search Console. Después, seguir MK9 y empezar la 0.3.0 (MK12) |
| **Check** | `bash .claude/gw/scripts/check.sh` (workflows, tests, tipos, build), antes `npm ci`: verde |

Peticiones de MK8 (las sigue MK9): terminal `P-ws75p0`, shared-dealer `P-wffbca`, image-generator `P-5p8wmc`,
workflow `P-7mh4cz`, voice-generator `P-r3rscf`, instalador-wmf-tarkor `P-zm2rhx`, Portal `P-37qzyb` (espera la 0.1.0).
Estado el 2026-12-11 (MK9, 17:00 UTC): terminal entregada (v1.1.2) y `P-ws75p0` cerrada. shared-dealer e image-generator
vistas, sin aceptar; workflow, voice-generator y instalador-wmf-tarkor sin acuse; Portal en espera de la web con producto.

## Para la próxima publicación

La 0.2.0 está en `main` y en la web. `gvsd announce 0.2.0` cuando la persona la revise (la Petición `P-37qzyb` al Portal espera ese anuncio).

## Hecho (5 últimas)

1. 2026-12-11 — 0.2.0 en `main` y publicada: SEO (MK10), guía para autores (MK11), esquema más estricto (MK20).
2. 2026-12-11 — MK8: Petición de manifiesto a los seis productos, suscripción a sus anuncios y Petición al Portal.
3. 2026-12-11 — MK7: `pages.yml` (cron diario y a mano, solo desde `main`) y prueba de humo `--smoke` en los PR.
4. 2026-12-11 — MK6: página con portada, detalle, plataforma detectada, es/gl/en y «Beta»; `/gl/` y `/en/` en el build.
5. 2026-12-11 — MK5: tokens, logo y fuentes copiados del Portal (`npm run brand:sync` y `brand:check`) y `docs/marca.md`.

## Pendiente

Lo pendiente está en [`docs/records/pending.md`](records/pending.md); se añade y se quita allí.

## Comprobar el estado

- Últimos commits: `git fetch origin <rama> && git log --oneline -5 origin/<rama>`.
- El check: `bash .claude/gw/scripts/check.sh`.
- Flujo bien montado: `python3 .claude/gw/scripts/doctor.py`.
- Estado de la bitácora tal como lo recibe una sesión nueva: `python3 .claude/gw/scripts/recover.py --state`.
