//! Instalar y quitar un programa de Windows con su instalador NSIS: port de `installNsis` y `removeNsis` de
//! `src/client/commands.ts` (decisiones 37 a 39).

use std::fs;
use std::path::Path;

use super::{
    Contexto, Corte, Fallo, Instalado, Pedido, Pregunta, con_registro, escribir, registrar,
};
use crate::archivo_registro::{con_lock_registro, leer_registro};
use crate::catalogo::es_id_valido;
use crate::descarga::{Temporal, sha256_archivo};
use crate::disco::{crear_carpeta, fallo_disco};
use crate::mensajes::Clave;
use crate::registro::{Entrada, TipoRegistro, buscar_entrada, sin_entrada};
use crate::rutas::Rutas;
use crate::windows::{Busqueda, analizar_desinstalacion, cadena_desinstalacion, correr_instalador};

/// Corre el instalador de `pedido.archivo` en silencio (`/S`) y lo registra. Lo llama `ordenes` con la descarga ya
/// comprobada y sin el lock.
pub(super) fn instalar(ctx: &Contexto, rutas: &Rutas, pedido: &Pedido) -> Result<Instalado, Corte> {
    let (producto, activo) = (pedido.producto, pedido.activo);
    let id = producto.id.as_str();
    if !es_id_valido(id) {
        return Err(format!("'{id}': not a valid product id").into());
    }
    // Windows solo arranca un `.exe`; el nombre sale solo del id.
    let programa = Path::new(&rutas.datos)
        .join("installers")
        .join(format!("{id}.exe"));
    crear_carpeta(&programa)?;
    fs::rename(pedido.archivo, &programa).map_err(|e| fallo_disco("rename", pedido.archivo, &e))?;
    let _temporal = Temporal {
        ruta: &programa,
        conservar: false,
    };

    // Mientras se pregunta, otros procesos de la persona pueden escribir el archivo: tiene que ser siempre el que
    // se descargó.
    let sin_cambios = || Ok(sha256_archivo(&programa)? == pedido.sha256);
    let cambiado = || Corte::from(Fallo::nuevo(Clave::NsisChanged, &[("id", id)]));
    if !sin_cambios()? {
        return Err(cambiado());
    }
    ctx.preguntar(Pregunta::InstalarNsis {
        id: id.into(),
        archivo: activo.name.clone(),
        sha256: activo.sha256.clone(),
        tamano: activo.size,
    })?;
    con_registro(rutas, |registro| {
        Ok(pedido.comprobar_registro(registro, TipoRegistro::Nsis, None)?)
    })?;
    if !sin_cambios()? {
        return Err(cambiado());
    }
    // Se pudo cancelar mientras se esperaba el lock o se leía el archivo.
    ctx.seguir()?;
    let codigo = correr_instalador(
        &programa.to_string_lossy(),
        &["/S".to_owned()],
        ctx.ejecutor,
        ctx.entorno,
        Some(&sin_cambios),
    )
    .map_err(|motivo| Fallo::from(motivo).con_instrucciones(pedido.instrucciones))?;
    if codigo != 0 {
        return Err(
            Fallo::nuevo(Clave::NsisFailed, &[("code", &codigo.to_string())])
                .con_instrucciones(pedido.instrucciones)
                .into(),
        );
    }
    // Ya está instalado: se apunta aunque se haya cancelado entretanto.
    let entrada = ctx.entrada(producto, TipoRegistro::Nsis, None);
    registrar(rutas, entrada, pedido.previa).map_err(|motivo| {
        Fallo::nuevo(Clave::NsisNotRegistered, &[("id", id), ("reason", &motivo)])
    })?;
    Ok(Instalado::Nsis {
        version: producto.version.clone(),
    })
}

/// Corre el desinstalador que `entrada` dejó en el registro de Windows y la borra del nuestro. Se llama sin el lock.
/// Un desinstalador NSIS puede seguir en una copia suya y salir antes de acabar: desde aquí no se nota. Si Windows no
/// tiene su clave, ofrece olvidar la entrada.
pub(super) fn quitar(ctx: &Contexto, rutas: &Rutas, entrada: &Entrada) -> Result<(), Corte> {
    let id = entrada.id.as_str();
    let orden = match cadena_desinstalacion(id, ctx.ejecutor, ctx.entorno)? {
        Busqueda::SinClave => return olvidar(ctx, rutas, entrada),
        Busqueda::Hallada(valor) => analizar_desinstalacion(&valor),
        Busqueda::Desconocida => None,
    }
    .ok_or_else(|| Fallo::nuevo(Clave::CannotRemoveNsis, &[("id", id)]))?;
    // También mira si se canceló: es lo último antes de correrlo.
    ctx.preguntar(Pregunta::QuitarNsis { id: id.into() })?;
    let codigo = correr_instalador(&orden.archivo, &orden.args, ctx.ejecutor, ctx.entorno, None)?;
    if codigo != 0 {
        return Err(Fallo::nuevo(Clave::RemoveFailed, &[("code", &codigo.to_string())]).into());
    }
    let archivo = Path::new(&rutas.registro);
    con_lock_registro(archivo, || {
        let registro = leer_registro(archivo)?;
        // Otro proceso pudo quitarla o instalar el id de otra forma: eso no es lo que se ha desinstalado.
        if buscar_entrada(&registro, id).is_some_and(|e| e.tipo == TipoRegistro::Nsis) {
            escribir(rutas, &sin_entrada(&registro, id))?;
        }
        Ok(())
    })
    .map_err(|motivo| {
        Fallo::nuevo(
            Clave::RemovedNotUnregistered,
            &[("id", id), ("reason", &motivo)],
        )
        .into()
    })
}

/// Tras un sí, borra solo `entrada`, si sigue siendo la misma.
fn olvidar(ctx: &Contexto, rutas: &Rutas, entrada: &Entrada) -> Result<(), Corte> {
    let id = entrada.id.as_str();
    ctx.preguntar(Pregunta::OlvidarNsis { id: id.into() })?;
    con_registro(rutas, |registro| {
        // Se pudo cancelar mientras se esperaba el lock.
        ctx.seguir()?;
        match buscar_entrada(registro, id) {
            None => Ok(()),
            // Entera: el mismo producto, reinstalado entretanto por otro proceso, tiene otra fecha.
            Some(hay) if hay == entrada => Ok(escribir(rutas, &sin_entrada(registro, id))?),
            Some(_) => Err(Fallo::nuevo(Clave::RegistryChanged, &[("id", id)]).into()),
        }
    })
}

// Los casos, uno por test:
// - instalar: se mueve a `.exe`, se pregunta con los datos del catálogo, corre con `/S`, sin el lock y se registra;
//   actualizar cambia la entrada; un no, y cancelar en la pregunta o esperando el lock, no corren nada; el archivo
//   distinto antes de preguntar, durante la pregunta, esperando el lock o antes de elevar (con y sin sha256 publicada)
//   no se corre; el registro cambiado entretanto para antes de correr; un código distinto de cero y un arranque fallido
//   no registran y dan las instrucciones; un id malo no mueve nada; cancelar con el instalador en marcha registra igual;
//   si no se puede registrar, se dice; el `.exe` nunca queda.
// - quitar: corre la orden del registro de Windows sin el lock y borra la entrada; si no se pudo leer, con una que no se
//   puede analizar, con un no, cancelando o si el desinstalador falla, la entrada sigue; lo que otro proceso apuntó o quitó
//   entretanto se respeta; si no se puede escribir, se dice que ya está desinstalado.
// - olvidar, sin clave en Windows: con un sí borra solo esa entrada, sin correr nada; con un no, cancelando en la consulta,
//   en la pregunta o esperando el lock, o si la entrada cambió entretanto, no toca nada.
#[cfg(all(test, unix))]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::sync::atomic::Ordering;
    use std::thread;
    use std::time::Duration;

    use serde_json::{Value, json};

    use super::super::doble::{self, Banco, InterfazDoble, activo, producto};
    use super::super::instalar_producto;
    use super::*;
    use crate::catalogo::Plataforma;
    use crate::ejecutor::FalloArranque;
    use crate::ejecutor::doble::EjecutorDoble;
    use crate::https::dobles::Carpeta;

    const URL: &str = "https://x.test/Setup.exe";
    const DESINSTALADOR: &str = "C:\\Users\\x\\demo\\Uninstall demo.exe";

    type Salida = Result<(i32, String), FalloArranque>;

    fn publicado() -> Value {
        activo("Setup.exe", URL, b"bits")
    }

    fn sin_sha256() -> Value {
        let mut asset = publicado();
        asset.as_object_mut().unwrap().remove("sha256");
        asset
    }

    /// `demo` v2.0.0 en el catálogo para Windows, con las rutas de Linux.
    fn banco(asset: Value) -> Banco {
        let mut banco = Banco::nuevo();
        banco.plataforma = Plataforma::WindowsX64;
        let descarga = json!([{ "type": "nsis", "asset": asset, "instructions": doble::instrucciones("a mano") }]);
        banco.catalogar(&[producto("demo", "v2.0.0", "windows-x64", descarga)]);
        banco
    }

    /// Llama a `instalar` con `contenido` en el archivo de la descarga, que al llegar tenía `bits`. Comprueba siempre
    /// que no queda ni él ni el `.exe`.
    fn poner(
        banco: &Banco,
        contenido: &[u8],
        previa: Option<&Entrada>,
        actualizando: bool,
    ) -> Result<Instalado, Corte> {
        let sale = directo(banco, "demo", contenido, previa, actualizando);
        assert!(!parte(banco).exists());
        assert!(!Path::new(&programa(banco)).exists());
        sale
    }

    /// El archivo de la descarga.
    fn parte(banco: &Banco) -> PathBuf {
        Path::new(&banco.rutas.datos).join("descarga.part")
    }

    /// Como `poner`, con el id `id` y sin comprobar nada.
    fn directo(
        banco: &Banco,
        id: &str,
        contenido: &[u8],
        previa: Option<&Entrada>,
        actualizando: bool,
    ) -> Result<Instalado, Corte> {
        let ctx = banco.contexto();
        let mut producto = ctx.cargar().unwrap().products.remove(0);
        producto.id = id.into();
        let descarga = &producto.platforms[&banco.plataforma][0];
        let archivo = parte(banco);
        crear_carpeta(&archivo).unwrap();
        fs::write(&archivo, contenido).unwrap();
        let descargado = publicado();
        let pedido = Pedido {
            producto: &producto,
            activo: descarga.asset.as_ref().unwrap(),
            instrucciones: descarga.instructions.as_ref(),
            archivo: &archivo,
            sha256: descargado["sha256"].as_str().unwrap(),
            previa,
            actualizando,
        };
        instalar(&ctx, &banco.rutas, &pedido)
    }

    fn programa(banco: &Banco) -> String {
        format!("{}/installers/demo.exe", banco.rutas.datos)
    }

    fn corre(
        responde: impl Fn(&str, &[String]) -> Salida + Send + Sync + 'static,
    ) -> EjecutorDoble {
        EjecutorDoble::con(&[], responde)
    }

    fn llamadas(banco: &Banco) -> Vec<Vec<String>> {
        banco.ejecutor.llamadas.lock().unwrap().clone()
    }

    /// Las llamadas que no son la consulta del registro de Windows.
    fn desinstaladores(banco: &Banco) -> Vec<Vec<String>> {
        let mut todas = llamadas(banco);
        todas.retain(|llamada| !llamada[0].ends_with("powershell.exe"));
        todas
    }

    fn fallo<T: std::fmt::Debug>(sale: Result<T, Corte>) -> Fallo {
        match sale {
            Err(Corte::Fallo(fallo)) => fallo,
            otro => panic!("{otro:?}"),
        }
    }

    fn registrados(banco: &Banco) -> Vec<(TipoRegistro, String)> {
        let registro = banco.registro();
        registro
            .productos
            .iter()
            .map(|e| (e.tipo, e.tag.clone()))
            .collect()
    }

    fn entrada(tipo: TipoRegistro, tag: &str) -> Entrada {
        Entrada::nueva("demo", tipo, "9", tag, "x", None)
    }

    fn no_arranca(pide_elevacion: bool, motivo: &str) -> Salida {
        Err(FalloArranque {
            pide_elevacion,
            motivo: motivo.into(),
        })
    }

    /// Deja `installed.json` ilegible.
    fn estropear(rutas: &Rutas) {
        fs::create_dir_all(&rutas.datos).unwrap();
        fs::write(&rutas.registro, "{").unwrap();
    }

    #[test]
    fn instala_en_silencio_sin_el_lock_y_lo_registra() {
        for asset in [publicado(), sin_sha256()] {
            let mut banco = banco(asset.clone());
            let lock = format!("{}.lock", banco.rutas.registro);
            banco.ejecutor = corre(move |programa, _| {
                assert!(!Path::new(&lock).exists(), "corre con el lock tomado");
                assert_eq!(fs::read(programa).unwrap(), b"bits");
                Ok((0, String::new()))
            });
            assert_eq!(
                poner(&banco, b"bits", None, false),
                Ok(Instalado::Nsis {
                    version: "2.0.0".into()
                })
            );
            assert_eq!(
                *banco.interfaz.preguntas.borrow(),
                [Pregunta::InstalarNsis {
                    id: "demo".into(),
                    archivo: "Setup.exe".into(),
                    sha256: asset["sha256"].as_str().map(Into::into),
                    tamano: 4,
                }]
            );
            assert_eq!(llamadas(&banco), [[programa(&banco), "/S".into()]]);
            let hay = banco.registro().productos.remove(0);
            assert_eq!(
                (
                    hay.id.as_str(),
                    hay.version.as_str(),
                    hay.instalado_el.as_str()
                ),
                ("demo", "2.0.0", "2025-12-11T10:00:00.123Z")
            );
            assert_eq!(registrados(&banco), [(TipoRegistro::Nsis, "v2.0.0".into())]);
        }
    }

    #[test]
    fn llega_desde_la_descarga_y_no_deja_temporales() {
        let mut banco = banco(publicado());
        banco.servir(&[(URL, b"bits")]);
        let ctx = banco.contexto();
        let catalogo = ctx.cargar().unwrap();
        let sale = instalar_producto(&ctx, &banco.rutas, &catalogo.products[0], None, false);
        assert!(sale.is_ok(), "{sale:?}");
        assert_eq!(registrados(&banco), [(TipoRegistro::Nsis, "v2.0.0".into())]);
        assert_eq!(banco.temporales(), 0);
        assert!(!Path::new(&programa(&banco)).exists());
    }

    #[test]
    fn actualizar_corre_el_nuevo_y_cambia_la_entrada() {
        let banco = banco(publicado());
        banco.registrar("demo", TipoRegistro::Nsis, "v1.0.0", None);
        let previa = banco.registro().productos.remove(0);
        assert!(poner(&banco, b"bits", Some(&previa), true).is_ok());
        assert_eq!(llamadas(&banco).len(), 1);
        assert_eq!(registrados(&banco), [(TipoRegistro::Nsis, "v2.0.0".into())]);
    }

    #[test]
    fn sustituye_el_ejecutable_que_dejo_una_orden_cortada() {
        let mut banco = banco(publicado());
        crear_carpeta(Path::new(&programa(&banco))).unwrap();
        fs::write(programa(&banco), "viejo").unwrap();
        banco.ejecutor = corre(|programa, _| {
            assert_eq!(fs::read(programa).unwrap(), b"bits");
            Ok((0, String::new()))
        });
        assert!(poner(&banco, b"bits", None, false).is_ok());
    }

    #[test]
    fn un_no_no_corre_ni_registra_nada() {
        let mut banco = banco(publicado());
        banco.interfaz = InterfazDoble::con(|_| false);
        assert_eq!(poner(&banco, b"bits", None, false), Err(Corte::Rechazada));
        assert!(llamadas(&banco).is_empty());
        assert!(registrados(&banco).is_empty());
    }

    #[test]
    fn si_no_es_el_descargado_ni_se_pregunta() {
        for asset in [publicado(), sin_sha256()] {
            let banco = banco(asset);
            assert_eq!(
                fallo(poner(&banco, b"otro", None, false)),
                Fallo::nuevo(Clave::NsisChanged, &[("id", "demo")])
            );
            assert!(banco.interfaz.preguntas.borrow().is_empty());
            assert!(llamadas(&banco).is_empty());
        }
    }

    #[test]
    fn un_id_malo_no_mueve_nada() {
        let banco = banco(publicado());
        assert_eq!(
            fallo(directo(&banco, "../x", b"bits", None, false)),
            Fallo::from("'../x': not a valid product id".to_owned())
        );
        assert_eq!(fs::read(parte(&banco)).unwrap(), b"bits");
        assert!(!Path::new(&banco.rutas.datos).join("installers").exists());
        assert!(banco.interfaz.preguntas.borrow().is_empty());
        assert!(llamadas(&banco).is_empty());
    }

    #[test]
    fn si_cambia_durante_la_pregunta_no_se_corre() {
        for asset in [publicado(), sin_sha256()] {
            let mut banco = banco(asset);
            let ruta = programa(&banco);
            banco.interfaz = InterfazDoble::con(move |_| {
                fs::write(&ruta, "malo").unwrap();
                true
            });
            assert_eq!(
                fallo(poner(&banco, b"bits", None, false)).mensaje.clave,
                Clave::NsisChanged
            );
            assert!(llamadas(&banco).is_empty());
            assert!(registrados(&banco).is_empty());
        }
    }

    #[test]
    fn si_cambia_antes_de_elevar_no_se_corre_como_administrador() {
        for asset in [publicado(), sin_sha256()] {
            for cambia in [true, false] {
                let mut banco = banco(asset.clone());
                // Solo se eleva una ruta con unidad: aquí es una carpeta de la actual, que `Carpeta` borra al acabar.
                let nombre = banco.carpeta.0.file_name().unwrap().to_str().unwrap();
                let datos = Carpeta(format!("C:\\{nombre}").into());
                banco.rutas.datos = datos.0.to_str().unwrap().into();
                banco.ejecutor = corre(move |programa, _| {
                    if programa.ends_with("powershell.exe") {
                        return Ok((0, String::new()));
                    }
                    if cambia {
                        fs::write(programa, "malo").unwrap();
                    }
                    no_arranca(true, "740")
                });
                let sale = poner(&banco, b"bits", None, false);
                if cambia {
                    let motivo = fallo(sale).mensaje.valores.remove(0).1;
                    assert!(motivo.contains("changed before running it"), "{motivo}");
                    assert_eq!(llamadas(&banco).len(), 1);
                    assert!(registrados(&banco).is_empty());
                } else {
                    assert!(sale.is_ok(), "{sale:?}");
                    assert_eq!(llamadas(&banco).len(), 2);
                    assert_eq!(registrados(&banco).len(), 1);
                }
            }
        }
    }

    #[test]
    fn si_el_registro_cambia_durante_la_pregunta_no_se_corre() {
        // Otro proceso lo instala de otra forma.
        let mut banco = banco(publicado());
        let rutas = banco.rutas.clone();
        banco.interfaz = InterfazDoble::con(move |_| {
            doble::apuntar(&rutas, entrada(TipoRegistro::AppImage, "v9"));
            true
        });
        assert_eq!(
            fallo(poner(&banco, b"bits", None, false)).mensaje.clave,
            Clave::RegistryChanged
        );
        assert!(llamadas(&banco).is_empty());
        assert_eq!(registrados(&banco), [(TipoRegistro::AppImage, "v9".into())]);

        // Otro proceso quita lo que se actualiza.
        fs::remove_file(&banco.rutas.registro).unwrap();
        banco.interfaz = InterfazDoble::con(|_| true);
        let previa = entrada(TipoRegistro::Nsis, "v1.0.0");
        assert_eq!(
            fallo(poner(&banco, b"bits", Some(&previa), true))
                .mensaje
                .clave,
            Clave::RegistryChanged
        );
        assert!(llamadas(&banco).is_empty());
    }

    #[test]
    fn si_cambia_mientras_se_espera_el_lock_no_se_corre() {
        for asset in [publicado(), sin_sha256()] {
            let mut banco = banco(asset);
            let (ruta, lock) = (programa(&banco), format!("{}.lock", banco.rutas.registro));
            banco.interfaz = InterfazDoble::con(move |_| {
                // Otro proceso tiene el lock; antes de soltarlo, el archivo cambia.
                fs::write(&lock, "otro").unwrap();
                let (ruta, lock) = (ruta.clone(), lock.clone());
                thread::spawn(move || {
                    thread::sleep(Duration::from_millis(200));
                    fs::write(ruta, "malo").unwrap();
                    fs::remove_file(lock).unwrap();
                });
                true
            });
            assert_eq!(
                fallo(poner(&banco, b"bits", None, false)),
                Fallo::nuevo(Clave::NsisChanged, &[("id", "demo")])
            );
            assert!(llamadas(&banco).is_empty());
            assert!(registrados(&banco).is_empty());
        }
    }

    #[test]
    fn cancelar_mientras_se_espera_el_lock_no_corre_nada() {
        let mut banco = banco(publicado());
        let lock = format!("{}.lock", banco.rutas.registro);
        let cancelar = Arc::clone(&banco.cancelar);
        banco.interfaz = InterfazDoble::con(move |_| {
            // Otro proceso tiene el lock; antes de soltarlo, la persona cancela.
            fs::write(&lock, "otro").unwrap();
            let (lock, cancelar) = (lock.clone(), Arc::clone(&cancelar));
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(200));
                cancelar.store(true, Ordering::SeqCst);
                fs::remove_file(lock).unwrap();
            });
            true
        });
        assert_eq!(poner(&banco, b"bits", None, false), Err(Corte::Cancelada));
        assert!(llamadas(&banco).is_empty());
        assert!(registrados(&banco).is_empty());
    }

    #[test]
    fn cancelar_con_el_instalador_en_marcha_lo_registra_igual() {
        let mut banco = banco(publicado());
        let cancelar = Arc::clone(&banco.cancelar);
        banco.ejecutor = corre(move |_, _| {
            cancelar.store(true, Ordering::SeqCst);
            Ok((0, String::new()))
        });
        assert!(poner(&banco, b"bits", None, false).is_ok());
        assert_eq!(registrados(&banco), [(TipoRegistro::Nsis, "v2.0.0".into())]);
    }

    #[test]
    fn un_instalador_que_falla_no_se_registra_y_da_las_instrucciones() {
        let mut banco = banco(publicado());
        banco.ejecutor = corre(|_, _| Ok((5, String::new())));
        let fallo = fallo(poner(&banco, b"bits", None, false));
        assert_eq!(
            fallo.mensaje,
            super::super::Mensaje::nuevo(Clave::NsisFailed, &[("code", "5")])
        );
        assert_eq!(fallo.instrucciones.len(), 1);
        assert!(registrados(&banco).is_empty());
    }

    #[test]
    fn un_instalador_que_no_arranca_dice_por_que_y_da_las_instrucciones() {
        let mut banco = banco(publicado());
        banco.ejecutor = corre(|_, _| no_arranca(false, "ENOENT"));
        let fallo = fallo(poner(&banco, b"bits", None, false));
        assert_eq!(fallo.mensaje, Fallo::from("ENOENT".to_owned()).mensaje);
        assert_eq!(fallo.instrucciones.len(), 1);
        assert!(registrados(&banco).is_empty());
    }

    #[test]
    fn instalado_pero_sin_registrar_se_dice() {
        // Otro proceso lo apunta de otra forma mientras corre el instalador, o el registro deja de poder leerse.
        for roto in [false, true] {
            let mut banco = banco(publicado());
            let rutas = banco.rutas.clone();
            banco.ejecutor = corre(move |_, _| {
                if roto {
                    estropear(&rutas);
                } else {
                    doble::apuntar(&rutas, entrada(TipoRegistro::AppImage, "v9"));
                }
                Ok((0, String::new()))
            });
            let mensaje = fallo(poner(&banco, b"bits", None, false)).mensaje;
            assert_eq!(mensaje.clave, Clave::NsisNotRegistered);
            assert_eq!(mensaje.valores[0], ("id", "demo".into()));
            let motivo = &mensaje.valores[1].1;
            if roto {
                assert_eq!(fs::read(&banco.rutas.registro).unwrap(), b"{");
            } else {
                assert!(motivo.contains("as appimage meanwhile"), "{motivo}");
                assert_eq!(registrados(&banco), [(TipoRegistro::AppImage, "v9".into())]);
            }
        }
    }

    #[test]
    fn sobre_un_script_aceptado_se_registra_como_nsis() {
        let banco = banco(publicado());
        banco.registrar("demo", TipoRegistro::Script, "v1.0.0", None);
        let previa = banco.registro().productos.remove(0);
        assert!(poner(&banco, b"bits", Some(&previa), false).is_ok());
        assert_eq!(registrados(&banco), [(TipoRegistro::Nsis, "v2.0.0".into())]);
    }

    /// `demo` instalado; PowerShell da `cadena` y el desinstalador contesta con `responde`.
    fn instalado(
        cadena: Option<&'static str>,
        responde: impl Fn() -> Salida + Send + Sync + 'static,
    ) -> Banco {
        let mut banco = banco(publicado());
        banco.registrar("demo", TipoRegistro::Nsis, "v1.0.0", None);
        let lock = format!("{}.lock", banco.rutas.registro);
        banco.ejecutor = corre(move |programa, _| {
            assert!(!Path::new(&lock).exists(), "corre con el lock tomado");
            if programa.ends_with("powershell.exe") {
                Ok(cadena.map_or((1, String::new()), |c| (0, c.into())))
            } else {
                responde()
            }
        });
        banco
    }

    const CADENA: Option<&str> = Some("\"C:\\Users\\x\\demo\\Uninstall demo.exe\" /currentuser");

    fn bien() -> Salida {
        Ok((0, String::new()))
    }

    fn retirar(banco: &Banco) -> Result<(), Corte> {
        let entrada = entrada(TipoRegistro::Nsis, "v1.0.0");
        quitar(&banco.contexto(), &banco.rutas, &entrada)
    }

    fn sigue(banco: &Banco) {
        assert_eq!(registrados(banco), [(TipoRegistro::Nsis, "v1.0.0".into())]);
    }

    #[test]
    fn quita_con_el_desinstalador_de_windows_y_olvida_la_entrada() {
        let banco = instalado(CADENA, bien);
        assert_eq!(retirar(&banco), Ok(()));
        assert_eq!(
            *banco.interfaz.preguntas.borrow(),
            [Pregunta::QuitarNsis { id: "demo".into() }]
        );
        assert_eq!(
            desinstaladores(&banco),
            [[DESINSTALADOR, "/currentuser", "/S"]]
        );
        assert!(registrados(&banco).is_empty());
    }

    #[test]
    fn sin_un_desinstalador_que_se_pueda_correr_no_pregunta_y_la_entrada_sigue() {
        // Con `None`, PowerShell sale con 1: no se pudo leer.
        for cadena in [None, Some("cmd /c del /q C:\\x"), Some("unins.exe")] {
            let banco = instalado(cadena, bien);
            assert_eq!(
                fallo(retirar(&banco)),
                Fallo::nuevo(Clave::CannotRemoveNsis, &[("id", "demo")]),
                "{cadena:?}"
            );
            assert!(banco.interfaz.preguntas.borrow().is_empty());
            assert!(desinstaladores(&banco).is_empty());
            sigue(&banco);
        }
    }

    /// `demo` y `otro` instalados, y Windows sin ninguna clave suya.
    fn sin_clave() -> Banco {
        let mut banco = instalado(None, bien);
        banco.registrar("otro", TipoRegistro::Nsis, "v5", None);
        banco.ejecutor = corre(|programa, _| {
            assert!(programa.ends_with("powershell.exe"), "corre {programa}");
            Ok((3, "no key".into()))
        });
        banco
    }

    /// Llama a `quitar` con la entrada que hay, como `ordenes`.
    fn retirar_la_que_hay(banco: &Banco) -> Result<(), Corte> {
        let registro = banco.registro();
        let entrada = buscar_entrada(&registro, "demo").unwrap();
        quitar(&banco.contexto(), &banco.rutas, entrada)
    }

    fn ids(banco: &Banco) -> Vec<String> {
        let registro = banco.registro();
        registro.productos.iter().map(|e| e.id.clone()).collect()
    }

    #[test]
    fn sin_clave_en_windows_pregunta_y_olvida_solo_esa_entrada() {
        let banco = sin_clave();
        assert_eq!(retirar_la_que_hay(&banco), Ok(()));
        assert_eq!(
            *banco.interfaz.preguntas.borrow(),
            [Pregunta::OlvidarNsis { id: "demo".into() }]
        );
        assert_eq!(ids(&banco), ["otro"]);
    }

    #[test]
    fn sin_clave_un_no_no_olvida_nada() {
        let mut banco = sin_clave();
        banco.interfaz = InterfazDoble::con(|_| false);
        assert_eq!(retirar_la_que_hay(&banco), Err(Corte::Rechazada));
        assert_eq!(banco.interfaz.preguntas.borrow().len(), 1);
        assert_eq!(ids(&banco), ["demo", "otro"]);
    }

    #[test]
    fn sin_clave_cancelar_no_olvida_nada() {
        // En la consulta, ya no se pregunta.
        let mut banco = sin_clave();
        let cancelar = Arc::clone(&banco.cancelar);
        banco.ejecutor = corre(move |_, _| {
            cancelar.store(true, Ordering::SeqCst);
            Ok((3, "no key".into()))
        });
        assert_eq!(retirar_la_que_hay(&banco), Err(Corte::Cancelada));
        assert!(banco.interfaz.preguntas.borrow().is_empty());
        assert_eq!(ids(&banco), ["demo", "otro"]);

        // En la pregunta, o mientras otro proceso tiene el lock.
        for con_lock in [false, true] {
            let mut banco = sin_clave();
            let lock = format!("{}.lock", banco.rutas.registro);
            let cancelar = Arc::clone(&banco.cancelar);
            banco.interfaz = InterfazDoble::con(move |_| {
                if !con_lock {
                    cancelar.store(true, Ordering::SeqCst);
                    return true;
                }
                fs::write(&lock, "otro").unwrap();
                let (lock, cancelar) = (lock.clone(), Arc::clone(&cancelar));
                thread::spawn(move || {
                    thread::sleep(Duration::from_millis(200));
                    cancelar.store(true, Ordering::SeqCst);
                    fs::remove_file(lock).unwrap();
                });
                true
            });
            assert_eq!(retirar_la_que_hay(&banco), Err(Corte::Cancelada));
            assert_eq!(ids(&banco), ["demo", "otro"], "{con_lock}");
        }
    }

    #[test]
    fn sin_clave_no_olvida_la_entrada_que_cambio_durante_la_pregunta() {
        // El último es el mismo producto, reinstalado.
        for (tipo, tag) in [
            (TipoRegistro::AppImage, "v9"),
            (TipoRegistro::Nsis, "v9"),
            (TipoRegistro::Nsis, "v1.0.0"),
        ] {
            let mut banco = sin_clave();
            let rutas = banco.rutas.clone();
            banco.interfaz = InterfazDoble::con(move |_| {
                doble::apuntar(&rutas, entrada(tipo, tag));
                true
            });
            assert_eq!(
                fallo(retirar_la_que_hay(&banco)),
                Fallo::nuevo(Clave::RegistryChanged, &[("id", "demo")])
            );
            let registro = banco.registro();
            let hay = buscar_entrada(&registro, "demo").unwrap();
            assert_eq!(
                (hay.tipo, hay.tag.as_str(), hay.instalado_el.as_str()),
                (tipo, tag, "x")
            );
        }
        // Si ya la quitó otro, no queda nada que hacer.
        let mut banco = sin_clave();
        let rutas = banco.rutas.clone();
        banco.interfaz = InterfazDoble::con(move |_| {
            fs::remove_file(&rutas.registro).unwrap();
            true
        });
        assert_eq!(retirar_la_que_hay(&banco), Ok(()));
    }

    #[test]
    fn un_no_o_cancelar_en_la_pregunta_no_desinstala() {
        for cancela in [false, true] {
            let mut banco = instalado(CADENA, bien);
            let cancelar = Arc::clone(&banco.cancelar);
            banco.interfaz = InterfazDoble::con(move |_| {
                cancelar.store(cancela, Ordering::SeqCst);
                cancela
            });
            let corte = if cancela {
                Corte::Cancelada
            } else {
                Corte::Rechazada
            };
            assert_eq!(retirar(&banco), Err(corte));
            assert!(desinstaladores(&banco).is_empty());
            sigue(&banco);
        }
    }

    #[test]
    fn si_el_desinstalador_falla_la_entrada_sigue() {
        let banco = instalado(CADENA, || Ok((3, String::new())));
        assert_eq!(
            fallo(retirar(&banco)),
            Fallo::nuevo(Clave::RemoveFailed, &[("code", "3")])
        );
        sigue(&banco);
        let banco = instalado(CADENA, || no_arranca(false, "ENOENT"));
        assert_eq!(fallo(retirar(&banco)), Fallo::from("ENOENT".to_owned()));
        sigue(&banco);
    }

    #[test]
    fn cancelar_con_el_desinstalador_en_marcha_olvida_la_entrada_igual() {
        let mut banco = instalado(CADENA, bien);
        let cancelar = Arc::clone(&banco.cancelar);
        banco.ejecutor = corre(move |programa, _| {
            if programa.ends_with("powershell.exe") {
                return Ok((0, CADENA.unwrap().into()));
            }
            cancelar.store(true, Ordering::SeqCst);
            bien()
        });
        assert_eq!(retirar(&banco), Ok(()));
        assert!(registrados(&banco).is_empty());
    }

    /// Un banco en el que `entretanto` pasa mientras corre el desinstalador, que acaba bien.
    fn mientras(entretanto: impl Fn(&Rutas) + Send + Sync + 'static) -> Banco {
        let mut banco = instalado(CADENA, bien);
        let rutas = banco.rutas.clone();
        banco.ejecutor = corre(move |programa, _| {
            if programa.ends_with("powershell.exe") {
                return Ok((0, CADENA.unwrap().into()));
            }
            entretanto(&rutas);
            bien()
        });
        banco
    }

    #[test]
    fn no_borra_lo_que_otro_proceso_apunto_de_otra_forma() {
        let banco = mientras(|rutas| {
            doble::apuntar(rutas, entrada(TipoRegistro::AppImage, "v9"));
        });
        assert_eq!(retirar(&banco), Ok(()));
        assert_eq!(registrados(&banco), [(TipoRegistro::AppImage, "v9".into())]);
        // O ya la quitó otro.
        let banco = mientras(|rutas| fs::remove_file(&rutas.registro).unwrap());
        assert_eq!(retirar(&banco), Ok(()));
        assert!(registrados(&banco).is_empty());
    }

    #[test]
    fn desinstalado_pero_sin_poder_borrar_la_entrada_se_dice() {
        let banco = mientras(estropear);
        let mensaje = fallo(retirar(&banco)).mensaje;
        assert_eq!(mensaje.clave, Clave::RemovedNotUnregistered);
        assert_eq!(mensaje.valores[0], ("id", "demo".into()));
        assert!(!mensaje.valores[1].1.is_empty());
        assert_eq!(fs::read(&banco.rutas.registro).unwrap(), b"{");
    }
}
