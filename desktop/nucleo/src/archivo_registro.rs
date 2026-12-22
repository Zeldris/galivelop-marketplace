//! `installed.json` en disco: lectura, escritura atómica y lock, compatibles con `src/client/registry.ts`, porque
//! `gvmarket` puede estar corriendo a la vez.

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime};

use crate::aleatorio::hex_aleatorio;
use crate::json::leer_json;
use crate::registro::{Registro, analizar_registro, serializar_registro};

const ESPERA_LOCK: Duration = Duration::from_millis(25);
const INTENTOS_LOCK: u32 = 200;
/// Un lock más viejo que esto es de un proceso que murió.
const CADUCIDAD_LOCK: Duration = Duration::from_secs(60);

/// El `code` que daría Node; `error` para los que no se distinguen aquí.
fn codigo_node(error: &io::Error) -> &'static str {
    match error.kind() {
        ErrorKind::NotFound => "ENOENT",
        ErrorKind::PermissionDenied => "EACCES",
        ErrorKind::AlreadyExists => "EEXIST",
        ErrorKind::IsADirectory => "EISDIR",
        ErrorKind::NotADirectory => "ENOTDIR",
        ErrorKind::InvalidFilename => "ENAMETOOLONG",
        ErrorKind::ReadOnlyFilesystem => "EROFS",
        ErrorKind::StorageFull => "ENOSPC",
        _ => "error",
    }
}

/// Un fallo del sistema al escribir o al tomar el lock, con la forma de los de Node: `EACCES: …, open '<ruta>'`.
fn fallo_disco(operacion: &str, ruta: &Path, error: &io::Error) -> String {
    format!(
        "{}: {error}, {operacion} '{}'",
        codigo_node(error),
        ruta.display()
    )
}

/// `readRegistry`: si no existe está vacío; uno que no se puede leer o no valida es un error que nombra el archivo.
pub fn leer_registro(archivo: &Path) -> Result<Registro, String> {
    let nombre = archivo.display();
    let datos = match fs::read(archivo) {
        Ok(datos) => datos,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Registro::default()),
        Err(error) => {
            // Windows contesta «acceso denegado» al leer una carpeta; Node dice `EISDIR` en los dos sistemas.
            let codigo = if archivo.is_dir() {
                "EISDIR"
            } else {
                codigo_node(&error)
            };
            return Err(format!("registry {nombre}: cannot read it ({codigo})"));
        }
    };
    // Como `readFile(…, 'utf8')`: lo que no es UTF-8 pasa a U+FFFD y el BOM se conserva, así que el JSON falla.
    let valor = leer_json(&String::from_utf8_lossy(&datos))
        .map_err(|motivo| format!("registry {nombre}: {motivo}; fix or remove it by hand"))?;
    analizar_registro(&valor)
        .map_err(|motivo| format!("registry {nombre}: {motivo}; fix or remove it by hand"))
}

fn carpeta_de(archivo: &Path) -> &Path {
    archivo
        .parent()
        .filter(|carpeta| !carpeta.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

fn crear_carpeta(archivo: &Path) -> Result<(), String> {
    let carpeta = carpeta_de(archivo);
    fs::create_dir_all(carpeta).map_err(|e| fallo_disco("mkdir", carpeta, &e))
}

/// Crea un archivo que no existía (`wx`), privado en Unix.
fn crear_nuevo(ruta: &Path) -> io::Result<File> {
    let mut opciones = OpenOptions::new();
    opciones.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opciones, 0o600);
    opciones.open(ruta)
}

/// `writeRegistry`: tras un corte queda el archivo viejo o el nuevo, nunca la mitad.
pub fn escribir_registro(archivo: &Path, registro: &Registro) -> Result<(), String> {
    let texto = serializar_registro(registro)?;
    crear_carpeta(archivo)?;
    let mut nombre = OsString::from(".");
    nombre.push(archivo.file_name().unwrap_or_default());
    nombre.push(format!(".{}.{}.tmp", std::process::id(), hex_aleatorio(6)?));
    let temporal = carpeta_de(archivo).join(nombre);
    let mut salida = crear_nuevo(&temporal).map_err(|e| fallo_disco("open", &temporal, &e))?;
    let escrito = salida
        .write_all(texto.as_bytes())
        .and_then(|()| salida.sync_all())
        .map_err(|e| fallo_disco("write", &temporal, &e));
    // Se cierra antes de renombrar o borrar: Windows no deja con el archivo abierto.
    drop(salida);
    let hecho = escrito.and_then(|()| {
        fs::rename(&temporal, archivo).map_err(|e| fallo_disco("rename", archivo, &e))
    });
    if hecho.is_err() {
        // El error que importa es el primero.
        let _ = fs::remove_file(&temporal);
    }
    hecho
}

#[derive(Clone, Copy)]
struct Plazos {
    espera: Duration,
    intentos: u32,
}

/// El lock que creó esta llamada; al soltarlo (también si el trabajo falla) solo se borra si sigue siendo suyo: tras una
/// toma por caducado (un trabajo de más de un minuto) el archivo es de otro proceso. Un pánico lo suelta solo si
/// desenrolla la pila: en release (`panic = "abort"`) el proceso muere con el lock puesto, y caduca al minuto.
struct Lock {
    ruta: PathBuf,
    token: String,
}

impl Drop for Lock {
    fn drop(&mut self) {
        if fs::read(&self.ruta).is_ok_and(|hay| hay == self.token.as_bytes()) {
            let _ = fs::remove_file(&self.ruta);
        }
    }
}

/// `withRegistryLock`: corre `trabajo` con `<archivo>.lock` tomado, para que un leer-modificar-escribir a la vez que
/// otro (o que `gvmarket`) no pierda entradas. Reintenta unos 5 s; un lock de más de un minuto se toma.
pub fn con_lock_registro<T>(
    archivo: &Path,
    trabajo: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    let plazos = Plazos {
        espera: ESPERA_LOCK,
        intentos: INTENTOS_LOCK,
    };
    let _lock = tomar_lock(archivo, plazos)?;
    trabajo()
}

fn ruta_con_sufijo(ruta: &Path, sufijo: &str) -> PathBuf {
    let mut texto = ruta.as_os_str().to_owned();
    texto.push(sufijo);
    texto.into()
}

/// El tiempo desde la última escritura; con un mtime futuro, cero.
fn edad(ruta: &Path) -> io::Result<Duration> {
    let escrito = fs::metadata(ruta)?.modified()?;
    Ok(SystemTime::now()
        .duration_since(escrito)
        .unwrap_or_default())
}

fn tomar_lock(archivo: &Path, plazos: Plazos) -> Result<Lock, String> {
    let ruta = ruta_con_sufijo(archivo, ".lock");
    let token = hex_aleatorio(8)?;
    crear_carpeta(archivo)?;
    let mut intento = 0;
    loop {
        match crear_nuevo(&ruta) {
            Ok(mut salida) => {
                let escrito = salida.write_all(token.as_bytes());
                drop(salida);
                if let Err(error) = escrito {
                    // Recién creado por esta llamada: dejarlo bloquearía a los demás un minuto.
                    let _ = fs::remove_file(&ruta);
                    return Err(fallo_disco("write", &ruta, &error));
                }
                return Ok(Lock { ruta, token });
            }
            // En Windows, crear sobre un lock que se está borrando da «acceso denegado».
            Err(error)
                if error.kind() == ErrorKind::AlreadyExists
                    || (cfg!(windows) && error.kind() == ErrorKind::PermissionDenied) => {}
            Err(error) => return Err(fallo_disco("open", &ruta, &error)),
        }
        let caducado = edad(&ruta).is_ok_and(|edad| edad > CADUCIDAD_LOCK);
        // Si el caducado no se deja mover, cuenta como ocupado: sin esto el bucle no acabaría nunca.
        if !(caducado && tomar_caducado(&ruta)?) {
            if intento >= plazos.intentos {
                return Err(format!(
                    "registry {}: locked by another gvmarket (remove {} if none is running)",
                    archivo.display(),
                    ruta.display()
                ));
            }
            thread::sleep(plazos.espera);
        }
        intento += 1;
    }
}

/// `takeOverStale`: quita un lock caducado renombrándolo antes, así de dos que esperan solo uno lo consigue. Si lo que
/// se movió resulta reciente (otro ya lo había sustituido), se devuelve. `false` si no se pudo mover.
fn tomar_caducado(ruta: &Path) -> Result<bool, String> {
    let movido = ruta_con_sufijo(ruta, &format!(".{}", hex_aleatorio(4)?));
    if fs::rename(ruta, &movido).is_err() {
        return Ok(false);
    }
    // Sin poder mirarlo, se da por caducado.
    let caducado = edad(&movido).map_or(true, |edad| edad > CADUCIDAD_LOCK);
    if caducado {
        match fs::remove_file(&movido) {
            Err(error) if error.kind() != ErrorKind::NotFound => {
                return Err(fallo_disco("rm", &movido, &error));
            }
            _ => {}
        }
    } else if fs::rename(&movido, ruta).is_err() {
        let _ = fs::remove_file(&movido);
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registro::{Entrada, TipoRegistro, con_entrada};

    /// Lo que deja `writeRegistry` de `gvmarket` (`JSON.stringify(…, null, 2)` y salto de línea).
    const DE_TS: &str = r#"{
  "schemaVersion": 1,
  "products": [
    {
      "id": "demo",
      "type": "appimage",
      "version": "1.2.3",
      "tag": "v1.2.3",
      "installedAt": "2026-12-11T10:00:00.000Z"
    }
  ]
}
"#;

    const SIN_ESPERA: Plazos = Plazos {
        espera: Duration::ZERO,
        intentos: 3,
    };

    struct Carpeta(PathBuf);

    impl Carpeta {
        fn nueva() -> Self {
            let ruta =
                std::env::temp_dir().join(format!("gvmk-registro-{}", hex_aleatorio(8).unwrap()));
            fs::create_dir(&ruta).unwrap();
            Self(ruta)
        }

        fn registro(&self) -> PathBuf {
            self.0.join("installed.json")
        }

        fn lock(&self) -> PathBuf {
            self.0.join("installed.json.lock")
        }

        fn nombres(&self) -> Vec<String> {
            let mut nombres: Vec<String> = fs::read_dir(&self.0)
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect();
            nombres.sort();
            nombres
        }
    }

    impl Drop for Carpeta {
        fn drop(&mut self) {
            #[cfg(unix)]
            permisos(&self.0, 0o700);
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[cfg(unix)]
    fn permisos(ruta: &Path, modo: u32) {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(ruta, fs::Permissions::from_mode(modo)).unwrap();
    }

    #[cfg(unix)]
    fn modo(ruta: &Path) -> u32 {
        use std::os::unix::fs::PermissionsExt;
        fs::metadata(ruta).unwrap().permissions().mode() & 0o777
    }

    fn entrada(id: &str) -> Entrada {
        Entrada::nueva(id, TipoRegistro::AppImage, "1", "v1", "hoy", None)
    }

    fn con(id: &str) -> Registro {
        con_entrada(&Registro::default(), entrada(id))
    }

    fn texto(registro: &Registro) -> String {
        serializar_registro(registro).unwrap()
    }

    fn poner_mtime(ruta: &Path, cuando: SystemTime) {
        let archivo = OpenOptions::new().write(true).open(ruta).unwrap();
        archivo.set_modified(cuando).unwrap();
    }

    fn lock_ajeno(carpeta: &Carpeta, cuando: SystemTime) {
        fs::write(carpeta.lock(), "0123456789abcdef").unwrap();
        poner_mtime(&carpeta.lock(), cuando);
    }

    fn mensaje_ocupado(carpeta: &Carpeta) -> String {
        format!(
            "registry {}: locked by another gvmarket (remove {} if none is running)",
            carpeta.registro().display(),
            carpeta.lock().display()
        )
    }

    #[test]
    fn los_plazos_son_los_de_ts() {
        assert_eq!(ESPERA_LOCK, Duration::from_millis(25));
        assert_eq!(INTENTOS_LOCK, 200);
        assert_eq!(CADUCIDAD_LOCK, Duration::from_millis(60_000));
    }

    #[test]
    fn un_registro_ausente_esta_vacio() {
        let carpeta = Carpeta::nueva();
        let archivo = carpeta.0.join("no-hay").join("installed.json");
        assert_eq!(leer_registro(&archivo), Ok(Registro::default()));
        assert!(carpeta.nombres().is_empty());
    }

    #[test]
    fn lo_que_no_vale_es_un_error_y_queda_como_estaba() {
        let carpeta = Carpeta::nueva();
        let archivo = carpeta.registro();
        let con_bom = format!("\u{feff}{DE_TS}");
        let de = |motivo: &str| {
            Err(format!(
                "registry {}: {motivo}; fix or remove it by hand",
                archivo.display()
            ))
        };
        for (texto, motivo) in [
            (r#"{"schemaVersion": 1, "prod"#, "not valid JSON"),
            ("", "not valid JSON"),
            (con_bom.as_str(), "not valid JSON"),
            (
                r#"{"schemaVersion": 2, "products": []}"#,
                "not a registry of schema version 1",
            ),
        ] {
            fs::write(&archivo, texto).unwrap();
            assert_eq!(leer_registro(&archivo), de(motivo), "{texto:?}");
            assert_eq!(fs::read_to_string(&archivo).unwrap(), texto);
        }
    }

    #[test]
    fn un_sustituto_suelto_o_un_byte_que_no_es_utf8_pasan_a_fffd() {
        let carpeta = Carpeta::nueva();
        let archivo = carpeta.registro();
        fs::write(&archivo, DE_TS.replace("\"v1.2.3\"", r#""v\ud800""#)).unwrap();
        assert_eq!(
            leer_registro(&archivo).unwrap().productos[0].tag,
            "v\u{fffd}"
        );
        let mut datos = DE_TS.as_bytes().to_vec();
        let sitio = DE_TS.find("v1.2.3").unwrap();
        datos[sitio] = 0xff;
        fs::write(&archivo, datos).unwrap();
        assert_eq!(
            leer_registro(&archivo).unwrap().productos[0].tag,
            "\u{fffd}1.2.3"
        );
    }

    #[test]
    fn una_carpeta_en_su_sitio_no_se_toma_por_vacio() {
        let carpeta = Carpeta::nueva();
        let archivo = carpeta.registro();
        fs::create_dir(&archivo).unwrap();
        assert_eq!(
            leer_registro(&archivo),
            Err(format!(
                "registry {}: cannot read it (EISDIR)",
                archivo.display()
            ))
        );
    }

    #[cfg(unix)]
    #[test]
    fn sin_permiso_de_lectura_dice_eacces() {
        let carpeta = Carpeta::nueva();
        let archivo = carpeta.registro();
        fs::write(&archivo, DE_TS).unwrap();
        permisos(&archivo, 0o000);
        if File::open(&archivo).is_ok() {
            return; // root lee igual
        }
        assert_eq!(
            leer_registro(&archivo),
            Err(format!(
                "registry {}: cannot read it (EACCES)",
                archivo.display()
            ))
        );
    }

    #[test]
    fn lee_y_reescribe_byte_a_byte_lo_de_gvmarket() {
        let carpeta = Carpeta::nueva();
        let archivo = carpeta.registro();
        fs::write(&archivo, DE_TS).unwrap();
        let leido = leer_registro(&archivo).unwrap();
        escribir_registro(&archivo, &leido).unwrap();
        assert_eq!(fs::read_to_string(&archivo).unwrap(), DE_TS);
    }

    #[test]
    fn escribir_crea_la_carpeta_sustituye_entero_y_no_deja_temporal() {
        let carpeta = Carpeta::nueva();
        let archivo = carpeta.0.join("gvmarket").join("installed.json");
        escribir_registro(&archivo, &con("demo")).unwrap();
        escribir_registro(&archivo, &con_entrada(&con("demo"), entrada("otro"))).unwrap();
        assert_eq!(leer_registro(&archivo).unwrap().productos.len(), 2);
        assert_eq!(fs::read_dir(archivo.parent().unwrap()).unwrap().count(), 1);
        #[cfg(unix)]
        assert_eq!(modo(&archivo), 0o600);
    }

    #[test]
    fn un_registro_no_valido_no_se_escribe() {
        let carpeta = Carpeta::nueva();
        let archivo = carpeta.registro();
        escribir_registro(&archivo, &con("demo")).unwrap();
        assert_eq!(
            escribir_registro(&archivo, &con("../x")),
            Err("products[0].id: not a valid product id".into())
        );
        assert_eq!(
            texto(&leer_registro(&archivo).unwrap()),
            texto(&con("demo"))
        );
        assert_eq!(carpeta.nombres(), ["installed.json"]);
    }

    #[test]
    fn si_falla_el_rename_no_queda_temporal() {
        let carpeta = Carpeta::nueva();
        let archivo = carpeta.registro();
        fs::create_dir(&archivo).unwrap();
        fs::write(archivo.join("dentro"), "x").unwrap();
        let error = escribir_registro(&archivo, &con("demo")).unwrap_err();
        assert!(error.contains(", rename '"), "{error}");
        assert_eq!(carpeta.nombres(), ["installed.json"]);
        assert_eq!(fs::read_to_string(archivo.join("dentro")).unwrap(), "x");
    }

    #[cfg(unix)]
    #[test]
    fn sin_permiso_en_la_carpeta_no_toca_el_original() {
        let carpeta = Carpeta::nueva();
        let archivo = carpeta.registro();
        escribir_registro(&archivo, &con("demo")).unwrap();
        permisos(&carpeta.0, 0o500);
        if File::create(carpeta.0.join("prueba")).is_ok() {
            return; // root escribe igual
        }
        let error = escribir_registro(&archivo, &Registro::default()).unwrap_err();
        assert!(error.starts_with("EACCES: "), "{error}");
        let lock = con_lock_registro(&archivo, || Ok(())).unwrap_err();
        assert!(lock.starts_with("EACCES: "), "{lock}");
        assert_eq!(
            texto(&leer_registro(&archivo).unwrap()),
            texto(&con("demo"))
        );
        assert_eq!(carpeta.nombres(), ["installed.json"]);
    }

    #[test]
    fn el_lock_tiene_el_formato_de_gvmarket_y_se_borra_al_acabar() {
        let carpeta = Carpeta::nueva();
        let sale = con_lock_registro(&carpeta.registro(), || {
            let token = fs::read_to_string(carpeta.lock()).unwrap();
            assert_eq!(token.len(), 16);
            assert!(token.bytes().all(|b| b"0123456789abcdef".contains(&b)));
            #[cfg(unix)]
            assert_eq!(modo(&carpeta.lock()), 0o600);
            Ok(7)
        });
        assert_eq!(sale, Ok(7));
        assert!(carpeta.nombres().is_empty());
    }

    #[test]
    fn suelta_el_lock_si_el_trabajo_falla_o_un_panico_desenrolla() {
        let carpeta = Carpeta::nueva();
        let archivo = carpeta.registro();
        let fallo: Result<(), String> = con_lock_registro(&archivo, || Err("boom".into()));
        assert_eq!(fallo, Err("boom".into()));
        assert!(carpeta.nombres().is_empty());
        // Solo aquí: los tests desenrollan la pila; en release un pánico aborta y el lock espera a caducar.
        let panico =
            std::panic::catch_unwind(|| con_lock_registro::<()>(&archivo, || panic!("boom")));
        assert!(panico.is_err());
        assert!(carpeta.nombres().is_empty());
    }

    #[test]
    fn un_lock_ocupado_agota_los_intentos() {
        let carpeta = Carpeta::nueva();
        // Ni uno reciente ni uno con la hora en el futuro caducan.
        for cuando in [
            SystemTime::now(),
            SystemTime::now() + Duration::from_secs(3600),
        ] {
            lock_ajeno(&carpeta, cuando);
            let sale = tomar_lock(&carpeta.registro(), SIN_ESPERA);
            assert_eq!(sale.err(), Some(mensaje_ocupado(&carpeta)));
            assert_eq!(
                fs::read_to_string(carpeta.lock()).unwrap(),
                "0123456789abcdef"
            );
            assert_eq!(carpeta.nombres(), ["installed.json.lock"]);
        }
    }

    #[test]
    fn un_lock_que_se_suelta_durante_la_espera_se_toma() {
        let carpeta = Carpeta::nueva();
        lock_ajeno(&carpeta, SystemTime::now());
        let lock = carpeta.lock();
        thread::scope(|hilos| {
            hilos.spawn(|| {
                thread::sleep(Duration::from_millis(60));
                fs::remove_file(&lock).unwrap();
            });
            assert_eq!(con_lock_registro(&carpeta.registro(), || Ok(())), Ok(()));
        });
    }

    #[test]
    fn un_lock_caducado_se_toma() {
        let carpeta = Carpeta::nueva();
        lock_ajeno(&carpeta, SystemTime::now() - Duration::from_secs(120));
        assert_eq!(con_lock_registro(&carpeta.registro(), || Ok(())), Ok(()));
        assert!(carpeta.nombres().is_empty());
    }

    #[test]
    fn lo_que_al_moverlo_resulta_reciente_se_devuelve() {
        let carpeta = Carpeta::nueva();
        lock_ajeno(&carpeta, SystemTime::now());
        assert_eq!(tomar_caducado(&carpeta.lock()), Ok(true));
        assert_eq!(
            fs::read_to_string(carpeta.lock()).unwrap(),
            "0123456789abcdef"
        );
        assert_eq!(carpeta.nombres(), ["installed.json.lock"]);
    }

    #[cfg(unix)]
    #[test]
    fn un_caducado_que_no_se_puede_mover_no_deja_el_bucle_sin_fin() {
        let carpeta = Carpeta::nueva();
        lock_ajeno(&carpeta, SystemTime::now() - Duration::from_secs(120));
        permisos(&carpeta.0, 0o500);
        if File::create(carpeta.0.join("prueba")).is_ok() {
            return; // root escribe igual
        }
        let sale = tomar_lock(&carpeta.registro(), SIN_ESPERA);
        assert_eq!(sale.err(), Some(mensaje_ocupado(&carpeta)));
    }

    #[test]
    fn no_borra_un_lock_ajeno_al_soltar() {
        let carpeta = Carpeta::nueva();
        con_lock_registro(&carpeta.registro(), || {
            fs::write(carpeta.lock(), "de otro").map_err(|e| e.to_string())
        })
        .unwrap();
        assert_eq!(fs::read_to_string(carpeta.lock()).unwrap(), "de otro");
    }

    #[test]
    fn varios_hilos_a_la_vez_no_pierden_entradas() {
        let carpeta = Carpeta::nueva();
        let archivo = carpeta.registro();
        // Un minuto de reintentos, no 5 s: un disco lento no es un fallo del lock.
        let plazos = Plazos {
            espera: Duration::from_millis(5),
            intentos: 12_000,
        };
        thread::scope(|hilos| {
            for hilo in 0..6 {
                let archivo = &archivo;
                hilos.spawn(move || {
                    for vuelta in 0..4 {
                        let _lock = tomar_lock(archivo, plazos).unwrap();
                        let actual = leer_registro(archivo).unwrap();
                        thread::sleep(Duration::from_millis(2));
                        let id = format!("p{hilo}-{vuelta}");
                        escribir_registro(archivo, &con_entrada(&actual, entrada(&id))).unwrap();
                    }
                });
            }
        });
        assert_eq!(leer_registro(&archivo).unwrap().productos.len(), 24);
        assert_eq!(carpeta.nombres(), ["installed.json"]);
    }
}
