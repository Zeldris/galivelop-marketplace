<!-- galivelop-workflow v0.10.2 -->
# Bitácora (traspaso)

> Léela entera al empezar cualquier sesión. Lo que no está subido no existe: commit + push en cada punto estable,
> con esta bitácora actualizada en el mismo commit. El flujo nunca la sobrescribe una vez creada.

## Estado actual

| Campo | Valor |
|---|---|
| **Rama** | `claude/v020-mk9`, desde `version/0.2.0` |
| **Fase / tarea** | MK9 en curso: ninguna release de producto lleva aún manifiesto; catálogo vacío. La 0.1.0 está publicada en https://zeldris.github.io/galivelop-marketplace/ (sin etiqueta `v0.1.0`); su anuncio espera al primer producto (decidido el 2026-12-11) |
| **Último punto estable** | `main` en `5ae97b7` |
| **Siguiente paso** | MK9: abrir sesión en los repos sin avanzar (terminal: publicar release; shared-dealer, image-generator, workflow, voice-generator, instalador-wmf-tarkor) y volver a mirar el Buzón; respuesta de la persona sobre la etiqueta `v0.1.0`. La 0.2.0 va a `main` solo con su confirmación; al publicarse, envía el sitemap en Search Console. Con el primer producto: revisa la web y confirma `gvsd announce 0.1.0` |
| **Check** | `bash .claude/gw/scripts/check.sh` (workflows, tests, tipos, build), antes `npm ci`: verde |

Peticiones de MK8 (las sigue MK9): terminal `P-ws75p0`, shared-dealer `P-wffbca`, image-generator `P-5p8wmc`,
workflow `P-7mh4cz`, voice-generator `P-r3rscf`, instalador-wmf-tarkor `P-zm2rhx`, Portal `P-37qzyb` (espera la 0.1.0).
Estado el 2026-12-11 (MK9, 15:30 UTC): terminal aceptada, con el manifiesto (válido) en su rama por defecto desde
`f405272`, posterior a la v1.1.1: falta una release nueva. shared-dealer e image-generator vistas, sin aceptar;
workflow, voice-generator y instalador-wmf-tarkor sin acuse; Portal en espera (pide la etiqueta `v0.1.0` y un producto).
Ninguna entregada.

## Para la próxima publicación

La 0.1.0 está en `main`. `gvsd announce 0.1.0`, cuando el catálogo tenga al menos un producto (la Petición `P-37qzyb` al Portal espera ese anuncio).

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
