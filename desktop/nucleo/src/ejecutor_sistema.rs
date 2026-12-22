//! El `Ejecutor` de verdad, con `std::process`: port de `runScript`, `capture` y `hasCommand` de
//! `src/client/terminal.ts`, sin terminal.

use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};

use crate::ejecutor::{Ejecutor, FalloArranque};

pub struct EjecutorSistema;

impl Ejecutor for EjecutorSistema {
    fn ejecutar(&self, programa: &str, args: &[String]) -> Result<i32, FalloArranque> {
        // La salida va a ninguna parte, no a una tubería que nadie lee: llena, pararía al programa.
        orden(programa, args, std::env::vars_os())?
            .stdout(Stdio::null())
            .status()
            .map(codigo)
            .map_err(|error| fallo(programa, &error))
    }

    fn capturar(&self, programa: &str, args: &[String]) -> Result<(i32, String), FalloArranque> {
        orden(programa, args, std::env::vars_os())?
            .output()
            .map(|salida| {
                let texto = String::from_utf8_lossy(&salida.stdout).into_owned();
                (codigo(salida.status), texto)
            })
            .map_err(|error| fallo(programa, &error))
    }

    fn existe(&self, programa: &str) -> bool {
        if Path::new(programa).is_absolute() {
            return es_ejecutable(Path::new(programa));
        }
        buscar(programa, &entorno_hijo(std::env::vars_os())).is_some()
    }
}

/// Sin entrada (no hay terminal) y sin la salida de errores; la estándar la decide quien llama.
fn orden(
    programa: &str,
    args: &[String],
    entorno: impl Iterator<Item = (OsString, OsString)>,
) -> Result<Command, FalloArranque> {
    let entorno = entorno_hijo(entorno);
    // La búsqueda del sistema miraría también en la carpeta actual: se arranca justo lo que halla `existe`.
    let ruta = if Path::new(programa).is_absolute() {
        PathBuf::from(programa)
    } else if es_nombre(programa) {
        buscar(programa, &entorno)
            .ok_or_else(|| no_arranca(programa, "not found in the absolute folders of PATH"))?
    } else {
        return Err(no_arranca(
            programa,
            "not a program name or an absolute path",
        ));
    };
    let mut orden = Command::new(ruta);
    orden
        .args(args)
        .env_clear()
        .envs(entorno)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        /// La consola existe (PowerShell la necesita para fijar su codificación), pero no se ve.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        orden.creation_flags(CREATE_NO_WINDOW);
    }
    Ok(orden)
}

fn no_arranca(programa: &str, motivo: &str) -> FalloArranque {
    FalloArranque {
        pide_elevacion: false,
        motivo: format!("'{programa}': {motivo}"),
    }
}

fn codigo(estado: ExitStatus) -> i32 {
    #[cfg(unix)]
    let senal = std::os::unix::process::ExitStatusExt::signal(&estado);
    #[cfg(not(unix))]
    let senal = None;
    estado.code().unwrap_or(128 + senal.unwrap_or(0))
}

fn fallo(programa: &str, error: &io::Error) -> FalloArranque {
    FalloArranque {
        pide_elevacion: cfg!(windows) && es_pide_elevacion(error),
        motivo: format!("'{programa}': {error}"),
    }
}

/// `ERROR_ELEVATION_REQUIRED`, el `EACCES` de Node. El acceso denegado (5) es `EPERM` en Node, y el TS no lo reintenta.
fn es_pide_elevacion(error: &io::Error) -> bool {
    error.raw_os_error() == Some(740)
}

#[cfg(not(unix))]
fn entorno_hijo(entorno: impl Iterator<Item = (OsString, OsString)>) -> Vec<(OsString, OsString)> {
    entorno.collect()
}

/// El entorno sin lo que añade una AppImage: con sus bibliotecas, un programa del sistema puede fallar o cargar código
/// de otro sitio. Se quitan las variables del cargador (`LD_*`) y las de la propia AppImage, y de las demás (`PATH`,
/// `XDG_DATA_DIRS`, `QT_PLUGIN_PATH`…) las carpetas que están dentro de ella. Del `PATH` se quitan además las vacías y
/// las relativas: el hijo también busca ahí sus programas.
///
/// Tampoco pasan `APT_CONFIG`, `DPKG_ROOT` ni `DPKG_ADMINDIR`, que solo leen apt y dpkg: `apt-get -s` y `dpkg-query` las
/// heredarían y el `apt-get` de `pkexec` no, y lo simulado o consultado no sería lo que se hace.
#[cfg(unix)]
fn entorno_hijo(entorno: impl Iterator<Item = (OsString, OsString)>) -> Vec<(OsString, OsString)> {
    use std::os::unix::ffi::{OsStrExt, OsStringExt};

    let mut entorno: Vec<_> = entorno.collect();
    let montaje = entorno
        .iter()
        .find(|(variable, _)| variable == "APPDIR")
        .map(|(_, carpeta)| Path::new(carpeta).to_owned())
        .filter(|carpeta| carpeta.is_absolute() && carpeta.parent().is_some());
    entorno.retain(|(variable, _)| {
        !variable.as_bytes().starts_with(b"LD_")
            && ![
                "APPIMAGE",
                "APPDIR",
                "ARGV0",
                "OWD",
                "APT_CONFIG",
                "DPKG_ROOT",
                "DPKG_ADMINDIR",
            ]
            .iter()
            .any(|v| variable == v)
    });
    entorno.retain_mut(|(variable, valor)| {
        let es_path = es_path(variable);
        let partes: Vec<_> = valor.as_bytes().split(|b| *b == b':').collect();
        let quedan: Vec<_> = partes
            .iter()
            .copied()
            .filter(|parte| {
                let carpeta = Path::new(OsStr::from_bytes(parte));
                let de_la_appimage = montaje.as_ref().is_some_and(|m| carpeta.starts_with(m));
                !de_la_appimage && (carpeta.is_absolute() || !es_path)
            })
            .collect();
        if quedan.len() == partes.len() {
            return true;
        }
        let quedan = quedan.join(&b':');
        *valor = OsString::from_vec(quedan);
        !valor.is_empty()
    });
    entorno
}

fn es_path(variable: &OsStr) -> bool {
    if cfg!(windows) {
        variable.eq_ignore_ascii_case("PATH")
    } else {
        variable == "PATH"
    }
}

/// Un nombre suelto, no una ruta.
fn es_nombre(nombre: &str) -> bool {
    Path::new(nombre).file_name() == Some(OsStr::new(nombre))
}

/// `hasCommand`, y además dónde está: las carpetas vacías o relativas del `PATH` no cuentan.
fn buscar(nombre: &str, entorno: &[(OsString, OsString)]) -> Option<PathBuf> {
    if !es_nombre(nombre) {
        return None;
    }
    let (_, path) = entorno.iter().find(|(variable, _)| es_path(variable))?;
    std::env::split_paths(path)
        .filter(|carpeta| carpeta.is_absolute())
        .map(|carpeta| carpeta.join(nombre))
        .find(|archivo| es_ejecutable(archivo))
}

fn es_ejecutable(archivo: &Path) -> bool {
    let Ok(datos) = archivo.metadata() else {
        return false;
    };
    #[cfg(unix)]
    let permiso = std::os::unix::fs::PermissionsExt::mode(&datos.permissions()) & 0o111 != 0;
    #[cfg(not(unix))]
    let permiso = true;
    datos.is_file() && permiso
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_el_740_pide_elevacion() {
        for (error, pide) in [(740, true), (5, false), (2, false), (193, false)] {
            let error = io::Error::from_raw_os_error(error);
            assert_eq!(es_pide_elevacion(&error), pide, "{error:?}");
            // Fuera de Windows ese número es otra cosa.
            assert_eq!(fallo("x", &error).pide_elevacion, pide && cfg!(windows));
        }
    }
}

#[cfg(all(test, unix))]
mod tests_unix {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    use super::*;

    fn sh(guion: &str) -> [String; 2] {
        ["-c".into(), guion.into()]
    }

    fn existe_en(nombre: &str, path: &str) -> bool {
        buscar(nombre, &pares(&[("PATH", path)])).is_some()
    }

    fn pares(entorno: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
        entorno
            .iter()
            .map(|(k, v)| ((*k).into(), (*v).into()))
            .collect()
    }

    /// Una carpeta propia que se borra sola.
    struct Carpeta(PathBuf);

    impl Carpeta {
        fn nueva(nombre: &str) -> Self {
            let ruta = std::env::temp_dir().join(format!("gvmk-{nombre}-{}", std::process::id()));
            fs::create_dir(&ruta).unwrap();
            Self(ruta)
        }

        fn archivo(&self, nombre: &str, modo: u32) {
            let ruta = self.0.join(nombre);
            fs::write(&ruta, "").unwrap();
            fs::set_permissions(&ruta, fs::Permissions::from_mode(modo)).unwrap();
        }
    }

    impl Drop for Carpeta {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn da_el_codigo_de_salida() {
        for (guion, codigo) in [("exit 3", 3), ("exit 0", 0), ("kill -9 $$", 137)] {
            assert_eq!(EjecutorSistema.ejecutar("sh", &sh(guion)), Ok(codigo));
            assert_eq!(
                EjecutorSistema.capturar("sh", &sh(guion)),
                Ok((codigo, String::new()))
            );
        }
    }

    #[test]
    fn captura_la_salida_y_los_argumentos_no_pasan_por_un_shell() {
        let args = [
            "%s|".to_owned(),
            "$HOME;x".into(),
            "a b\"'\\".into(),
            String::new(),
        ];
        assert_eq!(
            EjecutorSistema.capturar("printf", &args),
            Ok((0, "$HOME;x|a b\"'\\||".into()))
        );
        assert_eq!(
            EjecutorSistema.capturar("printf", &["\\303\\251\\377".into()]),
            Ok((0, "é\u{fffd}".into()))
        );
    }

    #[test]
    fn una_salida_mayor_que_la_tuberia_no_lo_para() {
        // 1 MiB por cada salida; una tubería guarda 64 KiB.
        let mucho = sh("head -c 1048576 /dev/zero >&2; head -c 1048576 /dev/zero; exit 5");
        assert_eq!(EjecutorSistema.ejecutar("sh", &mucho), Ok(5));
        let (codigo, salida) = EjecutorSistema.capturar("sh", &mucho).unwrap();
        assert_eq!((codigo, salida.len()), (5, 1_048_576));
    }

    /// Se corre a sí mismo en otro proceso con una tubería de entrada: la de los tests podría ser ya `/dev/null`.
    #[test]
    fn la_entrada_esta_vacia() {
        const DENTRO: &str = "GVMK_TEST_ENTRADA";
        if std::env::var_os(DENTRO).is_some() {
            let es_nula = sh("[ \"$(readlink /proc/self/fd/0)\" = /dev/null ]");
            assert_eq!(EjecutorSistema.ejecutar("sh", &es_nula), Ok(0));
            assert_eq!(
                EjecutorSistema.capturar("sh", &es_nula),
                Ok((0, String::new()))
            );
            return;
        }
        let salida = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "ejecutor_sistema::tests_unix::la_entrada_esta_vacia",
            ])
            .env(DENTRO, "1")
            .stdin(Stdio::piped())
            .output()
            .unwrap();
        let texto = String::from_utf8_lossy(&salida.stdout);
        assert!(
            salida.status.success() && texto.contains("1 passed"),
            "{texto}"
        );
    }

    #[test]
    fn no_arranca_nada_de_la_carpeta_actual() {
        let carpeta = Carpeta::nueva("actual");
        for nombre in ["sh", "solo-aqui"] {
            carpeta.archivo(nombre, 0o755);
            fs::write(carpeta.0.join(nombre), "#!/bin/sh\necho falso\n").unwrap();
        }
        for path in [
            ":/usr/bin:/bin",
            ".:/usr/bin:/bin",
            "/usr/bin:/bin:",
            "./:/usr/bin:/bin",
        ] {
            let con = |programa: &str| {
                orden(
                    programa,
                    &sh("echo real; echo $PATH"),
                    pares(&[("PATH", path)]).into_iter(),
                )
            };
            let salida = con("sh").unwrap().current_dir(&carpeta.0).output().unwrap();
            assert!(Path::new(con("sh").unwrap().get_program()).is_absolute());
            // El hijo tampoco busca en ella.
            assert_eq!(
                String::from_utf8_lossy(&salida.stdout),
                "real\n/usr/bin:/bin\n"
            );
            assert_eq!(
                con("solo-aqui").unwrap_err(),
                no_arranca("solo-aqui", "not found in the absolute folders of PATH")
            );
            for relativa in ["./sh", "a/sh", "../sh", ".", ""] {
                assert_eq!(
                    con(relativa).unwrap_err(),
                    no_arranca(relativa, "not a program name or an absolute path")
                );
            }
        }
        // Una ruta absoluta se arranca tal cual, sin mirar el `PATH`.
        let salida = orden("/bin/sh", &sh("echo real"), std::iter::empty())
            .unwrap()
            .output()
            .unwrap();
        assert_eq!(salida.stdout, b"real\n");
    }

    #[test]
    fn otra_variable_path_en_minusculas_no_cuenta() {
        let entorno = pares(&[("path", "/no/existe:x"), ("PATH", "/usr/bin:/bin")]);
        assert!(buscar("sh", &entorno).is_some());
        assert!(buscar("sh", &pares(&[("path", "/usr/bin:/bin")])).is_none());
        assert_eq!(entorno_hijo(entorno.clone().into_iter()), entorno);
    }

    #[test]
    fn lo_que_no_arranca_dice_por_que() {
        for error in [
            EjecutorSistema.ejecutar("/no/existe", &[]).unwrap_err(),
            EjecutorSistema.capturar("/no/existe", &[]).unwrap_err(),
        ] {
            assert!(!error.pide_elevacion);
            assert!(
                error.motivo.starts_with("'/no/existe': ") && error.motivo.contains("os error 2"),
                "{}",
                error.motivo
            );
        }
        // Un permiso denegado (13) no pide elevación.
        let error = EjecutorSistema.ejecutar("/dev/null", &[]).unwrap_err();
        assert!(!error.pide_elevacion && error.motivo.contains("os error 13"));
    }

    #[test]
    fn el_hijo_no_hereda_lo_de_la_appimage() {
        let entorno = pares(&[
            ("PATH", "/tmp/.mount_x/usr/bin:/usr/bin:/bin"),
            ("LD_LIBRARY_PATH", "/tmp/.mount_x/usr/lib"),
            ("LD_PRELOAD", "/no/existe.so"),
            ("LD_AUDIT", "/no/existe.so"),
            ("APPIMAGE", "/home/x/x.AppImage"),
            ("APPDIR", "/tmp/.mount_x"),
            ("ARGV0", "x"),
            ("OWD", "/home/x"),
            ("QT_PLUGIN_PATH", "/tmp/.mount_x/usr/lib/qt"),
            ("XDG_DATA_DIRS", "/tmp/.mount_x/usr/share:/usr/share"),
            ("PYTHONPATH", "/home/x/py"),
            ("VECINA", "/tmp/.mount_xy/a"),
            ("HOME", "/home/x"),
        ]);
        let salida = orden("env", &[], entorno.into_iter())
            .unwrap()
            .output()
            .unwrap();
        let salida = String::from_utf8(salida.stdout).unwrap();
        let mut lineas: Vec<_> = salida.lines().collect();
        lineas.sort_unstable();
        assert_eq!(
            lineas,
            [
                "HOME=/home/x",
                "PATH=/usr/bin:/bin",
                "PYTHONPATH=/home/x/py",
                "VECINA=/tmp/.mount_xy/a",
                "XDG_DATA_DIRS=/usr/share",
            ]
        );
    }

    #[test]
    fn el_hijo_no_hereda_la_configuracion_de_apt() {
        let entorno = pares(&[
            ("PATH", "/usr/bin:/bin"),
            ("APT_CONFIG", "/home/x/apt.conf"),
            ("DPKG_ROOT", "/home/x"),
            ("DPKG_ADMINDIR", "/home/x/dpkg"),
            ("APT_CONFIGURADO", "1"),
        ]);
        let salida = orden("env", &[], entorno.into_iter())
            .unwrap()
            .output()
            .unwrap();
        let salida = String::from_utf8(salida.stdout).unwrap();
        let mut lineas: Vec<_> = salida.lines().collect();
        lineas.sort_unstable();
        assert_eq!(lineas, ["APT_CONFIGURADO=1", "PATH=/usr/bin:/bin"]);
    }

    #[test]
    fn sin_un_appdir_valido_las_listas_quedan_como_estaban() {
        for appdir in ["", "/", "usr"] {
            let entorno = pares(&[
                ("APPDIR", appdir),
                ("OTRA", ":/usr/bin::usr"),
                ("LD_X", "1"),
            ]);
            assert_eq!(
                entorno_hijo(entorno.into_iter()),
                pares(&[("OTRA", ":/usr/bin::usr")])
            );
        }
    }

    #[test]
    fn existe_solo_un_ejecutable_en_una_carpeta_absoluta() {
        assert!(EjecutorSistema.existe("sh"));
        assert!(!EjecutorSistema.existe("gvmarket-no-such-command"));

        let carpeta = Carpeta::nueva("existe");
        carpeta.archivo("bueno", 0o755);
        carpeta.archivo("sin-permiso", 0o644);
        fs::create_dir(carpeta.0.join("carpeta")).unwrap();
        let path = format!("/no/existe::{}", carpeta.0.display());
        for (nombre, existe) in [
            ("bueno", true),
            ("sin-permiso", false),
            ("carpeta", false),
            ("", false),
            ("..", false),
            ("bueno/", false),
            ("carpeta/../bueno", false),
            ("/bin/sh", false),
        ] {
            assert_eq!(existe_en(nombre, &path), existe, "{nombre:?}");
        }
        // Una ruta absoluta vale por sí misma, sin mirar el `PATH`.
        for (nombre, existe) in [("bueno", true), ("sin-permiso", false), ("carpeta", false)] {
            let ruta = carpeta.0.join(nombre);
            let ruta = ruta.to_str().unwrap();
            assert_eq!(EjecutorSistema.existe(ruta), existe, "{ruta}");
        }

        // La misma carpeta, dicha en relativo, no cuenta.
        let raiz = std::env::current_dir().unwrap();
        let subir = "../".repeat(raiz.components().count() - 1);
        let relativa = format!("{subir}{}", carpeta.0.strip_prefix("/").unwrap().display());
        assert!(Path::new(&relativa).join("bueno").is_file());
        assert!(!existe_en("bueno", &relativa));
    }
}
