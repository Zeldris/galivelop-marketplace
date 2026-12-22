//! Lo de disco que comparten el registro y la instalación: errores con la forma de los de Node y escrituras que dejan
//! el archivo viejo o el nuevo, nunca la mitad.

use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::Path;

use crate::aleatorio::hex_aleatorio;

/// El `code` que daría Node; `error` para los que no se distinguen aquí.
pub(crate) fn codigo_node(error: &io::Error) -> &'static str {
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

/// Un fallo del sistema, con la forma de los de Node: `EACCES: …, open '<ruta>'`.
pub(crate) fn fallo_disco(operacion: &str, ruta: &Path, error: &io::Error) -> String {
    format!(
        "{}: {error}, {operacion} '{}'",
        codigo_node(error),
        ruta.display()
    )
}

pub(crate) fn carpeta_de(archivo: &Path) -> &Path {
    archivo
        .parent()
        .filter(|carpeta| !carpeta.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

/// Crea la carpeta de `archivo`.
pub(crate) fn crear_carpeta(archivo: &Path) -> Result<(), String> {
    let carpeta = carpeta_de(archivo);
    fs::create_dir_all(carpeta).map_err(|e| fallo_disco("mkdir", carpeta, &e))
}

/// `rm` con `force`: que no esté no es un fallo.
pub(crate) fn borrar(ruta: &Path) -> Result<(), String> {
    match fs::remove_file(ruta) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(fallo_disco("rm", ruta, &error)),
        _ => Ok(()),
    }
}

/// Un nombre de temporal junto a `destino`: solo así el `rename` final es atómico.
pub(crate) fn hermano(destino: &Path, extension: &str) -> Result<std::path::PathBuf, String> {
    let nombre = format!(".gvmarket-{}.{extension}", hex_aleatorio(8)?);
    Ok(carpeta_de(destino).join(nombre))
}

/// En Windows no hay modos que poner.
pub(crate) fn poner_modo(ruta: &Path, modo: u32) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(ruta, fs::Permissions::from_mode(modo))
            .map_err(|e| fallo_disco("chmod", ruta, &e))?;
    }
    #[cfg(not(unix))]
    let _ = (ruta, modo);
    Ok(())
}

/// `writeAtomic` de `install.ts` (y el temporal del icono): archivo 0644.
pub(crate) fn escribir_atomico(archivo: &Path, contenido: &[u8]) -> Result<(), String> {
    crear_carpeta(archivo)?;
    let temporal = hermano(archivo, "part")?;
    let mut opciones = OpenOptions::new();
    opciones.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opciones, 0o644);
    let hecho = opciones
        .open(&temporal)
        .and_then(|mut salida| salida.write_all(contenido))
        .map_err(|e| fallo_disco("write", &temporal, &e))
        .and_then(|()| {
            fs::rename(&temporal, archivo).map_err(|e| fallo_disco("rename", archivo, &e))
        });
    if hecho.is_err() {
        // El error que importa es el primero.
        let _ = fs::remove_file(&temporal);
    }
    hecho
}

/// Copia `origen` a un temporal hermano de `destino` y lo renombra.
pub(crate) fn copiar(origen: &Path, destino: &Path, modo: u32) -> Result<(), String> {
    let temporal = hermano(destino, "part")?;
    let hecho = fs::copy(origen, &temporal)
        .map_err(|e| fallo_disco("copyfile", origen, &e))
        .and_then(|_| poner_modo(&temporal, modo))
        .and_then(|()| {
            fs::rename(&temporal, destino).map_err(|e| fallo_disco("rename", destino, &e))
        });
    if hecho.is_err() {
        let _ = fs::remove_file(&temporal);
    }
    hecho
}

/// `place`: mueve `origen` a `destino` con `modo`, de una vez; entre dispositivos, copiando.
pub(crate) fn colocar(origen: &Path, destino: &Path, modo: u32) -> Result<(), String> {
    colocar_con(origen, destino, modo, |a, b| fs::rename(a, b))
}

/// `renombrar` se sustituye en los tests: dos sistemas de archivos no se pueden montar ahí.
fn colocar_con(
    origen: &Path,
    destino: &Path,
    modo: u32,
    renombrar: impl FnOnce(&Path, &Path) -> io::Result<()>,
) -> Result<(), String> {
    crear_carpeta(destino)?;
    poner_modo(origen, modo)?;
    match renombrar(origen, destino) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::CrossesDevices => {
            copiar(origen, destino, modo)?;
            borrar(origen)
        }
        Err(error) => Err(fallo_disco("rename", origen, &error)),
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;
    use crate::https::dobles::Carpeta;

    fn otro_dispositivo(_: &Path, _: &Path) -> io::Result<()> {
        Err(ErrorKind::CrossesDevices.into())
    }

    fn nombres(carpeta: &Path) -> Vec<String> {
        let mut nombres: Vec<String> = fs::read_dir(carpeta)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        nombres.sort();
        nombres
    }

    fn modo(ruta: &Path) -> u32 {
        fs::metadata(ruta).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn entre_dispositivos_copia_por_un_hermano_y_borra_el_origen() {
        let c = Carpeta::new();
        let (origen, destino) = (c.0.join("origen"), c.0.join("no/estaba/destino"));
        fs::write(&origen, "bits").unwrap();
        colocar_con(&origen, &destino, 0o755, otro_dispositivo).unwrap();
        assert_eq!(fs::read(&destino).unwrap(), b"bits");
        assert_eq!(modo(&destino), 0o755);
        assert!(!origen.exists());
        assert_eq!(nombres(destino.parent().unwrap()), ["destino"]);
    }

    #[test]
    fn si_la_copia_falla_no_queda_el_hermano_y_el_origen_sigue() {
        let c = Carpeta::new();
        let (origen, destino) = (c.0.join("origen"), c.0.join("destino"));
        fs::write(&origen, "bits").unwrap();
        fs::create_dir(&destino).unwrap();
        let error = colocar_con(&origen, &destino, 0o755, otro_dispositivo).unwrap_err();
        assert!(error.contains("rename"), "{error}");
        assert_eq!(nombres(&c.0), ["destino", "origen"]);
    }

    #[test]
    fn otro_fallo_del_rename_no_se_copia() {
        let c = Carpeta::new();
        let (origen, destino) = (c.0.join("origen"), c.0.join("destino"));
        fs::write(&origen, "bits").unwrap();
        let error = colocar_con(&origen, &destino, 0o755, |_, _| {
            Err(ErrorKind::PermissionDenied.into())
        })
        .unwrap_err();
        assert!(error.starts_with("EACCES: "), "{error}");
        assert!(!destino.exists());
    }

    #[test]
    fn escribir_atomico_deja_0644_y_ningun_temporal() {
        let c = Carpeta::new();
        let archivo = c.0.join("a/b");
        escribir_atomico(&archivo, b"uno").unwrap();
        escribir_atomico(&archivo, b"dos").unwrap();
        assert_eq!(fs::read(&archivo).unwrap(), b"dos");
        assert_eq!(modo(&archivo) & !0o644, 0);
        assert_eq!(nombres(archivo.parent().unwrap()), ["b"]);
        fs::create_dir(c.0.join("carpeta")).unwrap();
        let error = escribir_atomico(&c.0.join("carpeta"), b"x").unwrap_err();
        assert!(error.contains("rename"), "{error}");
        assert_eq!(nombres(&c.0), ["a", "carpeta"]);
    }
}
