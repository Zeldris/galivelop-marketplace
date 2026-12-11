<!-- galivelop-workflow v0.10.2 -->
# gw-opt-tokens — notas del proyecto

Las lee la skill `gw-opt-tokens` antes de proponer nada, y se actualizan cuando la persona aprueba un cambio. El flujo
las crea una vez; desde entonces son del proyecto.

## Herramientas que ya ahorran

<!-- Una línea cada una, con cómo se corre. -->
- `python3 .claude/gw/scripts/recover.py --state` y `--search "<texto>"`: recuperar lo que se llevó una
  compactación.
- `gw-orchestrate-dealer`: el trabajo de más de un paso, repartido a subagentes de contexto limpio.

## Costes conocidos

<!-- Lo que se ha visto que cuesta mucho en este proyecto (archivos grandes leídos enteros, salidas largas...). -->
- Marcar una fila del roadmap: siempre `python3 .claude/gw/scripts/roadmap.py done <id>`, nunca `sed -i` por número de línea
  (en MK22 falló y costó un reintento con `--force` y 3 lecturas de `docs/roadmap.md`, ~1.000 tokens).

## Ajustes en vigor

- Ventana de compactación automática: `CLAUDE_CODE_AUTO_COMPACT_WINDOW` en `.claude/settings.json`.

## Referencias medidas

<!-- Cifras medidas con las que comparar: fecha, sesión, contexto medio, llamadas, total. -->
- 2026-12-11, `claude/v030-mk22` (solo el cierre; el log de la sesión larga se perdió con el `/clear`): 9 llamadas,
  contexto medio 38.014 (suelo 35.378, techo 40.023), caché 93 %, arranque fijo ~13.154 por llamada (35 %).
- Al cerrar cada tarea, antes del `/clear`: `python3 .claude/skills/gw-opt-tokens/scripts/measure.py --hours 0` y apuntar aquí la cifra.
