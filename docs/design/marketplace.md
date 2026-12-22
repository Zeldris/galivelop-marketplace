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
| 9 | El marketplace tiene su `docs/marca.md`, que declara canónica la hoja del Portal y solo añade lo propio. | Q-8 |
| 10 | Los estilos se **copian** del Portal (tokens de `src/estilos/base.css` y `front/tokens.json`, logo), con el commit del Portal apuntado y un check que avisa de la deriva; fuentes con los mismos paquetes `@fontsource`. | Q-9 |
| 11 | Stack de la página: el del Portal, Vite + React + TypeScript, con su test de reglas de marca adaptado. | Q-10 |
| 12 | Se publica en GitHub Pages de este repo, enlazada desde el Portal. | Q-11 |
| 13 | Idiomas: los del Portal, con su mismo sistema i18n. | Q-12 |
| 14 | Manifiesto: `galivelop-product.json` en la raíz del repo de producto, leído en el tag de la última release. Campos: id, nombre, descripción por idioma, icono, licencia, web y, por plataforma, patrón del asset, tipo de instalación (`appimage`, `deb`, `nsis`, `script`, `plugin`) e instrucciones. | Q-13 |
| 15 | Una GitHub Action con cron diario y lanzamiento manual regenera catálogo y página; el marketplace se suscribe por GVSDealer a los anuncios de versión de los productos. | Q-14 |
| 16 | Cada producto recibe una Petición por GVSDealer (`gvsd-send`) para añadir su manifiesto. | Q-15 |
| 17 | En este repo, `products.json` lista los repos (`owner/nombre`); el build genera `catalog.json`, publicado en Pages junto a la página, con cada manifiesto resuelto: versión, fecha y, por asset, URL, tamaño y sha256 si existe. Es lo que leerá el cliente. | Q-16 |
| 18 | El esquema JSON del manifiesto vive en este repo. Un manifiesto inválido o una release sin el asset esperado no rompen el build: se conserva la última entrada buena y la Action deja un aviso visible. | Q-17 |
| 19 | La sha256 se muestra cuando el producto publica `SHA256SUMS`; el esquema la recomienda, no la exige. | Q-18 |
| 20 | Portada con una tarjeta por producto y una página de detalle por producto; el botón principal descarga para la plataforma detectada, con las demás debajo. | Q-19 |
| 21 | Solo la última release estable; las prereleases (a, b, rc) no se muestran. | Q-20 |
| 22 | Un producto sin manifiesto no aparece; no hay fichas escritas a mano. | Q-21 |
| 23 | La v0.1.0 tiene esquema, `products.json`, generador de `catalog.json`, página, Action de Pages, `docs/marca.md` y las Peticiones a los productos. El cliente que instala, en una versión posterior. | Q-22 |
| 24 | El generador de `catalog.json` se escribe en TypeScript con Node: un solo check y tipos del catálogo compartidos con la página. | Q-23 |
| 25 | Roadmap por versiones hasta la `1.0.0` en `docs/roadmap.md`; todo lo anterior es beta. | Q-24 |
| 26 | La beta se ve: distintivo «Beta» en la página, `beta: true` en `catalog.json`, versiones 0.x. | Q-25 |
| 27 | La app de escritorio del cliente entra antes de la `1.0.0` (en la `0.5.0`). | Q-26 |
| 28 | Desde la `0.9.0`, un producto sin `SHA256SUMS` no entra en el catálogo. | Q-27 |
| 29 | El cliente de línea de órdenes es TypeScript, comparte los tipos del catálogo y se publica como un ejecutable de Linux x86_64 que no necesita Node. | Q-34 |
| 30 | Tipo `script` en el cliente: con asset, se descarga, se comprueba la sha256 y se ejecuta solo si la persona confirma; sin asset, solo se enseñan las instrucciones. En MK12, quitar vale solo para AppImage. | Q-35 |
| 31 | Descarga sin sha256: el cliente avisa y pide confirmación. | Q-36 |
| 32 | La orden es `gvmarket`; los AppImage van a `~/Applications` con acceso en el menú, y el registro de lo instalado a `~/.local/share/gvmarket`. | Q-37 |
| 33 | Tipo `deb` en el cliente: descarga, comprueba la sha256 y, con confirmación, instala con `apt install ./<archivo>` (con `pkexec`, o `sudo` en una terminal), nunca con `dpkg -i` ni en silencio. `remove` ejecuta `apt remove` con confirmación; el nombre del paquete sale de `dpkg-deb -f` y se guarda en el registro, nunca del catálogo. | Chat 2026-12-11 |
| 34 | Sin `apt` o `dpkg` (la Steam Deck usa `pacman`), el cliente enseña solo las instrucciones y no falla. | Chat 2026-12-11 |
| 35 | Tipo `plugin`: sigue siendo solo instrucciones y URL de la release hasta que haya un producto real con ese tipo. | Chat 2026-12-11 |
| 36 | Prioridad de tipos en `linux-x64`: `appimage`, `deb`, `script`; con `deb` y sin `apt`, se cae a `script`. MK13 pasa a la `0.4.0`, con MK23, para que la `0.3.0` no espere a la prueba en la Steam Deck. | Chat 2026-12-11 |
| 37 | Quitar un `nsis`: el cliente lee el `UninstallString` de la clave que lleva el id del producto bajo `Software\Microsoft\Windows\CurrentVersion\Uninstall` (`HKCU`, luego `HKLM`, luego `HKLM\WOW6432Node`), lo ejecuta con `/S` tras confirmación y quita la entrada del registro solo si sale con 0. Solo se acepta un `.exe` con ruta absoluta local; con otra forma, se enseña cómo quitarlo a mano; si las tres se pudieron consultar y no está en ninguna, se ofrece olvidar la entrada, preguntando antes, en la app y en `gvmarket` (Q-42, 2026-12-22). Si alguna no se pudo leer, no se ofrece. Los autores nombran esa clave como el id (`docs/authors-guide.md`). | Chat 2026-12-12 |
| 38 | Instalar un `nsis`: se descarga, se comprueba la sha256 y, tras confirmación, se ejecuta el instalador tal cual con `/S`, sin shell y solo si el archivo sigue siendo el descargado. Si falla, se enseñan las instrucciones del producto. En `windows-x64` el cliente solo elige `nsis` (un `script` no se ejecuta: necesita `bash`) o las instrucciones de un `plugin`. | Chat 2026-12-12 |
| 39 | Permisos en Windows: el cliente nunca se eleva solo. Si el instalador pide administrador y Windows no lo deja arrancar directo, se arranca por PowerShell con `-Verb RunAs` para que Windows pregunte a la persona. | Chat 2026-12-12 |
| 40 | En Windows los datos van a `%LOCALAPPDATA%\gvmarket` (registro, descargas, instaladores), en vez de `~/.local/share/gvmarket`. | Chat 2026-12-12 |
| 41 | Los AppImage de `gvmarket` van a `~/Desktop/galivelop-apps/<id>.AppImage` (ruta literal; se crea si falta) en vez de `~/Applications`: sustituye a la carpeta de la decisión 32. `update` mueve allí lo ya instalado. | P-8xgbng |
| 42 | La app de escritorio del cliente (MK15) se hace en Rust y Freya, como terminal y shared-dealer, y se empaqueta con cargo-packager (AppImage, deb, NSIS). El núcleo (catálogo, descarga, registro, instalación) se reescribe en Rust con las mismas reglas que `src/client/`; el cliente TS `gvmarket` sigue siendo la CLI. | Chat 2026-12-21 |

## Manifiesto: esquema y comprobación (MK3)

- El esquema está en `schema/galivelop-product.schema.json` y el de `products.json` en `schema/products.schema.json`;
  hay manifiestos de ejemplo en `schema/examples/`.
- `asset` es un nombre de archivo de la release en el que `*` es el único comodín (sin `/` ni `? [ ] { }`). Es
  obligatorio en `appimage`, `deb` y `nsis`; en `script` y `plugin` es opcional y, sin él, son obligatorias las
  `instructions` en es, gl y en. Pendiente de confirmar: Q-29 en `docs/questions.md`.
- Los `id` `gl`, `en`, `assets` y `brand` están reservados: chocarían con direcciones de la web.
- `nsis` solo en `windows-x64`; `appimage` y `deb`, solo en `linux-x64`.
- Cada tipo de instalación, como mucho una vez por plataforma.
- En `products.json`, dos repos que solo cambian en mayúsculas son el mismo (GitHub no las distingue): lo comprueba
  el generador, no el esquema.
- El generador valida con `src/generator/validate.ts` (solo Node); los tipos compartidos están en `src/data/types.ts`.

## Generador del catálogo (MK4)

`npm run catalog` (`node src/generator/cli.ts [--products products.json] [--previous <archivo o URL https>]
[--out public/catalog.json] [--smoke]`) escribe el catálogo, en el orden de `products.json`. `GITHUB_TOKEN` es opcional y solo
se envía a `api.github.com`. Los tipos del catálogo están en `src/data/types.ts`.

- **Release estable:** ni borrador, ni prerelease, ni tag con sufijo `a`, `b`, `rc`, `alpha` o `beta`. Gana la versión
  numérica más alta (un tag numérico gana a uno que no lo es); entre tags no numéricos, la publicada más tarde.
- **No se listan** (y pierden su entrada anterior): un repo privado o inexistente, o uno sin release estable.
- **Última entrada buena:** si falta el manifiesto, no es válido, un patrón no casa con exactamente un archivo, no se
  puede bajar `SHA256SUMS` o la API falla (red, cuota, 5xx), se conserva la entrada anterior con un aviso; sin entrada
  anterior, el producto no aparece. Un repo sin manifiesto y sin entrada anterior solo deja una nota.
- **Lo que el cliente rechazaría:** cada entrada, nueva o anterior, pasa también la validación de `gvmarket`
  (`validateProduct` de `src/client/catalog.ts`): una que no pasa es un error de ese producto como los demás, con
  aviso y el campo; se conserva la anterior si pasa y, si no, el producto no aparece.
- **Id repetido:** solo aparece el primer repo de la lista.
- **Paran el build:** un `products.json` no válido y un catálogo anterior ilegible o mal formado. Que no exista
  (archivo ausente o HTTP 404) equivale a vacío.
- Con `--previous` y sin ninguna entrada anterior de un repo de la lista (ausente, vacío o solo de repos que ya no
  están), un fallo pasajero de GitHub en cualquier petición (red, 429, 5xx o 403 por límite de peticiones) también lo
  para y no se escribe el catálogo. Un fallo que se repite en cada ejecución (otro 403, un 404, una respuesta rara) no
  lo para: ese producto no se lista y el resto se publica.
- Avisos y notas salen como órdenes de GitHub Actions (`::warning::`, `::notice::`) y la última línea los cuenta.

## Publicación en Pages (MK7)

`.github/workflows/pages.yml` genera el catálogo y la página y los publica: cada día y a mano, solo desde `main`.

- El catálogo se genera siempre con `--previous <web publicada>/catalog.json`; la dirección la da la propia web de
  Pages, así que un dominio propio no cambia el workflow.
- Los avisos y notas salen como anotaciones y en el resumen de la ejecución.
- Una sola ejecución entera a la vez por rama (`concurrency` del workflow): un build más antiguo no puede desplegar
  después. La que está en marcha no se corta; la que está esperando la cancela otra más nueva (docs.github.com,
  «Control the concurrency of workflows and jobs», consultado el 2026-12-11). Los pull requests van aparte.
- En un pull request que toque el generador, sus tipos (`src/data/`), el esquema, `products.json`, las dependencias o
  `tsconfig*.json` no se publica nada: corre la prueba de humo
  `npm run catalog -- --smoke` contra GitHub real, que falla si algún repo de la lista no se pudo leer (no por un
  manifiesto ausente o mal hecho).
- Para que publique hace falta activar una vez Pages en el repo, con «GitHub Actions» como origen.
- GitHub desactiva el cron de un repo público tras 60 días sin actividad (docs.github.com, «Events that trigger
  workflows», consultado el 2026-12-11).

## SEO y vistas previas (MK10)

Tras `vite build`, `node src/seo/cli.ts` lee `dist/index.html` y `dist/catalog.json` y escribe, en es, gl y en, la
portada y `<id>/index.html` de cada producto (así responden 200), además de `404.html` (con `noindex`), `sitemap.xml`
y `robots.txt`. Cada página lleva su `lang`, título, descripción, canonical, hreflang, Open Graph y un texto estático
que React sustituye al montar. La dirección del sitio es `SITE_URL` (la da Pages en el workflow). Sin catálogo no hay
páginas de producto; con uno mal formado, el build falla. `npm run check` pasa `check_seo.py` sobre el resultado.

## Cliente `gvmarket` (MK12)

Contrato de las decisiones 29-32 y 41; el código va en `src/client/` y comparte `src/data/types.ts`.

- **Órdenes:** `gvmarket list`, `install <id>`, `update [<id>]`, `remove <id>`. `--catalog <archivo o URL https>`
  cambia el catálogo; por defecto, el publicado en Pages. Mensajes en es, gl y en según `LC_ALL`, `LC_MESSAGES` o
  `LANG` (otro idioma: en).
- **El catálogo es dato ajeno:** se valida antes de usarlo (id con el patrón y los reservados del esquema y sin
  repetidos, textos sin caracteres de control, URLs https, nombre de asset sin `/` ni `..`, tamaño entero, sha256 de
  64 hexadecimales). Un catálogo que no se puede leer o no pasa para la orden sin cambiar nada.
- **Descarga:** solo https (también tras redirigir), a un archivo temporal; si el tamaño o la sha256 no coinciden, se
  borra y falla. Sin sha256, avisa y pide confirmación.
- **Confirmación:** solo en una terminal; sin ella la respuesta es no. No hay opción que la salte.
- **Tipo que se usa** de las descargas `linux-x64`: `appimage`; si no hay, `script`. Con otro tipo solo se enseñan las
  instrucciones y la URL de la release.
- **AppImage:** `~/Desktop/galivelop-apps/<id>.AppImage` (decisión 41), ejecutable; acceso `gvmarket-<id>.desktop` en
  `~/.local/share/applications` e icono en `~/.local/share/gvmarket/icons/` (sin icono, se instala igual). Un archivo
  de ese nombre que `gvmarket` no instaló no se sobrescribe. Una descarga fallida deja la versión anterior.
- **Instalado en `~/Applications`:** `update` (todo o un id) mueve a la carpeta nueva lo que el registro tiene como
  `appimage`, también si está al día o ya no está en el catálogo, reescribe el `Exec` del acceso (conserva nombre e
  icono) y lo dice. El archivo antiguo se borra al final: un fallo deja la instalación anterior funcionando, y una
  segunda pasada no hace nada. Un archivo ajeno en el destino no se toca (error y quedan los dos). `install` sobre una
  instalación antigua deja una sola copia y `remove` borra también la antigua. La carpeta `~/Applications` no se borra.
  Sin acceso de menú y con un archivo distinto en cada carpeta no se sabe cuál es de `gvmarket`: no se toca ninguno
  y se dicen las dos rutas.
- **Script:** con asset, se descarga y se comprueba, se enseña dónde está y se ejecuta (por su shebang; sin él, con
  `bash`) solo si se confirma; sin asset, se enseñan las instrucciones. Se registra si termina con 0.
- **Registro:** `~/.local/share/gvmarket/installed.json` (`XDG_DATA_HOME` manda si está). `remove` borra solo las
  rutas que se calculan del id, nunca una leída del registro; un producto de tipo `script` no se puede quitar.
- **Actualizar:** hay actualización cuando el tag del catálogo difiere del instalado.
- **Ejecutable:** `npm run client:build` deja en `dist-client/gvmarket` un ejecutable de Linux x86_64 sin Node
  (Node SEA).

## App de escritorio (MK15)

Decisión 42. Workspace Rust en `desktop/`, con la estructura de `galivelop-terminal/installer`: `Cargo.toml` de
workspace (edición 2024, `rust-version` 1.100), `rust-toolchain.toml` 1.100.1 con rustfmt y clippy, `cargo.sh` (carga
`~/.cargo/env`; sin `cargo`, falla con un mensaje), `about.toml` + `about.hbs` (licencias de crates con cargo-about
0.9.3), y dos crates:

- **`nucleo`** (`gvmk-nucleo`, sin UI): catálogo, descarga, registro, rutas, mensajes e instalación, con las reglas de
  «Cliente `gvmarket`» de arriba y de `src/client/`. Los procesos (`apt`, `pkexec`, `dpkg-deb`, PowerShell, el
  instalador NSIS) pasan por un trait `Ejecutor` con un doble en los tests. HTTP con `ureq` (rustls, bloqueante:
  encaja con `blocking::unblock` de la app y no trae otro runtime) y `sha2`.
- **`app`** (`gvmk`, binario `galivelop-marketplace`): Freya `=0.5.4`, `Entorno` inyectado por contexto y `Ocupado`
  para las órdenes en curso, como en la terminal. Icono de ventana incrustado y `app_id` igual al nombre del `.desktop`.

**Compatibilidad con la CLI:** la app y `gvmarket` usan los mismos `installed.json`, lock, rutas, nombres de `.desktop`
e iconos; lo que instala una lo ve y lo quita la otra. Para que no deriven, los casos de las reglas puras viven en
`fixtures/client/` (JSON de entrada y resultado esperado) y los prueban los dos núcleos.

**Diferencias con la CLI:** la confirmación es un diálogo de la ventana, no `[y/N]`; un deb se eleva solo con `pkexec`
(sin terminal no hay `sudo`); idioma por `sys-locale` con las mismas reglas que `LC_*` (es, gl; si no, en).

**Decisiones de la persona (Q-39 a Q-41, 2026-12-22):** la app instala AppImage, deb (con `pkexec`) y NSIS; de un
producto de tipo `script` solo enseña sus instrucciones y la orden `gvmarket install <id>`. Comparte registro, lock,
rutas y accesos de menú con `gvmarket`, y los dos núcleos se prueban contra `fixtures/client/`. Sus paquetes van a la
release de cada versión del marketplace, junto a `gvmarket.exe`.

**Contrato de la instalación (paso 4):**

- `ejecutor` define el trait `Ejecutor` (`ejecutar`, `capturar`, `existe`) y su doble; `ejecutor_sistema` es el real.
  `appimage` y `windows` son ports de `install.ts` y `windows.ts`; `ordenes`, de `commands.ts`.
- Las órdenes son funciones bloqueantes con un `Contexto` inyectado (entorno, casa, plataforma, `Transporte`, `Ejecutor`,
  `Interfaz`, `cancelar`). La `Interfaz` contesta las preguntas (`Pregunta`, un enum con los datos que se enseñan), y
  recibe los avisos y el progreso. No hay texto para una terminal: cada orden devuelve un resultado tipado, y los
  fallos llevan una `Clave` de `mensajes` con sus valores, que la UI traduce.
- **apt sin terminal:** `apt` no puede preguntar, así que se corre `pkexec apt-get install -y <archivo>` y `pkexec apt-get
  remove -y <paquete>`. Como `-y` se salta la pregunta de apt, antes se simula sin privilegios (`apt-get -s`) y el
  diálogo enseña qué otros paquetes se instalan y se quitan (líneas `Inst` y `Remv`); si la simulación falla, no se
  sigue. La CLI no cambia: allí pregunta apt. (Confirmado por la persona el 2026-12-22.) `apt-get`, `pkexec`, `dpkg-deb`
  y `dpkg-query` se arrancan por su ruta en `/usr/bin`, para que uno puesto en el `PATH` de la persona no corra como root.
- **Deb quitado fuera de la app:** antes de simular, `quitar` pregunta a `dpkg-query`; si dice con certeza que el paquete
  no está (código 1 sin salida, o `not-installed`), solo borra la entrada, sin preguntar ni elevar, y vale también sin
  `pkexec`; si otro proceso la cambió entretanto, `RegistryChanged`. En la duda (`config-files`, otro código, no arranca, sin `apt-get`), sigue el camino de siempre.
- **NSIS quitado fuera de la app:** `quitar` solo da la clave por ausente si PowerShell lista las tres carpetas de
  desinstalación y no la ve (código 3 y el texto `no key`, en las tres). Entonces pregunta (`OlvidarNsis`) y, con un sí,
  borra solo la entrada, si sigue siendo la misma. Con una clave que no se pudo leer o cuya orden no se puede correr,
  `CannotRemoveNsis`, sin ofrecer olvidar. `gvmarket` hace lo mismo; sin terminal, la respuesta es no.
- **Tipo cambiado:** instalar o actualizar sobre algo registrado con otro tipo se rechaza (`TypeChanged`): hay que quitarlo
  antes, o quedaría en el sistema sin rastro. Solo sobre un `script`, que no se puede quitar, `install` pregunta.
- Un producto `script` no se descarga ni se ejecuta: el resultado lleva sus instrucciones y la orden
  `gvmarket install <id>`. Uno instalado con `gvmarket` se lista, pero la app no lo actualiza ni lo quita.

**Pasos** (cada uno con su commit y el check en verde; revisión de bloque tras los pasos 2, 4 y 6):

1. **Esqueleto:** workspace, ventana vacía con el icono, iconos PNG/ICO generados de `public/brand/gvmk.svg` por un
   script, `cargo.sh fmt --check`, `clippy -D warnings` y `test` en el `check` de `.claude/gw.json`, y Rust con las
   bibliotecas `-dev` de Freya en `ciInstall` y `check.yml`.
2. **Núcleo puro:** validación del catálogo y `chooseDownload`, registro (parse, `withEntry`, `withoutEntry`), rutas,
   mensajes (los tres diccionarios), `.desktop` y `Exec`, `typeChanged`; `fixtures/client/` y los tests TS que los leen.
3. **Núcleo con efectos:** HTTPS (redirecciones a mano, máx. 5, siempre https, `User-Agent`, 30 s), descarga a
   temporal 0600 con tamaño y sha256, escritura atómica del registro y el lock compatible con el de TS.
4. **Instalación:** AppImage (copia de seguridad, `commit`/`undo`, menú, icono, migración desde `~/Applications`),
   deb (`dpkg-deb`, `pkexec apt install`/`remove`), NSIS en Windows (`/S`, `RunAs`, desinstalación por
   `UninstallString`), tipo cambiado. Las órdenes `list`, `install`, `update`, `remove` del núcleo devuelven un
   resultado que la UI pinta.
5. **UI:** lista del catálogo con lo instalado y las actualizaciones, detalle, instalar/actualizar/quitar, diálogos
   de confirmación (sin sha256, deb, tipo cambiado), progreso y errores, marca del Portal (tokens, fuentes, logo);
   tests con `freya-testing` y uno de ventana real con icono.
6. **Paquetes:** `[package.metadata.packager]` (AppImage, deb, NSIS `currentUser`), `build.rs` con el icono del
   `.exe`, workflow de paquetes (Linux en ubuntu-22.04, Windows, `SHA256SUMS`) que sube a la release, como
   `client-windows.yml`.
7. **Catálogo:** manifiesto del propio marketplace para que la app salga en el catálogo e instale en
   `~/Desktop/galivelop-apps/` con el monograma (`P-8xgbng`).

## Tareas

Las tareas y versiones hasta la `1.0.0` (fin de la beta) están en `docs/roadmap.md`.
