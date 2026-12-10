# Questions

Questions for the user, one entry each; `python3 .claude/gw/scripts/questions.py` reads and rewrites this
file (format: header of scripts/questions.py). Answer by number: `questions.py answer "5. a, 6. ok"`.

## Q-1
- Refs: MK1
- Status: answered
- Asked: 2026-12-10
- Question: ¿Qué forma tiene el marketplace: (a) página web con enlaces, (b) app de escritorio que instala y actualiza, (c) CLI, (d) catálogo como fuente única, con página web primero y cliente después?
- Recommendation: d: un catálogo (archivo de datos) como única fuente, una página web estática generada de él ahora, y un cliente que instala y actualiza más adelante
- Answer: ok
- Answered: 2026-12-10

## Q-2
- Refs: MK1
- Status: answered
- Asked: 2026-12-10
- Question: ¿Para quién es: público general o solo tus máquinas?
- Recommendation: Público: cualquiera que quiera usar los productos; tus propias máquinas son un caso más
- Answer: ok
- Answered: 2026-12-10

## Q-3
- Refs: MK1
- Status: answered
- Asked: 2026-12-10
- Question: ¿Qué productos entran?
- Recommendation: Solo productos públicos con algo instalable publicado; los demás entran cuando publiquen
- Answer: ok
- Answered: 2026-12-10

## Q-4
- Refs: MK1
- Status: answered
- Asked: 2026-12-10
- Question: ¿Dónde vive la ficha de cada producto: catálogo central en este repo o manifiesto publicado por cada repo?
- Recommendation: Cada repo de producto publica un manifiesto propio y el marketplace solo guarda la lista de repos y los agrega
- Answer: ok
- Answered: 2026-12-10

## Q-5
- Refs: MK1
- Status: answered
- Asked: 2026-12-10
- Question: ¿Dónde se alojan las descargas: en las releases de cada repo o espejadas aquí?
- Recommendation: Los binarios se quedan en las releases de cada repo; el marketplace solo enlaza
- Answer: ok
- Answered: 2026-12-10

## Q-6
- Refs: MK1
- Status: answered
- Asked: 2026-12-10
- Question: ¿Qué plataformas se soportan?
- Recommendation: Linux x86_64 (SteamOS incluido) y Windows x64; macOS fuera por ahora
- Answer: ok
- Answered: 2026-12-10

## Q-7
- Refs: MK1
- Status: answered
- Asked: 2026-12-10
- Question: ¿Se registra galivelop-marketplace en GVSDealer?
- Recommendation: Sí, registrar el repo en GVSDealer como marketplace
- Answer: ok
- Answered: 2026-12-10

## Q-8
- Refs: MK1
- Status: open
- Asked: 2026-12-10
- Question: ¿Tiene el marketplace su propio docs/marca.md que remite al del Portal?
- Recommendation: Sí: docs/marca.md propio que declara canónica la hoja del Portal y solo añade lo del marketplace, como ade, terminal y shared-dealer

## Q-9
- Refs: MK1
- Status: open
- Asked: 2026-12-10
- Question: ¿Cómo llegan los estilos del Portal: (a) copia con sello y check de deriva, (b) CSS cargado desde la web del Portal, (c) paquete npm publicado por el Portal?
- Recommendation: a: copia de los tokens (base.css, tokens.json) y el logo, con el commit del Portal apuntado y un check que avisa si el Portal cambió; fuentes con los mismos paquetes @fontsource

## Q-10
- Refs: MK1
- Status: open
- Asked: 2026-12-10
- Question: ¿Con qué stack se hace la página?
- Recommendation: Mismo stack que el Portal: Vite + React + TypeScript, con su test de reglas de marca adaptado

## Q-11
- Refs: MK1
- Status: open
- Asked: 2026-12-10
- Question: ¿Dónde se publica la página?
- Recommendation: GitHub Pages de este repo, enlazado desde el Portal

## Q-12
- Refs: MK1
- Status: open
- Asked: 2026-12-10
- Question: ¿En qué idiomas?
- Recommendation: Los mismos idiomas que el Portal, con su mismo sistema i18n

## Q-13
- Refs: MK1
- Status: open
- Asked: 2026-12-10
- Question: ¿Qué formato y ubicación tiene el manifiesto de producto?
- Recommendation: galivelop-product.json en la raíz del repo de producto, leído en el tag de la última release: id, nombre, descripción por idioma, icono, licencia, web y, por plataforma, patrón del asset, tipo de instalación (appimage, deb, nsis, script, plugin) e instrucciones

## Q-14
- Refs: MK1
- Status: open
- Asked: 2026-12-10
- Question: ¿Cómo y cuándo se regenera el catálogo?
- Recommendation: Action con cron diario y lanzamiento manual que regenera catálogo y página; el marketplace se suscribe por GVSDealer a los anuncios de versión de los productos

## Q-15
- Refs: MK1
- Status: open
- Asked: 2026-12-10
- Question: ¿Cómo consiguen los productos su manifiesto?
- Recommendation: Sí: una Petición por GVSDealer a cada repo de producto para que añada su manifiesto
