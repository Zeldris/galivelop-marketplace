# Pendiente

Lo que queda abierto; la bitácora solo apunta aquí. Se añade y se quita en este archivo.

## Pendiente

- (revisión MK2) `.gitignore`: `node_modules/` no ignora el enlace que `worktreeLinks` crea en los worktrees; quitar la barra.
- (revisión MK2) `.claude/gw.json`: `languages.ui` es es, en y la decisión 13 pide es, gl, en; falta `gl`.
- (revisión MK3) `schema/examples/galivelop-image-generator.json:18` y `schema/examples/galivelop-workflow.json:18`: requisitos y órdenes sin fecha ni fuente.
- (MK8) galivelop-voice-generator no tiene licencia, y `license` es obligatoria en el manifiesto (pedida en `P-r3rscf`).
- (MK8) Instalador-WMF-Tarkor no tiene releases (pedida en `P-zm2rhx`).
- (MK8) galivelop-shared-dealer v0.1.0 no publica `SHA256SUMS` (pedido en `P-wffbca`).
- (revisión MK4) `src/generator/release.ts` (`parseChecksums`): una línea `<hash>  ./archivo` se guarda con el `./` y la descarga sale sin sha256 y sin aviso.
- (revisión MK4) `src/generator/github.ts`: la versión de la API (`2022-11-28`) y el límite `per_page` 100 van sin fecha ni fuente.
- (revisión MK4) Los tags `-preview`, `-pre.1` o `-dev` sin la marca prerelease de GitHub cuentan como estables; la decisión 21 solo nombra a, b y rc.
- (revisión MK5) `src/styles/brand-rules.test.ts:128,139`: solo mira la primera declaración de cada línea; recorrerlas con `matchAll`.
- (revisión MK5) `src/styles/brand-rules.test.ts:92`: un selector `#add` cuenta como color y `color: red` pasa; buscar solo en valores, con los nombrados.
- (revisión MK5) `src/brand/check.ts:24`: el aviso debe pedir `git fetch` en el Portal antes de `brand:sync`, que copia su `origin/main` local.
- (MK6) Sin probar en un navegador: clic, atrás y adelante, cambio de idioma, teclado y anchos de menos de 500 px. Lo comprueba la persona, en local o cuando Pages publique.
- (revisión MK6) `src/components/Header.tsx`: la explicación de «Beta» solo está en `title`; no llega con teclado ni táctil.
- (revisión MK6) Los `href` y `src` del catálogo no se filtran por esquema; hoy el generador solo da https.
- (MK7) El cron diario de `pages.yml` no está probado: mirar que haya corrido (el despliegue a mano funciona desde 2026-12-11).
- (revisión MK7) `src/generator/generate.ts`: la prueba de humo cuenta como «no se pudo leer de GitHub» cualquier excepción que no sea `ProductError`, también un fallo del generador.
- (revisión MK7) En el CI un repo privado de otro repositorio responde 404 y hace fallar la prueba de humo; el caso «private repository» de `run.test.ts` no refleja eso.
- (MK8) El `$id` del esquema apunta a `main`, donde no está hasta publicar la 0.1.0; las Peticiones citan el commit `d71f8d9`.
- (revisión MK10) `src/App.tsx`: si `catalog.json` no carga, `document.title` no se actualiza al navegar ni al cambiar de idioma.
- (revisión MK10) `src/seo/pages.ts`: `DEFAULT_SITE` repite la ruta del `base` de `vite.config.ts`; con `BASE_PATH=/` sin `SITE_URL`, canonical y sitemap apuntan a la dirección de Pages.
- (revisión MK10) `src/seo/title.ts` y `pages.ts`: los límites 60, 50 y 160 de título y descripción van sin fecha ni fuente.
- (MK11) `docs/authors-guide.md`: la orden de PowerShell para `SHA256SUMS` no se ha ejecutado (no hay `pwsh`); la comprueba la persona en un Windows; no bloquea la 0.2.0 (Q-32).
- (MK13) Pendiente de otra máquina: instalar y quitar un `.deb` de verdad con `apt` y `pkexec`/`sudo` en Debian o Ubuntu (la Steam Deck usa `pacman`: allí solo se prueba que enseña las instrucciones); mirar si apt avisa al leer un archivo de `$HOME` con el usuario `_apt`.
- (MK13) `src/client/commands.ts` (`removeDeb`): la revalidación del nombre de paquete es redundante con la de `readRegistry`.
- (MK14) Pendiente de una máquina Windows x64: construir `gvmarket.exe` (`npm run client:build`; quizá haya que quitar la firma de `node.exe` antes de `postject`), instalar y quitar un NSIS de verdad, ver que el `UninstallString` sale como se supone (leído con PowerShell) y que el arranque por PowerShell con `-Verb RunAs` pide permiso a Windows; cancelar el UAC (debe salir con error, sin tocar el registro de gvmarket) y quitar un producto con un perfil de ruta no ASCII (`C:\Users\José`).
- (MK14) Un desinstalador NSIS suele copiarse a una carpeta temporal y salir antes de terminar: `gvmarket remove` da por quitado el producto cuando el desinstalador sale con 0, aunque siga trabajando.
- (revisión MK14) `src/client/windows.ts` (`readValueScript`): en Constrained Language Mode (AppLocker, WDAC) la línea que fija la salida en UTF-8 está bloqueada, PowerShell sale con 1 y `gvmarket remove` responde que no puede quitar un NSIS instalado. Sin comprobar en una máquina real; un código de salida propio para «no hay valor» lo distinguiría.
- (MK14) Falta un trabajo de CI en `windows-latest` que construya `gvmarket.exe` (un workflow aparte: `check.yml` es del flujo) y que la release lo publique.
- (revisión MK24) `src/client/install.ts`: los motivos de error del cliente (entre ellos «not moving …» del acceso de menú ajeno) salen solo en inglés.
- (revisión MK24) `src/client/install.ts` (`sameContent`): lee los dos AppImage enteros en memoria; comparar por bloques. Un enlace simbólico de la carpeta nueva a `~/Applications` deja allí una copia vieja tras actualizar.
- MK25 (revisión de bloque): `changed()` en `src/client/commands.ts` dice `debUpdateToolsMissing` aunque el catálogo ya no ofrezca el deb y solo dé un script (es un cambio de tipo real); llamar a `chooseDownload` con `debTools: true` para distinguirlo. `src/client/windows.ts:81`: la regex deja pasar U+0085, U+2028 y U+2029; probar en Windows.
- MK15 (paso 2a): `https()` en `src/client/catalog.ts` acepta `https:example.test` y `https:/x` y devuelve el texto sin normalizar; en la página, el navegador lo resolvería como ruta relativa. Rust hace lo mismo, con casos en `fixtures/client/catalog.json`; se cambian los dos a la vez.
- MK15 (revisión del paso 2a): `url` 2.5.9 y `new URL` no coinciden en algunos hosts IDN (`https://xn--ab-`, `https://1א.test`, U+FFA0): la app rechazaría entero un catálogo que la CLI acepta. Una regla común sobre el host, en los dos lados y en el generador, lo cerraría.
- MK15 (paso 2b): `execArgument` (`src/client/install.ts`, y su copia en Rust) no escapa los saltos de línea: una carpeta personal con `\n` partiría la línea `Exec=` del `.desktop`.
- MK15 (paso 3): sin probar en Windows el lock (`PermissionDenied` al crear sobre uno que se borra), el `rename` sobre un `installed.json` abierto, el error al leer una carpeta y la descarga. Lo comprueba quien tenga una máquina Windows x64, o un CI en `windows-latest`.
- MK15 (revisión del paso 3): en Windows, `tomar_lock` (`archivo_registro.rs`) toma todo `PermissionDenied` por lock ocupado: en una carpeta sin permiso espera 5 s y pide borrar un lock que no existe.
- MK15 (revisión del paso 3): tres tests de permisos de `archivo_registro.rs` salen en verde sin comprobar nada si corren como root. Ningún test hace TLS de verdad (la prueba real contra Pages y GitHub se hizo a mano el 2026-12-22).
- MK15 (paso 3): `takeOverStale` (`src/client/registry.ts`): si un lock caducado no se puede renombrar (carpeta sin escritura), `withRegistryLock` entra en un bucle sin fin y sin espera; Rust lo cuenta como ocupado.
- MK15 (revisión del paso 3): al devolver un lock reciente apartado por error (`takeOverStale` y `tomar_caducado`), el `rename` puede pisar el de un tercer proceso; hacen falta un lock caducado y tres procesos a la vez. Se cambia en los dos lados.
- MK15 (revisión del paso 3), para el paso 5: al cerrar la ventana a media descarga hay que marcar `cancelar` y esperar, o queda el `.part`. En `carga.rs`, un pánico del hilo sale como «timeout».
- MK15 (revisión del paso 4): al mudar una AppImage desde `~/Applications` (`migrateAppImage` y `migrar_appimage`), un `.desktop` que no es UTF-8 se reescribe con U+FFFD en lo que no lo es. Se cambia la línea `Exec` sobre bytes, en los dos lados.
- MK15 (paso 4): `appimage.rs` y `disco.rs` no se han compilado para Windows, y sus tests son solo de Unix.
- MK15 (paso 4), sin probar en Windows: el 740 y el diálogo UAC (aceptado y rechazado), que no salga consola y PowerShell escriba en UTF-8 con `CREATE_NO_WINDOW`, un `UninstallString` con tildes, y un NSIS `/S` con su desinstalador. En Linux, lanzar un programa desde una AppImage de verdad. El núcleo no compila aquí para `x86_64-pc-windows-gnu` (`aws-lc-sys` pide mingw).
- MK15 (revisión del paso 4): `es_ejecutable` (`ejecutor_sistema.rs`) mira los bits, no si este usuario puede ejecutar el archivo: con un `pkexec` de otro grupo la app ofrecería el deb y fallaría después.
- MK15 (revisión del paso 4): un UAC rechazado da el código 1, igual que un instalador que falla (`args_elevados` y `elevatedArgs`); un código propio dejaría decirlo. Se cambia en los dos lados.
- MK15 (revisión del paso 4): con el diálogo UAC abierto, otro proceso del mismo usuario puede cambiar el `.exe` ya verificado; lo cerraría mantenerlo abierto sin compartir escritura. En los dos lados.
- MK15 (hallado al portar `commands.ts`), fallos de `gvmarket`: `install` no mira el tipo registrado (una AppImage sobre un deb borra su entrada y el paquete queda sin rastro) ni si el deb es de otro paquete; coloca la AppImage fuera del lock; si falla `undo()`, no dice dónde queda la copia de seguridad. La app ya no los tiene.
- MK15 (revisión del paso 4): lo registrado como `script` no lo quitan ni la app ni `gvmarket` (`cannotRemoveScript`); si pasa a otro tipo, `gvmarket update` pide quitarlo y no hay cómo. Falta una forma de olvidar la entrada.
