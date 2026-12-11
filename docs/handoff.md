<!-- galivelop-workflow v0.10.2 -->
# Bitácora (traspaso)

> Léela entera al empezar cualquier sesión. Lo que no está subido no existe: commit + push en cada punto estable,
> con esta bitácora actualizada en el mismo commit. El flujo nunca la sobrescribe una vez creada.

## Estado actual

| Campo | Valor |
|---|---|
| **Rama** | `claude/v020-mk9`, desde `version/0.2.0` |
| **Fase / tarea** | Publicación de la 0.2.0 con MK9 abierta. MK9: el catálogo tiene su primer producto (GVTerm, terminal v1.1.2); faltan los demás. La web publicada (0.1.0, https://zeldris.github.io/galivelop-marketplace/) aún lo muestra vacío hasta que corra `pages.yml` |
| **Último punto estable** | `main` en `5ae97b7` |
| **Siguiente paso** | La persona decide la retro de la 0.2.0 (`docs/records/retro-2026-12-11-publicacion-0.2.0.md`, Q-31) y Q-32; luego `reviewed.sh`, PR a `version/0.2.0` y PR a `main`. Después de publicar: `gh workflow run pages.yml` (o el cron de las 04:23 UTC), revisar la web y confirmar `gvsd announce`, y enviar el sitemap en Search Console. Antes de `main`: la persona comprueba en Windows la orden de PowerShell de `docs/authors-guide.md` (MK11) o decide dejarla pendiente |
| **Check** | `bash .claude/gw/scripts/check.sh` (workflows, tests, tipos, build), antes `npm ci`: verde |

Peticiones de MK8 (las sigue MK9): terminal `P-ws75p0`, shared-dealer `P-wffbca`, image-generator `P-5p8wmc`,
workflow `P-7mh4cz`, voice-generator `P-r3rscf`, instalador-wmf-tarkor `P-zm2rhx`, Portal `P-37qzyb` (espera la 0.1.0).
Estado el 2026-12-11 (MK9, 17:00 UTC): terminal entregada (v1.1.2) y `P-ws75p0` cerrada. shared-dealer e image-generator
vistas, sin aceptar; workflow, voice-generator y instalador-wmf-tarkor sin acuse; Portal en espera de la web con producto.

## Para la próxima publicación

Con GVTerm en la web: `gvsd announce` de la versión publicada (la Petición `P-37qzyb` al Portal espera ese anuncio; `0.1.0` no se anunció).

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
