# Retro: publicación de la 0.4.0 (MK13, MK14, MK23, MK24)

**Estado:** aprobada y aplicada (P1, P2, P3), 2026-12-21: P1 y P2 son MK25 y MK26 en la `0.5.0`; P3 hecha con `npm run brand:sync`.

## Gasto (gw-opt-tokens, 2026-12-21)

Última sesión (cierre de la 0.4.0): 12 llamadas, 62k de contexto medio, 749k de entrada con 89 % de caché, ninguna
compactación y un 43 % de arranque fijo del sistema. Queda bajo el umbral de 150k: no se propone ningún cambio de gasto.
Lo más pesado fue una consulta que juntó `pending.md` y la hoja de ruta enteras (~5k arrastrados); no se repite.

## Revisión (fase 1)

Cada bloque de código pasó su revisión (`Findings:` en MK13, MK14 y MK24). Desde la última (`dbd3d68`) solo cambian la
bitácora y el ledger: sin hallazgos.

## Propuestas

- **P1. Barrido MK25 en la `0.5.0`: leves de `src/client/commands.ts`** en `docs/records/pending.md` (la persona elige
  cuáles entran):
  - `installDeb`: al actualizar no se comprueba que el paquete coincida con el registrado;
  - `removeDeb`: la revalidación del nombre es redundante con la de `readRegistry`;
  - `apt install` y `apt remove` van sin `-y`: con `--yes` sin terminal apt aborta;
  - `typeChanged`: un deb instalado sin `pkexec` ni `sudo` falla como «cambió de tipo»;
  - `installNsis`: el hash previo no se compara con `asset.sha256` ni se repite antes del reintento elevado;
  - un desinstalador NSIS que sale antes de acabar se da por quitado.
  Riesgo: ninguno; cada punto lleva su test. Es del proyecto.
- **P2 (MK26). Trabajo de CI en `windows-latest`** (workflow aparte, `check.yml` es del flujo) que construya `gvmarket.exe` y
  lo publique en la release. Sin él la parte de Windows de la 0.4.0 no llega a nadie. Riesgo: ninguno; dependería de
  que `postject` funcione sin la firma de `node.exe`, cosa que solo se ve corriéndolo. Es del proyecto; mejor dentro
  de MK15 o antes.
- **P3. `npm run brand:sync`** antes de publicar: el check avisa de que el logo del Portal cambió desde `42a415b`.
  Riesgo: ninguno; el diff se mira antes del commit. Es del proyecto.

## Sin propuesta

- Navegación, comprobaciones y reglas de revisión: nada falló en esta sesión.
- Desviaciones del guardián de alcance: sin registros.
- Skills del proyecto: `gw-selector`, `gw-opt-tokens` y `retro` funcionaron; sin cambios.

## For Galivelop-workflow

- Nada nuevo.
