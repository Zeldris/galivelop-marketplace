# Diseño del marketplace (MK1)

Decisiones tomadas en la sesión de diseño; las preguntas y respuestas completas están en `docs/questions.md`.

## Decisiones

| # | Decisión | Pregunta |
|---|---|---|
| 1 | Un **catálogo** (archivo de datos) es la única fuente. De él sale primero una **página web estática**; un cliente que instala y actualiza vendrá después y leerá el mismo catálogo. | Q-1 |
| 2 | Público general: cualquiera que quiera usar los productos. | Q-2 |
| 3 | Entran solo los productos **públicos** con algo instalable publicado; los demás, cuando publiquen; los privados, nunca. | Q-3 |
| 4 | Cada repo de producto publica su **manifiesto**; este repo guarda solo la lista de repos y los agrega. | Q-4 |
| 5 | Los binarios se quedan en las **releases de cada repo**; el marketplace solo enlaza. | Q-5 |
| 6 | Plataformas: Linux x86_64 (SteamOS incluido) y Windows x64. macOS, fuera por ahora. | Q-6 |
| 7 | El repo está registrado en GVSDealer como `marketplace`. | Q-7 |
| 8 | La página usa los **mismos estilos que Portal-Galivelop** (su `docs/marca.md`). | indicación de la persona |
