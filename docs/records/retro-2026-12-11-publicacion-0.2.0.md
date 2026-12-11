# Retro: publicación de la 0.2.0 (MK9, MK10, MK11, MK20)

**Estado:** aprobada y aplicada (P1, P2, P3), 2026-12-11.

## Gasto (gw-opt-tokens, 2026-12-11)

Última sesión (MK9): 17 llamadas, 68k de contexto medio, 1,15 M de entrada con 95 % de caché, ninguna compactación y un
30 % de arranque fijo del sistema. Queda bajo el umbral de 150k: no se propone ningún cambio de gasto.

## Revisión (fase 1)

Desde la última revisión de bloque (`c9b6ff1`, MK10) solo cambian documentos y el número de versión: sin hallazgos.

## Propuestas

- **P1. Test de versión.** `README.md` («Status: x.y.z») y la primera entrada de `CHANGELOG.md` coinciden con la versión
  de `package.json`. El README ya llegó atrasado a la 0.1.0 (P1 de aquella retro). Riesgo: ninguno.
- **P2. `git config core.hooksPath .githooks`** (aviso de `doctor.py`): la ruta absoluta haría que un worktree corriera
  los ganchos de este checkout. Es configuración local. Riesgo: ninguno.
- **P3. Barrido MK21 en la `0.3.0`: leves de `pages.yml`** en `docs/records/pending.md`:
  - el filtro `paths` de la prueba de humo no incluye `src/data/**`, `package.json`, `package-lock.json` ni `tsconfig*.json`;
  - si la web publicada da 404 y a la vez falla la API, se publica un catálogo vacío en verde;
  - `concurrency` solo está en `deploy`: una ejecución con un build más antiguo puede desplegar la última.

## Sin propuesta

- El prefijo de `gvsd-inbox` y `gvsd-send`: ya decidido en la retro de la 0.1.0.
- `task.py deviations`: vacío.

## For Galivelop-workflow

Nada nuevo.
