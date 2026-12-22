//! Deja una descarga donde la guarda `gvmarket`, y la mueve o la quita: port de la parte de AppImage de
//! `src/client/install.ts`. Cada destino se calcula del id y un fallo deja la versión anterior como estaba.

use std::fmt;
use std::fs;
use std::io::{self, ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use url::Url;

use crate::disco::{
    borrar, colocar, copiar, crear_carpeta, escribir_atomico, fallo_disco, hermano,
};
use crate::escritorio::{MARCA, argumento_exec, entrada_desktop};
use crate::https::{Transporte, https_get};
use crate::rutas::{
    Rutas, es_extension_icono, ruta_acceso, ruta_appimage, ruta_appimage_antigua, ruta_icono,
};

const MAXIMO_ICONO: usize = 1024 * 1024;
/// Plazo total del icono: es opcional y una respuesta parada no puede dejar la instalación esperando.
const PLAZO_ICONO: Duration = Duration::from_secs(30);
/// Cada cuánto se mira la cancelación mientras no llega el icono.
const SONDEO: Duration = Duration::from_millis(50);

#[derive(Debug, PartialEq, Eq)]
pub enum FalloAppImage {
    /// `AmbiguousCopies`: las dos rutas de un id cuyos archivos no se distinguen.
    Ambiguas {
        actual: String,
        antigua: String,
    },
    Otro(String),
}

impl fmt::Display for FalloAppImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ambiguas { actual, antigua } => write!(
                f,
                "{actual}, {antigua}: cannot tell which one gvmarket installed; neither was touched"
            ),
            Self::Otro(motivo) => f.write_str(motivo),
        }
    }
}

impl From<String> for FalloAppImage {
    fn from(motivo: String) -> Self {
        Self::Otro(motivo)
    }
}

fn no_es_nuestro(ruta: &str) -> String {
    format!("{ruta}: exists and was not installed by gvmarket; not overwriting it")
}

/// Lo que hay en los dos sitios donde puede estar la AppImage de un id, y cuáles de esos archivos puede tocar
/// `gvmarket` cuando el registro lista el id. La entrada de menú dice dónde está su copia: un archivo en el otro sitio
/// no es, salvo que sea idéntico (una mudanza cortada a la mitad).
struct Visto {
    actual: String,
    antigua: String,
    acceso: String,
    /// Los bytes del `.desktop`, para reponerlo tal cual.
    contenido: Option<Vec<u8>>,
    /// Su texto, como `readFile(…, 'utf8')`.
    texto: Option<String>,
    acceso_ajeno: bool,
    alias: bool,
    ambigua: bool,
    apunta_antigua: bool,
    existe_actual: bool,
    actual_nuestra: bool,
    antigua_nuestra: bool,
}

fn si_esta<T>(operacion: &str, ruta: &str, leido: io::Result<T>) -> Result<Option<T>, String> {
    match leido {
        Ok(dato) => Ok(Some(dato)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(fallo_disco(operacion, Path::new(ruta), &error)),
    }
}

/// `execPoints`
fn apunta_a(linea: &str, archivo: &str) -> bool {
    linea.starts_with("Exec=") && linea.contains(&argumento_exec(archivo))
}

fn leer(ruta: &str) -> Result<Vec<u8>, String> {
    fs::read(ruta).map_err(|e| fallo_disco("open", Path::new(ruta), &e))
}

/// `lookAt`
fn mirar(rutas: &Rutas, id: &str) -> Result<Visto, String> {
    let actual = ruta_appimage(rutas, id)?;
    let antigua = ruta_appimage_antigua(rutas, id)?;
    let acceso = ruta_acceso(rutas, id)?;
    let contenido = si_esta("open", &acceso, fs::read(&acceso))?;
    let texto = contenido
        .as_deref()
        .map(|c| String::from_utf8_lossy(c).into_owned());
    let marca = format!("{MARCA}={id}");
    let propio = texto
        .as_deref()
        .is_some_and(|t| t.split('\n').any(|linea| linea == marca));
    let apunta = |archivo: &str| {
        propio
            && texto
                .as_deref()
                .is_some_and(|t| t.split('\n').any(|linea| apunta_a(linea, archivo)))
    };
    let hay_actual = si_esta("lstat", &actual, fs::symlink_metadata(&actual))?;
    let hay_antigua = si_esta("lstat", &antigua, fs::symlink_metadata(&antigua))?;
    // Un archivo al que se llega por las dos rutas (una carpeta enlaza a la otra): borrar el viejo borraría la única
    // copia.
    let alias = hay_actual.is_some()
        && hay_antigua.is_some()
        && matches!(
            (fs::canonicalize(&actual), fs::canonicalize(&antigua)),
            (Ok(a), Ok(b)) if a == b
        );
    // `gvmarket` solo deja archivos normales.
    let actual_es_archivo = hay_actual.as_ref().is_some_and(fs::Metadata::is_file);
    let antigua_es_archivo = !alias && hay_antigua.as_ref().is_some_and(fs::Metadata::is_file);
    let iguales = antigua_es_archivo && actual_es_archivo && leer(&actual)? == leer(&antigua)?;
    let apunta_nueva = apunta(&actual);
    let apunta_antigua = apunta(&antigua);
    // Dos archivos distintos y ninguna entrada de menú que diga cuál es el de `gvmarket`: no se toca ninguno.
    let ambigua = antigua_es_archivo
        && actual_es_archivo
        && !iguales
        && !apunta_nueva
        && !apunta_antigua
        && (texto.is_none() || propio);
    let existe_actual = hay_actual.is_some();
    // Una carpeta con ese nombre nunca es nuestra.
    let es_carpeta = hay_actual.as_ref().is_some_and(fs::Metadata::is_dir);
    Ok(Visto {
        acceso_ajeno: texto.is_some() && !propio,
        alias,
        ambigua,
        apunta_antigua,
        existe_actual,
        actual_nuestra: existe_actual
            && !es_carpeta
            && !ambigua
            && (alias || apunta_nueva || iguales || (!antigua_es_archivo && !apunta_antigua)),
        antigua_nuestra: antigua_es_archivo && !ambigua && (!apunta_nueva || iguales),
        actual,
        antigua,
        acceso,
        contenido,
        texto,
    })
}

/// Un segundo nombre (o, entre sistemas de archivos, una copia) de `origen` en `destino`, sin tocar `origen`.
fn duplicar(
    origen: &str,
    destino: &str,
    enlazar: impl FnOnce(&Path, &Path) -> io::Result<()>,
) -> Result<(), String> {
    let (origen, destino_ruta) = (Path::new(origen), Path::new(destino));
    crear_carpeta(destino_ruta)?;
    match enlazar(origen, destino_ruta) {
        Ok(()) => Ok(()),
        // Si `destino` apareció entretanto, no es nuestro para sustituirlo.
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Err(no_es_nuestro(destino)),
        // Entre dispositivos, o un sistema de archivos sin enlaces duros.
        Err(_) => copiar(origen, destino_ruta, 0o755),
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Migrada {
    pub desde: String,
    pub hasta: String,
}

/// `migrateAppImage`: mueve la AppImage de `~/Applications` a su carpeta y apunta allí la entrada de menú; solo para
/// un id que el registro lista como AppImage, con su lock. El archivo viejo se borra lo último, así un fallo deja la
/// instalación anterior funcionando.
pub fn migrar_appimage(rutas: &Rutas, id: &str) -> Result<Option<Migrada>, FalloAppImage> {
    migrar_con(rutas, id, |a, b| fs::hard_link(a, b))
}

fn migrar_con(
    rutas: &Rutas,
    id: &str,
    enlazar: impl FnOnce(&Path, &Path) -> io::Result<()>,
) -> Result<Option<Migrada>, FalloAppImage> {
    let visto = mirar(rutas, id)?;
    let (actual, antigua) = (&visto.actual, &visto.antigua);
    if visto.ambigua {
        return Err(FalloAppImage::Ambiguas {
            actual: visto.actual,
            antigua: visto.antigua,
        });
    }
    if !visto.antigua_nuestra && !(visto.alias && visto.apunta_antigua) {
        return Ok(None);
    }
    if visto.acceso_ajeno {
        return Err(FalloAppImage::Otro(format!(
            "{}: exists and was not made by gvmarket; not moving {antigua}",
            visto.acceso
        )));
    }
    if visto.existe_actual && !visto.actual_nuestra {
        return Err(FalloAppImage::Otro(no_es_nuestro(actual)));
    }
    let creada = !visto.existe_actual;
    if creada {
        duplicar(antigua, actual, enlazar)?;
    }
    if let Some(texto) = &visto.texto
        && let Err(error) = repuntar(&visto.acceso, texto, antigua, actual)
    {
        if creada {
            borrar(Path::new(actual))?;
        }
        return Err(error.into());
    }
    if visto.antigua_nuestra {
        borrar(Path::new(antigua))?;
    }
    Ok(Some(Migrada {
        desde: visto.antigua,
        hasta: visto.actual,
    }))
}

/// Cambia en el `.desktop` la ruta vieja por la nueva; si no nombra ninguna, el primer `Exec`.
fn repuntar(acceso: &str, texto: &str, antigua: &str, actual: &str) -> Result<(), String> {
    let lineas: Vec<&str> = texto.split('\n').collect();
    if lineas.iter().any(|linea| apunta_a(linea, actual)) {
        return Ok(());
    }
    let conocida = lineas.iter().any(|linea| apunta_a(linea, antigua));
    let primera = lineas.iter().position(|linea| linea.starts_with("Exec="));
    let nuevas: Vec<String> = lineas
        .iter()
        .enumerate()
        .map(|(i, linea)| {
            if conocida && apunta_a(linea, antigua) {
                linea.replace(&argumento_exec(antigua), &argumento_exec(actual))
            } else if !conocida && Some(i) == primera {
                format!("Exec={}", argumento_exec(actual))
            } else {
                (*linea).to_string()
            }
        })
        .collect();
    escribir_atomico(Path::new(acceso), nuevas.join("\n").as_bytes())
}

#[derive(Debug, PartialEq, Eq)]
pub struct Icono {
    pub datos: Vec<u8>,
    /// `png` o `svg`.
    pub extension: &'static str,
}

/// El icono de `url` (png o svg por su ruta, 1 MiB como mucho), o nada: es opcional. La espera acaba también al
/// ponerse `cancelar`. Se llama antes de `instalar_appimage`, fuera del lock del registro.
pub fn descargar_icono(
    transporte: Arc<dyn Transporte>,
    url: &str,
    cancelar: &AtomicBool,
) -> Option<Icono> {
    let ruta = Url::parse(url).ok()?.path().to_ascii_lowercase();
    let extension = ["png", "svg"]
        .into_iter()
        .find(|e| ruta.ends_with(&format!(".{e}")))?;
    let datos = traer_icono(transporte, url, PLAZO_ICONO, cancelar)?;
    Some(Icono { datos, extension })
}

/// Se pide en un hilo, como el catálogo (`carga.rs`); abandonado, termina en el siguiente bloque o al vencer el plazo
/// por lectura del transporte.
fn traer_icono(
    transporte: Arc<dyn Transporte>,
    url: &str,
    plazo: Duration,
    cancelar: &AtomicBool,
) -> Option<Vec<u8>> {
    let limite = Instant::now() + plazo;
    let (envio, recibo) = mpsc::channel();
    let url = url.to_string();
    thread::spawn(move || {
        let _ = envio.send(pedir_icono(transporte.as_ref(), &url, limite));
    });
    while !cancelar.load(Ordering::SeqCst) {
        let resto = limite.saturating_duration_since(Instant::now());
        match recibo.recv_timeout(resto.min(SONDEO)) {
            Ok(datos) => return datos,
            Err(RecvTimeoutError::Timeout) if !resto.is_zero() => {}
            Err(_) => return None,
        }
    }
    None
}

fn pedir_icono(transporte: &dyn Transporte, url: &str, limite: Instant) -> Option<Vec<u8>> {
    let mut respuesta = https_get(transporte, url).ok()?;
    if !respuesta.correcta() || matches!(respuesta.estado, 204 | 205) {
        return None;
    }
    let mut datos = Vec::new();
    let mut bufer = vec![0; 64 * 1024];
    while Instant::now() < limite {
        match respuesta.cuerpo.read(&mut bufer) {
            Ok(0) => return Some(datos),
            Ok(n) if datos.len() + n > MAXIMO_ICONO => return None,
            Ok(n) => datos.extend_from_slice(&bufer[..n]),
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(_) => return None,
        }
    }
    None
}

/// Una descarga ya en la carpeta de su destino, a falta del `rename`. Si no se llega a instalar, se borra al soltarla.
#[must_use]
#[derive(Debug)]
pub struct Preparada {
    ruta: PathBuf,
}

impl Drop for Preparada {
    fn drop(&mut self) {
        let _ = borrar(&self.ruta);
    }
}

/// Lleva `archivo` (el temporal ya verificado por la descarga) junto al destino de `id`. Entre sistemas de archivos lo
/// copia, y eso puede tardar más de lo que dura el lock del registro: se llama antes de tomarlo. Si falla, borra los dos.
pub fn preparar_appimage(rutas: &Rutas, id: &str, archivo: &Path) -> Result<Preparada, String> {
    let hecho = (|| {
        let destino = ruta_appimage(rutas, id)?;
        let preparada = Preparada {
            ruta: hermano(Path::new(&destino), "part")?,
        };
        colocar(archivo, &preparada.ruta, 0o755)?;
        Ok(preparada)
    })();
    if hecho.is_err() {
        let _ = borrar(archivo);
    }
    hecho
}

pub struct OpcionesAppImage<'a> {
    pub rutas: &'a Rutas,
    pub id: &'a str,
    pub nombre: &'a str,
    /// Lo que dio `preparar_appimage`.
    pub archivo: &'a Preparada,
    /// Lo que dio `descargar_icono`.
    pub icono: Option<&'a Icono>,
    /// El registro lista este id como AppImage: lo que dejó `gvmarket` se puede sustituir, y quitar de
    /// `~/Applications`.
    pub propia: bool,
}

/// Lo que había antes de instalar.
#[derive(Debug)]
struct Previa {
    respaldo: PathBuf,
    habia: bool,
    acceso: Option<Vec<u8>>,
    /// El icono escrito y lo que había en su sitio.
    icono: Option<(PathBuf, Option<Vec<u8>>)>,
}

impl Previa {
    fn reponer(&self, appimage: &str, acceso: &str) -> Result<(), String> {
        // Encima del nuevo, sin borrar antes: si falla, queda uno de los dos en su sitio.
        if self.habia {
            fs::rename(&self.respaldo, appimage).map_err(|e| {
                format!(
                    "{}; the previous version is at {}",
                    fallo_disco("rename", Path::new(appimage), &e),
                    self.respaldo.display()
                )
            })?;
        } else {
            borrar(Path::new(appimage))?;
        }
        match &self.icono {
            Some((ruta, Some(previo))) => escribir_atomico(ruta, previo)?,
            Some((ruta, None)) => borrar(ruta)?,
            None => {}
        }
        // La entrada de menú vuelve a como estaba: podía apuntar a la copia de `~/Applications`.
        match &self.acceso {
            None => borrar(Path::new(acceso)),
            Some(contenido) => escribir_atomico(Path::new(acceso), contenido),
        }
    }
}

/// Una instalación hecha y sin cerrar: hay que confirmarla o deshacerla.
#[must_use]
#[derive(Debug)]
pub struct Instalada {
    pub appimage: String,
    pub acceso: String,
    pub icono_instalado: bool,
    previa: Previa,
    /// La copia de `~/Applications` que sobra al confirmar.
    sobrante: Option<String>,
}

impl Instalada {
    /// `commit`: borra la versión anterior apartada y la copia de `~/Applications`; se llama con el registro ya
    /// escrito. Un fallo no deshace nada: dice qué no se pudo borrar.
    pub fn confirmar(self) -> Result<(), String> {
        let respaldo = borrar(&self.previa.respaldo);
        let sobrante = self
            .sobrante
            .as_deref()
            .map_or(Ok(()), |antigua| borrar(Path::new(antigua)));
        match (respaldo, sobrante) {
            (Err(uno), Err(otro)) => Err(format!("{uno}; {otro}")),
            (uno, otro) => uno.and(otro),
        }
    }

    /// `undo`: repone la versión anterior (o quita lo nuevo si no la había); se llama si falla lo que sigue.
    pub fn deshacer(self) -> Result<(), String> {
        self.previa.reponer(&self.appimage, &self.acceso)
    }
}

/// Escribe el icono y devuelve dónde y qué había; uno que no se puede escribir se deja fuera.
fn escribir_icono(rutas: &Rutas, id: &str, icono: &Icono) -> Option<(PathBuf, Option<Vec<u8>>)> {
    let destino = ruta_icono(rutas, id, icono.extension).ok()?;
    let previo = si_esta("open", &destino, fs::read(&destino)).ok()?;
    let destino = PathBuf::from(destino);
    escribir_atomico(&destino, &icono.datos).ok()?;
    Some((destino, previo))
}

/// `installAppImage`, sin red ni copias: el icono llega ya descargado y la AppImage ya preparada, así que se puede
/// llamar con el lock del registro tomado. Si falla, queda lo que había.
pub fn instalar_appimage(opciones: OpcionesAppImage) -> Result<Instalada, FalloAppImage> {
    instalar_con(opciones, |origen, destino| {
        fs::rename(origen, destino).map_err(|e| fallo_disco("rename", origen, &e))
    })
}

/// `poner` se sustituye en los tests: un fallo con el archivo ya en su sitio no se puede provocar ahí.
fn instalar_con(
    opciones: OpcionesAppImage,
    poner: impl FnOnce(&Path, &Path) -> Result<(), String>,
) -> Result<Instalada, FalloAppImage> {
    let OpcionesAppImage {
        rutas, id, propia, ..
    } = opciones;
    let visto = mirar(rutas, id)?;
    if visto.acceso_ajeno {
        return Err(FalloAppImage::Otro(format!(
            "{}: exists and was not made by gvmarket; not overwriting it",
            visto.acceso
        )));
    }
    // Sin el registro, solo la entrada de menú puede decir que el archivo es nuestro.
    if visto.ambigua {
        return Err(FalloAppImage::Ambiguas {
            actual: visto.actual,
            antigua: visto.antigua,
        });
    }
    let nuestra = visto.actual_nuestra
        && (propia
            || visto
                .texto
                .as_deref()
                .is_some_and(|t| t.contains(&argumento_exec(&visto.actual))));
    if visto.existe_actual && !nuestra {
        return Err(FalloAppImage::Otro(no_es_nuestro(&visto.actual)));
    }
    let (appimage, acceso) = (visto.actual, visto.acceso);
    // La versión anterior se aparta, no se borra, hasta que quien llama confirme.
    let mut previa = Previa {
        respaldo: hermano(Path::new(&appimage), "bak")?,
        habia: false,
        acceso: visto.contenido,
        icono: None,
    };
    // Si no se puede apartar, no hay nada que deshacer: lo que hay se queda.
    crear_carpeta(Path::new(&appimage))?;
    previa.habia = match fs::rename(&appimage, &previa.respaldo) {
        Ok(()) => true,
        Err(error) if error.kind() == ErrorKind::NotFound => false,
        Err(error) => {
            return Err(fallo_disco("rename", Path::new(&appimage), &error).into());
        }
    };
    let puesto = (|| {
        poner(&opciones.archivo.ruta, Path::new(&appimage))?;
        previa.icono = opciones
            .icono
            .and_then(|icono| escribir_icono(rutas, id, icono));
        let icono = previa.icono.as_ref().and_then(|(ruta, _)| ruta.to_str());
        let entrada = entrada_desktop(id, opciones.nombre, &appimage, icono);
        escribir_atomico(Path::new(&acceso), entrada.as_bytes())
    })();
    match puesto {
        Ok(()) => Ok(Instalada {
            sobrante: (propia && visto.antigua_nuestra).then_some(visto.antigua),
            appimage,
            acceso,
            icono_instalado: previa.icono.is_some(),
            previa,
        }),
        Err(error) => Err(FalloAppImage::Otro(
            match previa.reponer(&appimage, &acceso) {
                Ok(()) => error,
                // El error que importa es el primero; el otro dice dónde quedó lo que había.
                Err(otro) => format!("{error}; could not undo: {otro}"),
            },
        )),
    }
}

/// Los dos archivos de un id que no se distinguen: se conservan.
#[derive(Debug, PartialEq, Eq)]
pub struct Conservadas {
    pub actual: String,
    pub antigua: String,
}

/// `removeAppImage`: borra solo lo que determina el id, en los dos sitios, y nunca un archivo que no sea de `gvmarket`
/// (ver `mirar`); el `.desktop` solo con la marca. Lo que falte no es un fallo. Para un id que el registro lista como
/// AppImage.
pub fn quitar_appimage(rutas: &Rutas, id: &str) -> Result<Option<Conservadas>, String> {
    let visto = mirar(rutas, id)?;
    if visto.actual_nuestra {
        borrar(Path::new(&visto.actual))?;
    }
    if visto.antigua_nuestra {
        borrar(Path::new(&visto.antigua))?;
    }
    if visto.contenido.is_some() && !visto.acceso_ajeno {
        borrar(Path::new(&visto.acceso))?;
    }
    quitar_iconos(&rutas.iconos, id)?;
    Ok(visto.ambigua.then_some(Conservadas {
        actual: visto.actual,
        antigua: visto.antigua,
    }))
}

fn quitar_iconos(carpeta: &str, id: &str) -> Result<(), String> {
    let Some(entradas) = si_esta("scandir", carpeta, fs::read_dir(carpeta))? else {
        return Ok(());
    };
    let prefijo = format!("{id}.");
    for entrada in entradas {
        let entrada = entrada.map_err(|e| fallo_disco("scandir", Path::new(carpeta), &e))?;
        let nombre = entrada.file_name();
        let de_este = nombre
            .to_str()
            .and_then(|n| n.strip_prefix(&prefijo))
            .is_some_and(es_extension_icono);
        if de_este {
            borrar(&entrada.path())?;
        }
    }
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use std::collections::HashMap;
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::sync::Mutex;

    use super::*;
    use crate::catalogo::Plataforma;
    use crate::https::dobles::*;
    use crate::rutas::rutas_cliente;

    const ICONO: &str = "https://x.test/i.png";
    const TS: &str = include_str!("../../../src/client/install.ts");

    struct Caso {
        carpeta: Carpeta,
        rutas: Rutas,
        doble: Arc<Doble>,
        serie: std::cell::Cell<u32>,
    }

    impl Caso {
        fn nuevo() -> Self {
            Self::con(Doble::default().con(ICONO, || Ok(bytes(200, b"png"))))
        }

        fn con(doble: Doble) -> Self {
            let carpeta = Carpeta::new();
            let casa = carpeta.0.to_str().unwrap();
            let rutas = rutas_cliente(&HashMap::new(), casa, Plataforma::LinuxX64).unwrap();
            fs::create_dir(carpeta.0.join("tmp")).unwrap();
            Self {
                carpeta,
                rutas,
                doble: Arc::new(doble),
                serie: Default::default(),
            }
        }

        fn descarga(&self, contenido: &str) -> PathBuf {
            self.serie.set(self.serie.get() + 1);
            let archivo = self.carpeta.0.join(format!("tmp/d-{}", self.serie.get()));
            fs::write(&archivo, contenido).unwrap();
            fs::set_permissions(&archivo, fs::Permissions::from_mode(0o600)).unwrap();
            archivo
        }

        fn pedir(
            &self,
            id: &str,
            archivo: &Path,
            icono_url: Option<&str>,
            propia: bool,
        ) -> Result<Instalada, FalloAppImage> {
            let icono = icono_url.and_then(|url| self.icono(url));
            let preparada = preparar_appimage(&self.rutas, id, archivo)?;
            instalar_appimage(self.opciones(id, &preparada, icono.as_ref(), propia))
        }

        fn icono(&self, url: &str) -> Option<Icono> {
            descargar_icono(Arc::clone(&self.doble) as _, url, &AtomicBool::new(false))
        }

        fn opciones<'a>(
            &'a self,
            id: &'a str,
            archivo: &'a Preparada,
            icono: Option<&'a Icono>,
            propia: bool,
        ) -> OpcionesAppImage<'a> {
            OpcionesAppImage {
                rutas: &self.rutas,
                id,
                nombre: "Demo",
                archivo,
                icono,
                propia,
            }
        }

        fn instalar(&self, contenido: &str, propia: bool) -> Instalada {
            self.pedir("demo", &self.descarga(contenido), None, propia)
                .unwrap()
        }

        fn preparada(&self, contenido: &str) -> Preparada {
            preparar_appimage(&self.rutas, "demo", &self.descarga(contenido)).unwrap()
        }

        /// Falla y el temporal ya no está.
        fn falla(&self, propia: bool) -> String {
            let archivo = self.descarga("new");
            let error = self.pedir("demo", &archivo, None, propia).unwrap_err();
            assert!(!archivo.exists(), "{error}");
            error.to_string()
        }

        fn actual(&self) -> String {
            ruta_appimage(&self.rutas, "demo").unwrap()
        }

        fn antigua(&self) -> String {
            ruta_appimage_antigua(&self.rutas, "demo").unwrap()
        }

        fn acceso(&self) -> String {
            ruta_acceso(&self.rutas, "demo").unwrap()
        }

        /// Lo que dejó un `gvmarket` anterior: la AppImage en `~/Applications` y su entrada de menú.
        fn instalacion_antigua(&self) {
            poner(&self.antigua(), "old!");
            poner(&self.acceso(), &self.entrada(&self.antigua()));
        }

        fn entrada(&self, appimage: &str) -> String {
            entrada_desktop("demo", "My Name", appimage, Some("/icons/x.png"))
        }

        fn dos_distintas(&self) {
            poner(&self.antigua(), "mine");
            poner(&self.actual(), "bits");
        }

        fn ambiguas(&self) -> FalloAppImage {
            FalloAppImage::Ambiguas {
                actual: self.actual(),
                antigua: self.antigua(),
            }
        }

        fn intactas(&self) {
            assert_eq!(leido(&self.antigua()), "mine");
            assert_eq!(leido(&self.actual()), "bits");
        }

        /// La entrada de menú es la que dejó `gvmarket`, apuntando a `appimage`.
        fn apunta(&self, appimage: &str) {
            assert_eq!(leido(&self.acceso()), self.entrada(appimage));
        }

        fn nuevas(&self) -> Vec<String> {
            nombres(&self.rutas.aplicaciones)
        }
    }

    fn poner(ruta: &str, contenido: &str) {
        fs::create_dir_all(Path::new(ruta).parent().unwrap()).unwrap();
        fs::write(ruta, contenido).unwrap();
    }

    fn leido(ruta: &str) -> String {
        fs::read_to_string(ruta).unwrap()
    }

    fn esta(ruta: &str) -> bool {
        Path::new(ruta).exists()
    }

    fn modo(ruta: &str) -> u32 {
        fs::metadata(ruta).unwrap().permissions().mode() & 0o777
    }

    fn nombres(carpeta: &str) -> Vec<String> {
        let Ok(entradas) = fs::read_dir(carpeta) else {
            return Vec::new();
        };
        let mut nombres: Vec<String> = entradas
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        nombres.sort();
        nombres
    }

    /// La carpeta sin permiso de escritura mientras corre `trabajo`.
    fn solo_lectura<T>(carpeta: &str, trabajo: impl FnOnce() -> T) -> T {
        fs::set_permissions(carpeta, fs::Permissions::from_mode(0o500)).unwrap();
        let hecho = trabajo();
        fs::set_permissions(carpeta, fs::Permissions::from_mode(0o700)).unwrap();
        hecho
    }

    #[test]
    fn instala_la_appimage_el_acceso_y_el_icono() {
        let c = Caso::nuevo();
        let archivo = c.descarga("new");
        let hecho = c.pedir("demo", &archivo, Some(ICONO), false).unwrap();
        assert!(hecho.icono_instalado);
        assert_eq!((&hecho.appimage, &hecho.acceso), (&c.actual(), &c.acceso()));
        assert_eq!(modo(&c.actual()), 0o755);
        assert!(!archivo.exists());
        let icono = format!("{}/demo.png", c.rutas.iconos);
        assert_eq!(leido(&icono), "png");
        assert_eq!(modo(&icono) & !0o644, 0);
        assert_eq!(modo(&c.acceso()) & !0o644, 0);
        assert_eq!(
            leido(&c.acceso()),
            entrada_desktop("demo", "Demo", &c.actual(), Some(&icono))
        );
    }

    #[test]
    fn sin_icono_si_no_llega_o_no_vale() {
        let grande = "https://x.test/big.svg";
        let mal = "https://x.test/mal.png";
        let c = Caso::con(
            Doble::default()
                .con(grande, || Ok(bytes(200, &vec![0; MAXIMO_ICONO + 1])))
                .con(mal, || Ok(bytes(500, b"x"))),
        );
        for url in [
            grande,
            mal,
            "https://x.test/i.exe",
            "https://x.test/i.exe?n=.png",
            "http://x.test/i.png",
            "nada",
        ] {
            let hecho = c.pedir("demo", &c.descarga("v"), Some(url), true).unwrap();
            assert!(!hecho.icono_instalado, "{url}");
            assert!(!leido(&c.acceso()).contains("Icon="), "{url}");
            hecho.confirmar().unwrap();
        }
        assert!(nombres(&c.rutas.iconos).is_empty());
        // Ni se pide lo que no es png o svg.
        assert_eq!(*c.doble.llamadas.lock().unwrap(), [grande, mal]);
    }

    #[test]
    fn el_icono_vale_hasta_1_mib_y_con_la_extension_en_mayusculas() {
        let url = "https://x.test/I.SVG?v=1";
        let c = Caso::con(Doble::default().con(url, || Ok(bytes(200, &vec![0; MAXIMO_ICONO]))));
        let hecho = c.pedir("demo", &c.descarga("v"), Some(url), false).unwrap();
        assert!(hecho.icono_instalado);
        assert_eq!(nombres(&c.rutas.iconos), ["demo.svg"]);
    }

    #[test]
    fn un_icono_parado_vence_su_plazo() {
        let (envio, recibo) = mpsc::channel::<Result<Vec<u8>, String>>();
        let recibo = Mutex::new(Some(recibo));
        let doble = Doble::default().con(ICONO, move || {
            let recibo = recibo.lock().unwrap().take().expect("una sola petición");
            Ok(respuesta(200, Canal(Mutex::new(recibo))))
        });
        envio.send(Ok(b"medio".to_vec())).unwrap();
        let antes = Instant::now();
        let plazo = Duration::from_millis(100);
        let seguir = AtomicBool::new(false);
        assert_eq!(traer_icono(Arc::new(doble), ICONO, plazo, &seguir), None);
        assert!(antes.elapsed() < Duration::from_secs(5));
        drop(envio);
    }

    #[test]
    fn cancelar_acaba_la_espera_del_icono() {
        let (envio, recibo) = mpsc::channel::<Result<Vec<u8>, String>>();
        let recibo = Mutex::new(Some(recibo));
        let doble = Doble::default().con(ICONO, move || {
            let recibo = recibo.lock().unwrap().take().expect("una sola petición");
            Ok(respuesta(200, Canal(Mutex::new(recibo))))
        });
        let cancelar = Arc::new(AtomicBool::new(false));
        let pulsar = Arc::clone(&cancelar);
        let hilo = thread::spawn(move || {
            thread::sleep(Duration::from_millis(100));
            pulsar.store(true, Ordering::SeqCst);
        });
        let antes = Instant::now();
        assert_eq!(descargar_icono(Arc::new(doble), ICONO, &cancelar), None);
        assert!(antes.elapsed() < Duration::from_secs(5));
        hilo.join().unwrap();
        drop(envio);
    }

    #[test]
    fn el_tope_y_el_plazo_del_icono_son_los_de_ts() {
        assert_eq!(
            (MAXIMO_ICONO, PLAZO_ICONO.as_millis()),
            (1024 * 1024, 30_000)
        );
        for linea in [
            "export const MAX_ICON_BYTES = 1024 * 1024;",
            "export const ICON_TIMEOUT_MS = 30_000;",
        ] {
            assert!(TS.contains(linea), "{linea}");
        }
    }

    // Solo en Linux: con `PATH_MAX`, el nombre del respaldo no cabe y el de la AppImage sí.
    #[cfg(target_os = "linux")]
    #[test]
    fn si_no_se_puede_apartar_la_version_anterior_se_queda() {
        let mut c = Caso::nuevo();
        let mut casa = c.carpeta.0.to_str().unwrap().to_string();
        // `<casa>/Desktop/galivelop-apps` mide 4070.
        while 4047 - casa.len() > 202 {
            casa = format!("{casa}/{}", "a".repeat(200));
        }
        casa = format!("{casa}/{}", "a".repeat(4047 - casa.len() - 1));
        let datos = c.carpeta.0.join("data").to_str().unwrap().to_string();
        let entorno = HashMap::from([("XDG_DATA_HOME".to_string(), datos)]);
        c.rutas = rutas_cliente(&entorno, &casa, Plataforma::LinuxX64).unwrap();
        poner(&c.actual(), "old");
        // El nombre de la preparada tampoco cabe: se da hecha, en otra carpeta.
        let preparada = Preparada {
            ruta: c.descarga("new"),
        };
        let error = instalar_appimage(c.opciones("demo", &preparada, None, true)).unwrap_err();
        let error = error.to_string();
        assert!(error.starts_with("ENAMETOOLONG: "), "{error}");
        assert_eq!(leido(&c.actual()), "old");
        assert!(!esta(&c.acceso()));
    }

    #[test]
    fn preparar_deja_la_descarga_junto_a_su_destino_y_soltarla_la_borra() {
        let c = Caso::nuevo();
        c.instalar("v1", false).confirmar().unwrap();
        let archivo = c.descarga("v2");
        let preparada = preparar_appimage(&c.rutas, "demo", &archivo).unwrap();
        assert!(!archivo.exists());
        assert_eq!(
            preparada.ruta.parent(),
            Some(Path::new(&c.rutas.aplicaciones))
        );
        let ruta = preparada.ruta.to_str().unwrap().to_string();
        assert_eq!((leido(&ruta), modo(&ruta)), ("v2".into(), 0o755));
        assert_eq!(leido(&c.actual()), "v1");
        drop(preparada);
        assert_eq!(c.nuevas(), ["demo.AppImage"]);
    }

    #[test]
    fn si_no_se_puede_preparar_no_queda_ni_la_descarga() {
        let c = Caso::nuevo();
        c.instalar("v1", false).confirmar().unwrap();
        let error = solo_lectura(&c.rutas.aplicaciones, || c.falla(true));
        assert!(error.starts_with("EACCES: "), "{error}");
        assert_eq!(leido(&c.actual()), "v1");
        assert_eq!(c.nuevas(), ["demo.AppImage"]);
    }

    #[test]
    fn confirmar_intenta_borrar_las_dos_cosas_y_dice_las_que_no_pudo() {
        let c = Caso::nuevo();
        c.instalacion_antigua();
        poner(&c.actual(), "old!");
        let hecho = c.instalar("new", true);
        let respaldo = hecho.previa.respaldo.to_str().unwrap().to_string();
        assert!(esta(&respaldo) && esta(&c.antigua()));
        let error = solo_lectura(&c.rutas.aplicaciones, || {
            solo_lectura(&c.rutas.aplicaciones_antiguas, || {
                hecho.confirmar().unwrap_err()
            })
        });
        assert!(error.contains(&respaldo), "{error}");
        assert!(error.contains(&c.antigua()), "{error}");

        // Que no se pueda borrar la copia no deja también la de `~/Applications`.
        let c = Caso::nuevo();
        c.instalacion_antigua();
        poner(&c.actual(), "old!");
        let hecho = c.instalar("new", true);
        solo_lectura(&c.rutas.aplicaciones, || hecho.confirmar().unwrap_err());
        assert!(!esta(&c.antigua()));
    }

    #[test]
    fn un_fallo_con_el_archivo_ya_en_su_sitio_repone_el_anterior() {
        let c = Caso::nuevo();
        c.instalar("v1", false).confirmar().unwrap();
        let preparada = c.preparada("v2");
        let error = instalar_con(
            c.opciones("demo", &preparada, None, true),
            |origen, destino| {
                fs::copy(origen, destino).unwrap();
                Err("boom".to_string())
            },
        )
        .unwrap_err();
        drop(preparada);
        assert_eq!(error.to_string(), "boom");
        assert_eq!(leido(&c.actual()), "v1");
        assert_eq!(c.nuevas(), ["demo.AppImage"]);
    }

    #[test]
    fn si_tampoco_se_puede_reponer_dice_donde_quedo_la_anterior() {
        let c = Caso::nuevo();
        c.instalar("v1", false).confirmar().unwrap();
        let preparada = c.preparada("v2");
        let error = instalar_con(c.opciones("demo", &preparada, None, true), |_, destino| {
            fs::create_dir(destino).unwrap();
            Err("boom".to_string())
        })
        .unwrap_err()
        .to_string();
        let respaldo = c
            .nuevas()
            .into_iter()
            .find(|n| n.ends_with(".bak"))
            .unwrap();
        let respaldo = format!("{}/{respaldo}", c.rutas.aplicaciones);
        assert!(error.starts_with("boom; could not undo: "), "{error}");
        assert!(
            error.ends_with(&format!("the previous version is at {respaldo}")),
            "{error}"
        );
        assert_eq!(leido(&respaldo), "v1");
    }

    #[test]
    fn deshacer_repone_el_icono_anterior_o_quita_el_nuevo() {
        let c = Caso::nuevo();
        let ruta = format!("{}/demo.png", c.rutas.iconos);
        let run = |datos: &str| {
            let icono = Icono {
                datos: datos.into(),
                extension: "png",
            };
            let preparada = c.preparada("v");
            instalar_appimage(c.opciones("demo", &preparada, Some(&icono), true))
        };
        run("one").unwrap().deshacer().unwrap();
        assert!(!esta(&ruta));
        run("one").unwrap().confirmar().unwrap();
        run("two").unwrap().deshacer().unwrap();
        assert_eq!(leido(&ruta), "one");
        // Lo mismo si la propia instalación falla con el icono ya escrito.
        let error = solo_lectura(&c.rutas.accesos, || run("three").unwrap_err().to_string());
        assert!(error.starts_with("EACCES: "), "{error}");
        assert_eq!(leido(&ruta), "one");
    }

    #[test]
    fn una_carpeta_en_el_sitio_de_la_appimage_no_es_nuestra() {
        let c = Caso::nuevo();
        let dentro = format!("{}/mine", c.actual());
        poner(&dentro, "mine");
        assert_eq!(c.falla(true), no_es_nuestro(&c.actual()));
        assert_eq!(c.nuevas(), ["demo.AppImage"]);
        assert_eq!(quitar_appimage(&c.rutas, "demo").unwrap(), None);
        assert_eq!(leido(&dentro), "mine");
    }

    #[test]
    fn actualizar_conserva_un_archivo_ajeno_en_applications() {
        let c = Caso::nuevo();
        c.instalar("v1", false).confirmar().unwrap();
        poner(&c.antigua(), "mine");
        c.instalar("v2", true).confirmar().unwrap();
        assert_eq!(leido(&c.antigua()), "mine");
    }

    #[test]
    fn actualizar_con_las_carpetas_enlazadas_no_borra_la_unica_copia() {
        let c = Caso::nuevo();
        c.instalar("v1", false).confirmar().unwrap();
        symlink(&c.rutas.aplicaciones, &c.rutas.aplicaciones_antiguas).unwrap();
        c.instalar("v2", true).confirmar().unwrap();
        assert_eq!(leido(&c.actual()), "v2");
    }

    #[test]
    fn un_fallo_al_mudar_con_las_carpetas_enlazadas_no_borra_la_unica_copia() {
        let c = Caso::nuevo();
        poner(&c.actual(), "old!");
        symlink(&c.rutas.aplicaciones, &c.rutas.aplicaciones_antiguas).unwrap();
        poner(&c.acceso(), &c.entrada(&c.antigua()));
        let error = solo_lectura(&c.rutas.accesos, || {
            migrar_appimage(&c.rutas, "demo").unwrap_err().to_string()
        });
        assert!(error.starts_with("EACCES: "), "{error}");
        assert_eq!(leido(&c.actual()), "old!");
    }

    #[test]
    fn no_pisa_un_acceso_ajeno() {
        let c = Caso::nuevo();
        poner(&c.actual(), "old");
        poner(&c.acceso(), "[Desktop Entry]\nName=Mine\n");
        assert_eq!(
            c.falla(true),
            format!(
                "{}: exists and was not made by gvmarket; not overwriting it",
                c.acceso()
            )
        );
        assert_eq!(leido(&c.actual()), "old");
        assert_eq!(leido(&c.acceso()), "[Desktop Entry]\nName=Mine\n");
    }

    #[test]
    fn no_pisa_una_appimage_ajena_salvo_que_la_liste_el_registro() {
        let c = Caso::nuevo();
        poner(&c.actual(), "mine");
        assert_eq!(c.falla(false), no_es_nuestro(&c.actual()));
        assert_eq!(leido(&c.actual()), "mine");
        assert!(!esta(&c.acceso()));
        c.instalar("new", true).confirmar().unwrap();
        assert_eq!(leido(&c.actual()), "new");
    }

    #[test]
    fn la_entrada_de_menu_basta_para_sustituir_y_no_queda_respaldo() {
        let c = Caso::nuevo();
        c.instalar("v1", false).confirmar().unwrap();
        c.instalar("v2", false).confirmar().unwrap();
        assert_eq!(leido(&c.actual()), "v2");
        assert_eq!(c.nuevas(), ["demo.AppImage"]);
    }

    #[test]
    fn deshacer_repone_lo_anterior_o_quita_todo() {
        let c = Caso::nuevo();
        c.instalar("v1", false).deshacer().unwrap();
        assert!(!esta(&c.actual()) && !esta(&c.acceso()));
        c.instalar("v1", false).confirmar().unwrap();
        let antes = leido(&c.acceso());
        c.instalar("v2", true).deshacer().unwrap();
        assert_eq!(leido(&c.actual()), "v1");
        assert_eq!(leido(&c.acceso()), antes);
        assert_eq!(c.nuevas(), ["demo.AppImage"]);
    }

    #[test]
    fn un_fallo_al_colocar_o_al_escribir_el_acceso_repone_lo_anterior() {
        let c = Caso::nuevo();
        c.instalar("v1", false).confirmar().unwrap();
        let antes = leido(&c.acceso());
        let repuesto = |c: &Caso| {
            assert_eq!(leido(&c.actual()), "v1");
            assert_eq!(leido(&c.acceso()), antes);
            assert_eq!(c.nuevas(), ["demo.AppImage"]);
        };
        // El temporal desapareció.
        let error = c
            .pedir("demo", &c.carpeta.0.join("tmp/no"), None, true)
            .unwrap_err()
            .to_string();
        assert!(
            error.starts_with("ENOENT: ") && error.contains("chmod"),
            "{error}"
        );
        repuesto(&c);
        let error = solo_lectura(&c.rutas.accesos, || c.falla(true));
        assert!(
            error.starts_with("EACCES: ") && error.contains("write"),
            "{error}"
        );
        repuesto(&c);
    }

    #[test]
    fn un_id_no_valido_se_rechaza_y_borra_el_temporal() {
        let c = Caso::nuevo();
        let archivo = c.descarga("new");
        let error = c.pedir("../x", &archivo, None, false).unwrap_err();
        assert_eq!(error.to_string(), "'../x': not a valid product id");
        assert!(!archivo.exists());
    }

    #[test]
    fn confirmar_quita_la_copia_antigua_solo_si_la_lista_el_registro() {
        let c = Caso::nuevo();
        c.instalacion_antigua();
        let hecho = c.instalar("new", false);
        assert!(esta(&c.antigua()));
        hecho.confirmar().unwrap();
        assert!(esta(&c.antigua()));

        let c = Caso::nuevo();
        c.instalacion_antigua();
        let hecho = c.instalar("new", true);
        assert!(esta(&c.antigua()), "solo al confirmar");
        hecho.confirmar().unwrap();
        assert!(!esta(&c.antigua()));
        assert_eq!(leido(&c.actual()), "new");

        let c = Caso::nuevo();
        c.instalacion_antigua();
        c.instalar("new", true).deshacer().unwrap();
        assert_eq!(leido(&c.antigua()), "old!");
        c.apunta(&c.antigua());
        assert!(c.nuevas().is_empty());
    }

    #[test]
    fn con_la_instalacion_antigua_no_pisa_un_archivo_ajeno_en_la_carpeta_nueva() {
        let c = Caso::nuevo();
        c.instalacion_antigua();
        poner(&c.actual(), "mine");
        assert_eq!(c.falla(true), no_es_nuestro(&c.actual()));
        assert_eq!(leido(&c.actual()), "mine");
        c.apunta(&c.antigua());
    }

    #[test]
    fn dos_copias_distintas_sin_entrada_de_menu_no_se_tocan() {
        let c = Caso::nuevo();
        c.dos_distintas();
        let archivo = c.descarga("new");
        let fallo = c.pedir("demo", &archivo, None, true).unwrap_err();
        assert_eq!(fallo, c.ambiguas());
        assert_eq!(
            fallo.to_string(),
            format!(
                "{}, {}: cannot tell which one gvmarket installed; neither was touched",
                c.actual(),
                c.antigua()
            )
        );
        assert!(!archivo.exists());
        assert_eq!(migrar_appimage(&c.rutas, "demo").unwrap_err(), c.ambiguas());
        c.intactas();
        assert_eq!(
            quitar_appimage(&c.rutas, "demo").unwrap(),
            Some(Conservadas {
                actual: c.actual(),
                antigua: c.antigua()
            })
        );
        c.intactas();
    }

    #[test]
    fn un_acceso_que_no_es_utf8_no_rompe_y_se_repone_byte_a_byte() {
        let c = Caso::nuevo();
        fs::create_dir_all(&c.rutas.accesos).unwrap();
        fs::write(c.acceso(), b"Name=\xff\n").unwrap();
        assert!(c.falla(true).contains("was not made by gvmarket"));
        let propio = b"[Desktop Entry]\nName=\xff\nX-Gvmarket-Id=demo\n";
        fs::write(c.acceso(), propio).unwrap();
        c.instalar("new", false).deshacer().unwrap();
        assert_eq!(fs::read(c.acceso()).unwrap(), propio);
    }

    #[test]
    fn muda_la_instalacion_antigua_y_una_segunda_vez_no_hace_nada() {
        let c = Caso::nuevo();
        c.instalacion_antigua();
        fs::set_permissions(c.antigua(), fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(
            migrar_appimage(&c.rutas, "demo").unwrap(),
            Some(Migrada {
                desde: c.antigua(),
                hasta: c.actual()
            })
        );
        assert_eq!(leido(&c.actual()), "old!");
        assert!(!esta(&c.antigua()) && esta(&c.rutas.aplicaciones_antiguas));
        c.apunta(&c.actual());
        assert_eq!(c.nuevas(), ["demo.AppImage"]);
        assert_eq!(nombres(&c.rutas.accesos), ["gvmarket-demo.desktop"]);
        assert_eq!(migrar_appimage(&c.rutas, "demo").unwrap(), None);
    }

    #[test]
    fn sin_nada_antiguo_o_con_un_enlace_no_muda() {
        let c = Caso::nuevo();
        assert_eq!(migrar_appimage(&c.rutas, "demo").unwrap(), None);
        poner(&c.acceso(), &c.entrada(&c.antigua()));
        assert_eq!(migrar_appimage(&c.rutas, "demo").unwrap(), None);
        // `gvmarket` solo deja archivos normales: un enlace no es suyo.
        let otro = c.carpeta.0.join("otro");
        fs::write(&otro, "mine").unwrap();
        fs::create_dir_all(&c.rutas.aplicaciones_antiguas).unwrap();
        symlink(&otro, c.antigua()).unwrap();
        assert_eq!(migrar_appimage(&c.rutas, "demo").unwrap(), None);
        quitar_appimage(&c.rutas, "demo").unwrap();
        assert!(fs::symlink_metadata(c.antigua()).is_ok());
    }

    #[test]
    fn muda_sin_entrada_de_menu_y_cambia_el_primer_exec_si_no_la_nombra() {
        let c = Caso::nuevo();
        poner(&c.antigua(), "old!");
        assert!(migrar_appimage(&c.rutas, "demo").unwrap().is_some());
        assert!(!esta(&c.acceso()));

        let c = Caso::nuevo();
        poner(&c.antigua(), "old!");
        poner(&c.acceso(), "Exec=/a %U\nExec=/b\nX-Gvmarket-Id=demo\n");
        assert!(migrar_appimage(&c.rutas, "demo").unwrap().is_some());
        assert_eq!(
            leido(&c.acceso()),
            format!(
                "Exec={}\nExec=/b\nX-Gvmarket-Id=demo\n",
                argumento_exec(&c.actual())
            )
        );
    }

    #[test]
    fn termina_una_mudanza_cortada() {
        let c = Caso::nuevo();
        c.instalacion_antigua();
        poner(&c.actual(), "old!");
        assert!(migrar_appimage(&c.rutas, "demo").unwrap().is_some());
        assert!(!esta(&c.antigua()));
        c.apunta(&c.actual());
    }

    #[test]
    fn la_mudanza_nunca_pisa_un_archivo_o_un_acceso_ajenos() {
        let c = Caso::nuevo();
        c.instalacion_antigua();
        poner(&c.actual(), "mine");
        let error = migrar_appimage(&c.rutas, "demo").unwrap_err().to_string();
        assert_eq!(error, no_es_nuestro(&c.actual()));
        assert_eq!(leido(&c.actual()), "mine");
        assert_eq!(leido(&c.antigua()), "old!");
        c.apunta(&c.antigua());

        let c = Caso::nuevo();
        poner(&c.antigua(), "old!");
        let ajeno = format!("Exec={}\n", argumento_exec(&c.antigua()));
        poner(&c.acceso(), &ajeno);
        let error = migrar_appimage(&c.rutas, "demo").unwrap_err().to_string();
        assert_eq!(
            error,
            format!(
                "{}: exists and was not made by gvmarket; not moving {}",
                c.acceso(),
                c.antigua()
            )
        );
        assert_eq!(leido(&c.acceso()), ajeno);
        assert!(esta(&c.antigua()) && c.nuevas().is_empty());
    }

    fn sin_enlaces(_: &Path, _: &Path) -> io::Result<()> {
        Err(ErrorKind::CrossesDevices.into())
    }

    #[test]
    fn muda_entre_dispositivos_sin_dejar_temporales() {
        let c = Caso::nuevo();
        c.instalacion_antigua();
        assert!(migrar_con(&c.rutas, "demo", sin_enlaces).unwrap().is_some());
        assert_eq!(leido(&c.actual()), "old!");
        assert_eq!(modo(&c.actual()), 0o755);
        assert_eq!(c.nuevas(), ["demo.AppImage"]);
        assert!(!esta(&c.antigua()));
    }

    #[test]
    fn duplicar_se_niega_si_el_destino_aparece() {
        let c = Caso::nuevo();
        poner(&c.antigua(), "old!");
        poner(&c.actual(), "mine");
        let error = duplicar(&c.antigua(), &c.actual(), |a, b| fs::hard_link(a, b)).unwrap_err();
        assert_eq!(error, no_es_nuestro(&c.actual()));
        assert_eq!(leido(&c.actual()), "mine");
    }

    #[test]
    fn un_fallo_al_mudar_deja_funcionando_la_instalacion_antigua() {
        type Enlazar = fn(&Path, &Path) -> io::Result<()>;
        let enlaces: [Enlazar; 2] = [|a, b| fs::hard_link(a, b), sin_enlaces];
        for enlazar in enlaces {
            let c = Caso::nuevo();
            c.instalacion_antigua();
            let error = solo_lectura(&c.rutas.accesos, || {
                migrar_con(&c.rutas, "demo", enlazar)
                    .unwrap_err()
                    .to_string()
            });
            assert!(error.starts_with("EACCES: "), "{error}");
            assert_eq!(leido(&c.antigua()), "old!");
            c.apunta(&c.antigua());
            assert!(c.nuevas().is_empty());
        }
    }

    #[test]
    fn no_borra_la_unica_copia_si_una_carpeta_enlaza_a_la_otra() {
        let c = Caso::nuevo();
        poner(&c.actual(), "old!");
        symlink(&c.rutas.aplicaciones, &c.rutas.aplicaciones_antiguas).unwrap();
        poner(&c.acceso(), &c.entrada(&c.antigua()));
        assert!(migrar_appimage(&c.rutas, "demo").unwrap().is_some());
        assert_eq!(leido(&c.actual()), "old!");
        c.apunta(&c.actual());
    }

    #[test]
    fn un_archivo_puesto_despues_en_applications_se_queda() {
        let c = Caso::nuevo();
        c.instalacion_antigua();
        migrar_appimage(&c.rutas, "demo").unwrap();
        poner(&c.antigua(), "mine");
        assert_eq!(migrar_appimage(&c.rutas, "demo").unwrap(), None);
        assert_eq!(quitar_appimage(&c.rutas, "demo").unwrap(), None);
        assert_eq!(leido(&c.antigua()), "mine");
        assert!(!esta(&c.actual()) && !esta(&c.acceso()));
    }

    #[test]
    fn quita_solo_lo_que_determina_el_id() {
        let c = Caso::nuevo();
        for id in ["demo", "demo-two"] {
            let hecho = c.pedir(id, &c.descarga("v"), Some(ICONO), false).unwrap();
            hecho.confirmar().unwrap();
        }
        for nombre in ["demo.svg", "demo.toolong", "demo.PNG", "demo.a.b"] {
            poner(&format!("{}/{nombre}", c.rutas.iconos), "x");
        }
        assert_eq!(quitar_appimage(&c.rutas, "demo").unwrap(), None);
        assert!(!esta(&c.actual()) && !esta(&c.acceso()));
        assert_eq!(
            nombres(&c.rutas.iconos),
            ["demo-two.png", "demo.PNG", "demo.a.b", "demo.toolong"]
        );
        assert_eq!(c.nuevas(), ["demo-two.AppImage"]);
        assert_eq!(nombres(&c.rutas.accesos), ["gvmarket-demo-two.desktop"]);
    }

    #[test]
    fn quitar_conserva_un_acceso_ajeno_y_no_falla_si_no_hay_nada() {
        let c = Caso::nuevo();
        assert_eq!(quitar_appimage(&c.rutas, "demo").unwrap(), None);
        poner(&c.acceso(), "[Desktop Entry]\nName=Mine\n");
        quitar_appimage(&c.rutas, "demo").unwrap();
        assert!(esta(&c.acceso()));
    }

    #[test]
    fn quitar_borra_la_copia_antigua_y_conserva_la_ajena_de_la_carpeta_nueva() {
        let c = Caso::nuevo();
        c.instalacion_antigua();
        poner(&c.actual(), "mine");
        assert_eq!(quitar_appimage(&c.rutas, "demo").unwrap(), None);
        assert!(!esta(&c.antigua()) && !esta(&c.acceso()));
        assert_eq!(leido(&c.actual()), "mine");
    }
}
