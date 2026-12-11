<!-- galivelop-workflow v0.10.2 -->
# Bitácora (traspaso)

> Léela entera al empezar cualquier sesión. Lo que no está subido no existe: commit + push en cada punto estable,
> con esta bitácora actualizada en el mismo commit. El flujo nunca la sobrescribe una vez creada.

## Estado actual

| Campo | Valor |
|---|---|
| **Rama** | `claude/v030-mk22`, desde `version/0.3.0` (`c64f1b3`, con MK12 y MK21) |
| **Fase / tarea** | MK12 en curso (cliente `gvmarket`, contrato en `docs/design/marketplace.md`): trozo A hecho y revisado (`src/client/catalog.ts`, `paths.ts`, `registry.ts`, `https.ts` con sus tests); trozo B hecho (`download.ts`, `install.ts`); trozo C hecho y revisado (`messages.ts`, `commands.ts`, `cli.ts`; leves en pendientes); trozo D hecho y revisado (leves en pendientes; `scripts/build-client.ts`, `npm run client:build`, README; el ejecutable se probó en local). MK21 hecho y revisado. MK9 en curso: faltan los manifiestos de los demás productos. Presupuesto de compactaciones: 1 |
| **Último punto estable** | `main` en `54e9925` |
| **Siguiente paso** | MK22 hecha, revisada (Findings: 4 arreglados) y con CI verde en `7aefa81`; roadmap marcado. `gw-opt-tokens` aplicado (`.claude/gw/gw-opt-tokens.md`); retro escrita en `docs/records/retro-2026-12-11-mk22.md` y presentada, aprobada (P1 `MK23` barrido de `validate.ts`, P2 test del binario, nota al workflow; se llevan a `MK23` en la 0.4.0 (roadmap)). PR #13 fusionado en `version/0.3.0` (`f4cc2cf`, CI verde). Decididas (decisiones 33-36 del diseño) las reglas de `deb` y `plugin`; MK13 pasa a la 0.4.0 con MK23. Falta: el PR de `version/0.3.0` a `main` (tres fases: revisión, entorno, cierre; a `main` solo con confirmación de la persona). Pendiente de otra máquina: `gvmarket` solo probado en Linux x64; Windows y macOS por comprobar. La persona envía el sitemap en Search Console |
| **Check** | `bash .claude/gw/scripts/check.sh` (workflows, tests, tipos, build), antes `npm ci`: verde |

Peticiones de MK8 (las sigue MK9): terminal `P-ws75p0`, shared-dealer `P-wffbca`, image-generator `P-5p8wmc`,
workflow `P-7mh4cz`, voice-generator `P-r3rscf`, instalador-wmf-tarkor `P-zm2rhx`, Portal `P-37qzyb` (espera la 0.1.0).
Estado el 2026-12-11 (MK9, 17:00 UTC): terminal entregada (v1.1.2) y `P-ws75p0` cerrada. shared-dealer e image-generator
vistas, sin aceptar; workflow, voice-generator y instalador-wmf-tarkor sin acuse; Portal en espera de la web con producto.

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
