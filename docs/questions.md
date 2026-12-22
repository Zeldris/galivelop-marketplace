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
- Status: answered
- Asked: 2026-12-10
- Question: ¿Tiene el marketplace su propio docs/marca.md que remite al del Portal?
- Recommendation: Sí: docs/marca.md propio que declara canónica la hoja del Portal y solo añade lo del marketplace, como ade, terminal y shared-dealer
- Answer: ok
- Answered: 2026-12-10

## Q-9
- Refs: MK1
- Status: answered
- Asked: 2026-12-10
- Question: ¿Cómo llegan los estilos del Portal: (a) copia con sello y check de deriva, (b) CSS cargado desde la web del Portal, (c) paquete npm publicado por el Portal?
- Recommendation: a: copia de los tokens (base.css, tokens.json) y el logo, con el commit del Portal apuntado y un check que avisa si el Portal cambió; fuentes con los mismos paquetes @fontsource
- Answer: ok
- Answered: 2026-12-10

## Q-10
- Refs: MK1
- Status: answered
- Asked: 2026-12-10
- Question: ¿Con qué stack se hace la página?
- Recommendation: Mismo stack que el Portal: Vite + React + TypeScript, con su test de reglas de marca adaptado
- Answer: ok
- Answered: 2026-12-10

## Q-11
- Refs: MK1
- Status: answered
- Asked: 2026-12-10
- Question: ¿Dónde se publica la página?
- Recommendation: GitHub Pages de este repo, enlazado desde el Portal
- Answer: ok
- Answered: 2026-12-10

## Q-12
- Refs: MK1
- Status: answered
- Asked: 2026-12-10
- Question: ¿En qué idiomas?
- Recommendation: Los mismos idiomas que el Portal, con su mismo sistema i18n
- Answer: ok
- Answered: 2026-12-10

## Q-13
- Refs: MK1
- Status: answered
- Asked: 2026-12-10
- Question: ¿Qué formato y ubicación tiene el manifiesto de producto?
- Recommendation: galivelop-product.json en la raíz del repo de producto, leído en el tag de la última release: id, nombre, descripción por idioma, icono, licencia, web y, por plataforma, patrón del asset, tipo de instalación (appimage, deb, nsis, script, plugin) e instrucciones
- Answer: ok
- Answered: 2026-12-10

## Q-14
- Refs: MK1
- Status: answered
- Asked: 2026-12-10
- Question: ¿Cómo y cuándo se regenera el catálogo?
- Recommendation: Action con cron diario y lanzamiento manual que regenera catálogo y página; el marketplace se suscribe por GVSDealer a los anuncios de versión de los productos
- Answer: ok
- Answered: 2026-12-10

## Q-15
- Refs: MK1
- Status: answered
- Asked: 2026-12-10
- Question: ¿Cómo consiguen los productos su manifiesto?
- Recommendation: Sí: una Petición por GVSDealer a cada repo de producto para que añada su manifiesto
- Answer: ok
- Answered: 2026-12-10

## Q-16
- Refs: MK1
- Status: answered
- Asked: 2026-12-10
- Question: ¿Qué archivos tiene el catálogo y qué publica?
- Recommendation: products.json en este repo con la lista de repos (owner/nombre); el build genera catalog.json, publicado en Pages junto a la página, con cada manifiesto resuelto: versión, fecha, URL y tamaño de cada asset y su sha256 si lo hay
- Answer: ok
- Answered: 2026-12-11

## Q-17
- Refs: MK1
- Status: answered
- Asked: 2026-12-10
- Question: ¿Qué pasa con un manifiesto inválido o una release incompleta?
- Recommendation: El esquema JSON del manifiesto vive en este repo; un manifiesto inválido o una release sin el asset esperado no rompe el build: se mantiene la última entrada buena y la Action deja un aviso visible
- Answer: ok
- Answered: 2026-12-11

## Q-18
- Refs: MK1
- Status: answered
- Asked: 2026-12-10
- Question: ¿Se muestran y exigen sumas sha256?
- Recommendation: La sha256 se muestra cuando el producto publica SHA256SUMS; recomendada en el esquema, no obligatoria
- Answer: ok
- Answered: 2026-12-11

## Q-19
- Refs: MK1
- Status: answered
- Asked: 2026-12-10
- Question: ¿Cómo se estructura la página?
- Recommendation: Una portada con una tarjeta por producto y una página de detalle por producto; el botón de descarga principal es el de la plataforma que se detecta, con las demás debajo
- Answer: ok
- Answered: 2026-12-11

## Q-20
- Refs: MK1
- Status: answered
- Asked: 2026-12-10
- Question: ¿Qué versiones se muestran?
- Recommendation: Solo la última release estable; las prereleases (a, b, rc) no se muestran
- Answer: ok
- Answered: 2026-12-11

## Q-21
- Refs: MK1
- Status: answered
- Asked: 2026-12-10
- Question: ¿Qué pasa con un producto que aún no tiene manifiesto?
- Recommendation: Un producto sin manifiesto no aparece; no hay fichas escritas a mano
- Answer: ok
- Answered: 2026-12-11

## Q-22
- Refs: MK1
- Status: answered
- Asked: 2026-12-10
- Question: ¿Qué entra en la versión 0.1.0?
- Recommendation: v0.1.0: esquema del manifiesto, products.json, generador de catalog.json, página, Action de Pages, marca.md y las Peticiones a los productos; el cliente que instala, en una versión posterior
- Answer: ok
- Answered: 2026-12-11

## Q-23
- Refs: MK1
- Status: answered
- Asked: 2026-12-11
- Question: ¿En qué lenguaje se escribe el generador de catalog.json?
- Recommendation: TypeScript con Node, el mismo toolchain que la página: un solo check (npm run check) y los tipos del catálogo compartidos entre generador y página
- Answer: ok
- Answered: 2026-12-11

## Q-24
- Refs: MK1
- Status: answered
- Asked: 2026-12-11
- Question: ¿Vale el reparto por versiones de docs/roadmap.md?
- Recommendation: Sí: 0.1.0 catálogo y página, 0.2.0 todos los productos, 0.3.0 cliente en Linux, 0.4.0 en Windows, 0.5.0 app de escritorio, 0.9.0 estabilización y 1.0.0 fin de la beta
- Answer: ok
- Answered: 2026-12-11

## Q-25
- Refs: MK1
- Status: answered
- Asked: 2026-12-11
- Question: ¿Cómo se ve que es beta?
- Recommendation: Sí: distintivo «Beta» en la página y beta: true en catalog.json hasta la 1.0.0; versiones 0.x
- Answer: ok
- Answered: 2026-12-11

## Q-26
- Refs: MK1
- Status: answered
- Asked: 2026-12-11
- Question: ¿La app de escritorio entra antes de la 1.0.0 o después?
- Recommendation: Antes de la 1.0.0: la beta se cierra con el cliente completo
- Answer: ok
- Answered: 2026-12-11

## Q-27
- Refs: MK1
- Status: answered
- Asked: 2026-12-11
- Question: ¿SHA256SUMS pasa a ser obligatorio antes de la 1.0.0?
- Recommendation: Sí: desde la 0.9.0 un producto sin SHA256SUMS no entra en el catálogo
- Answer: ok
- Answered: 2026-12-11

## Q-28
- Refs: MK3
- Status: answered
- Asked: 2026-12-11
- Question: ¿Qué repos van en products.json?
- Recommendation: galivelop-terminal, galivelop-shared-dealer, galivelop-image-generator, galivelop-voice-generator, Galivelop-workflow e Instalador-WMF-Tarkor; fuera las librerías (artifacts, models) y lo que no tiene instalador
- Answer: ok
- Answered: 2026-12-11

## Q-29
- Refs: MK3
- Status: answered
- Asked: 2026-12-11
- Question: ¿El patrón de asset es obligatorio en todos los tipos de instalación?
- Recommendation: obligatorio para appimage, deb y nsis; opcional para script y plugin, que se instalan desde el repo y sus releases no llevan asset
- Answer: ok
- Answered: 2026-12-11

## Q-30
- Refs:
- Status: answered
- Asked: 2026-12-11
- Question: El Portal (P-37qzyb) enlaza cuando exista la etiqueta v0.1.0, y este repo no tiene ninguna etiqueta. ¿La creo y la subo sobre el commit de main de la 0.1.0 (5ae97b7)?
- Recommendation: sí
- Answer: si
- Answered: 2026-12-11

## Q-31
- Refs: MK9
- Status: answered
- Asked: 2026-12-11
- Question: Retro de la 0.2.0: ¿aplico P1 (test de versión), P2 (core.hooksPath) y P3 (barrido MK21)? a) todas b) otra selección
- Recommendation: a (aplicar P1, P2 y P3)
- Answer: a (aplicar P1, P2 y P3)
- Answered: 2026-12-11

## Q-32
- Refs: MK11
- Status: answered
- Asked: 2026-12-11
- Question: La orden de PowerShell para SHA256SUMS de docs/authors-guide.md no se ha ejecutado: ¿la compruebas en Windows antes de publicar la 0.2.0 o se publica y queda pendiente?
- Recommendation: publicar y dejarlo pendiente
- Answer: publicar y dejarlo pendiente
- Answered: 2026-12-11

## Q-33
- Refs: MK9
- Status: answered
- Asked: 2026-12-11
- Question: La 0.2.0 está publicada: ¿creo la etiqueta v0.2.0 sobre 54e9925 y envío gvsd announce 0.2.0?
- Recommendation: sí a las dos, tras revisar la web
- Answer: sí a las dos
- Answered: 2026-12-11

## Q-34
- Refs: MK12
- Status: answered
- Asked: 2026-12-11
- Question: ¿Cómo llega el cliente al usuario? a) TypeScript con los tipos del catálogo, ejecutable de Linux que no necesita Node b) paquete npm c) script de Python
- Recommendation: a: ejecutable de Linux sin Node, en TypeScript
- Answer: a
- Answered: 2026-12-11

## Q-35
- Refs: MK12
- Status: answered
- Asked: 2026-12-11
- Question: Tipo script: a) con archivo, se descarga, se comprueba la sha256 y se ejecuta solo si se confirma; sin archivo, solo instrucciones; quitar vale en MK12 solo para AppImage b) nunca se ejecutan scripts
- Recommendation: a
- Answer: a
- Answered: 2026-12-11

## Q-36
- Refs: MK12
- Status: answered
- Asked: 2026-12-11
- Question: Descarga sin sha256: a) avisar y pedir confirmación b) negarse a instalar
- Recommendation: a: avisar y pedir confirmación
- Answer: a
- Answered: 2026-12-11

## Q-37
- Refs: MK12
- Status: answered
- Asked: 2026-12-11
- Question: ¿Orden gvmarket, AppImage en ~/Applications con acceso en el menú y registro de lo instalado en ~/.local/share/gvmarket?
- Recommendation: sí
- Answer: sí
- Answered: 2026-12-11

## Q-38
- Refs:
- Status: answered
- Asked: 2026-12-21
- Question: Petición P-8xgbng (galivelop-social-manage): ¿aceptamos que los AppImage vivan en ~/Desktop/galivelop-apps/ con el logo o monograma de cada app (GVMK para el Marketplace)?
- Recommendation: Aceptar, como tarea nueva de 0.4.0 después del PR de MK14: gvmarket instala los AppImage en ~/Desktop/galivelop-apps/ y mueve ahí los ya instalados en ~/Applications al actualizarlos
- Answer: a (sí, aceptar)
- Answered: 2026-12-21

## Q-39
- Refs: MK15
- Status: answered
- Asked: 2026-12-22
- Question: App de escritorio (MK15), qué instala: a) AppImage, deb (con pkexec) y NSIS; un producto de tipo script solo enseña sus instrucciones y la orden gvmarket b) todo lo de la CLI, también ejecutar scripts tras confirmar en un diálogo c) solo AppImage y NSIS
- Recommendation: a: los scripts se ejecutan a ciegas en una ventana sin terminal; la app enseña sus instrucciones y la orden gvmarket, y se puede añadir después
- Answer: a
- Answered: 2026-12-22

## Q-40
- Refs: MK15
- Status: answered
- Asked: 2026-12-22
- Question: ¿La app comparte installed.json, lock, rutas y accesos de menú con gvmarket, y los dos núcleos (TS y Rust) se prueban contra los mismos casos en fixtures/client/?
- Recommendation: sí: lo que instala una lo ve y lo quita la otra, y los casos compartidos impiden que las reglas deriven entre TS y Rust
- Answer: sí
- Answered: 2026-12-22

## Q-41
- Refs: MK15
- Status: answered
- Asked: 2026-12-22
- Question: ¿Dónde se publican los paquetes de la app (AppImage, deb, NSIS)? a) en la release de cada versión del marketplace, junto a gvmarket.exe, con un workflow de paquetes b) en releases propias con tags aparte (desktop-v*)
- Recommendation: a: una sola versión y una sola release por versión del marketplace, como gvmarket.exe
- Answer: a
- Answered: 2026-12-22

## Q-42
- Refs: MK15
- Status: answered
- Asked: 2026-12-22
- Question: Si un programa NSIS ya se desinstaló desde los ajustes de Windows (no queda su clave en el registro de Windows), ¿puede «Quitar» ofrecer olvidar la entrada? Hoy pide desinstalar algo que ya no está y la entrada solo se va reinstalando.
- Recommendation: Sí, preguntando antes, en la app y en gvmarket: sin clave no queda nada que desinstalar. Cambia la decisión 37.
- Answer: Sí, preguntando antes, en la app y en gvmarket
- Answered: 2026-12-22
