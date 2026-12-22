//! Descarga un asset a un temporal privado comprobando tamaño y sha256 según llegan los bytes
//! (`src/client/download.ts`).

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, SyncSender};
use std::thread;
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

use crate::catalogo::Activo;
use crate::https::{Transporte, https_get};

/// Se abandona cuando no llega ningún byte en este tiempo.
pub const INACTIVIDAD: Duration = Duration::from_secs(30);
/// El error de una descarga cancelada (el `AbortError` de `gvmarket`).
pub const CANCELADA: &str = "This operation was aborted";
/// Cada cuánto se mira la cancelación mientras no llega nada.
const SONDEO: Duration = Duration::from_millis(50);
const BLOQUE: usize = 64 * 1024;

/// Recibe los bytes escritos y el total del catálogo.
pub type Progreso = Box<dyn FnMut(u64, u64) + Send>;

pub struct OpcionesDescarga {
    /// Carpeta del temporal; se crea si falta.
    pub carpeta: PathBuf,
    /// Máximo entre bloques, no total.
    pub inactividad: Duration,
    pub cancelar: Arc<AtomicBool>,
    pub progreso: Option<Progreso>,
}

impl OpcionesDescarga {
    pub fn en(carpeta: impl Into<PathBuf>) -> Self {
        Self {
            carpeta: carpeta.into(),
            inactividad: INACTIVIDAD,
            cancelar: Arc::default(),
            progreso: None,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Descargado {
    /// El temporal, de nombre aleatorio.
    pub archivo: PathBuf,
    /// Había una sha256 publicada y coincide; si no, solo se comprobó el tamaño.
    pub verificado: bool,
    /// La de los bytes recibidos, en hexadecimal: con ella se nota si otro proceso cambia luego el archivo.
    pub sha256: String,
}

enum Mensaje {
    Bloque(Vec<u8>),
    Fin,
    Fallo(String),
}

/// Pide y lee en un hilo aparte: `ureq` lee bloqueando, y quien escribe tiene que poder cancelar y medir la
/// inactividad. El hilo no toca el disco. Si se le abandona, termina en el siguiente envío (ya no hay quien reciba)
/// o, si está parado leyendo, cuando vence el plazo por lectura de `TransporteUreq` (30 s;
/// un servidor que gotea bytes sin completar un registro TLS lo alarga, aunque quien llama ya haya salido).
fn pedir(
    transporte: &dyn Transporte,
    url: &str,
    envio: &SyncSender<Mensaje>,
) -> Result<(), String> {
    let mut respuesta = https_get(transporte, url)?;
    if !respuesta.correcta() {
        return Err(format!("{url}: HTTP {}", respuesta.estado));
    }
    if matches!(respuesta.estado, 204 | 205) {
        return Err(format!("{url}: empty response"));
    }
    let mut bufer = vec![0; BLOQUE];
    loop {
        let mensaje = match respuesta.cuerpo.read(&mut bufer) {
            Ok(0) => Mensaje::Fin,
            Ok(n) => Mensaje::Bloque(bufer[..n].to_vec()),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(format!("{url}: {e}")),
        };
        let fin = matches!(mensaje, Mensaje::Fin);
        if envio.send(mensaje).is_err() || fin {
            return Ok(());
        }
    }
}

/// Borra el temporal salvo que la descarga acabe bien.
pub(crate) struct Temporal<'a> {
    pub(crate) ruta: &'a Path,
    pub(crate) conservar: bool,
}

impl Drop for Temporal<'_> {
    fn drop(&mut self) {
        if !self.conservar {
            let _ = fs::remove_file(self.ruta);
        }
    }
}

fn en_hex(huella: Sha256) -> String {
    huella
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// La sha256 de `ruta` en hexadecimal, leída por bloques: `deb` y `nsis` la repiten justo antes de ejecutar.
pub(crate) fn sha256_archivo(ruta: &Path) -> Result<String, String> {
    let en_disco = |e: io::Error| format!("{}: {e}", ruta.display());
    let mut archivo = File::open(ruta).map_err(en_disco)?;
    let mut huella = Sha256::new();
    let mut bufer = vec![0; BLOQUE];
    loop {
        match archivo.read(&mut bufer) {
            Ok(0) => return Ok(en_hex(huella)),
            Ok(n) => huella.update(&bufer[..n]),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(en_disco(e)),
        }
    }
}

fn crear_privado(ruta: &Path) -> io::Result<File> {
    let mut opciones = OpenOptions::new();
    opciones.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opciones, 0o600);
    opciones.open(ruta)
}

pub fn descargar_activo(
    transporte: Arc<dyn Transporte>,
    activo: &Activo,
    mut opciones: OpcionesDescarga,
) -> Result<Descargado, String> {
    let carpeta = &opciones.carpeta;
    fs::create_dir_all(carpeta).map_err(|e| format!("{}: {e}", carpeta.display()))?;
    let ruta = carpeta.join(format!(
        "gvmarket-{}.part",
        crate::aleatorio::hex_aleatorio(12)?
    ));
    let cancelada = || opciones.cancelar.load(Ordering::SeqCst);
    if cancelada() {
        return Err(CANCELADA.to_string());
    }

    let (envio, recibo) = mpsc::sync_channel(4);
    let url = activo.url.clone();
    thread::spawn(move || {
        if let Err(e) = pedir(transporte.as_ref(), &url, &envio) {
            let _ = envio.send(Mensaje::Fallo(e));
        }
    });

    // El orden importa: `archivo` se suelta (se cierra) antes de que `temporal` borre, que Windows lo exige.
    let mut temporal = Temporal {
        ruta: &ruta,
        conservar: false,
    };
    let en_disco = |e: io::Error| format!("{}: {e}", ruta.display());
    let mut archivo: Option<File> = None;
    let mut huella = Sha256::new();
    let mut bytes: u64 = 0;
    let mut ultimo = Instant::now();
    loop {
        if cancelada() {
            return Err(CANCELADA.to_string());
        }
        let resto = opciones.inactividad.saturating_sub(ultimo.elapsed());
        match recibo.recv_timeout(resto.min(SONDEO)) {
            Ok(Mensaje::Bloque(bloque)) => {
                bytes += bloque.len() as u64;
                if bytes > activo.size {
                    return Err(format!(
                        "{}: larger than the {} bytes the catalog says",
                        activo.name, activo.size
                    ));
                }
                huella.update(&bloque);
                let destino = match &mut archivo {
                    Some(a) => a,
                    None => archivo.insert(crear_privado(&ruta).map_err(en_disco)?),
                };
                destino.write_all(&bloque).map_err(en_disco)?;
                if let Some(progreso) = &mut opciones.progreso {
                    progreso(bytes, activo.size);
                }
                ultimo = Instant::now();
            }
            Ok(Mensaje::Fin) => break,
            Ok(Mensaje::Fallo(e)) => return Err(e),
            Err(RecvTimeoutError::Timeout) => {
                if ultimo.elapsed() >= opciones.inactividad {
                    return Err(format!(
                        "{}: no data for {} ms",
                        activo.url,
                        opciones.inactividad.as_millis()
                    ));
                }
            }
            Err(RecvTimeoutError::Disconnected) => {
                return Err(format!("{}: download interrupted", activo.url));
            }
        }
    }
    // Un asset de cero bytes no trae bloques y también deja su archivo.
    if archivo.is_none() {
        archivo = Some(crear_privado(&ruta).map_err(en_disco)?);
    }
    drop(archivo);
    if bytes != activo.size {
        return Err(format!(
            "{}: {bytes} bytes, the catalog says {}",
            activo.name, activo.size
        ));
    }
    let publicada = activo.sha256.as_deref().filter(|s| !s.is_empty());
    let calculada = en_hex(huella);
    if publicada.is_some_and(|s| s != calculada) {
        return Err(format!(
            "{}: sha256 does not match the catalog",
            activo.name
        ));
    }
    temporal.conservar = true;
    let verificado = publicada.is_some();
    drop(temporal);
    Ok(Descargado {
        archivo: ruta,
        verificado,
        sha256: calculada,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::https::dobles::*;
    use std::sync::Mutex;
    use std::sync::mpsc::Sender;

    const CUERPO: &[u8] = b"hello appimage";
    // `sha256sum` de `CUERPO`.
    const SHA: &str = "720674d0cdee0b3b8c2271046d58ae205640e0ca9e74c0ccfa3962a2e8ac7c00";
    const URL: &str = "https://example.com/a";

    fn activo() -> Activo {
        Activo {
            name: "../evil.AppImage".to_string(),
            url: URL.to_string(),
            size: CUERPO.len() as u64,
            sha256: Some(SHA.to_string()),
        }
    }

    fn sirve(estado: u16, datos: &'static [u8]) -> Arc<Doble> {
        Arc::new(Doble::default().con(URL, move || Ok(bytes(estado, datos))))
    }

    /// Un cuerpo al que el test va mandando trozos.
    fn a_trozos() -> (Arc<Doble>, Sender<Result<Vec<u8>, String>>) {
        let (envio, recibo) = mpsc::channel();
        let recibo = Mutex::new(Some(recibo));
        let doble = Doble::default().con(URL, move || {
            let recibo = recibo.lock().unwrap().take().expect("una sola petición");
            Ok(respuesta(200, Canal(Mutex::new(recibo))))
        });
        (Arc::new(doble), envio)
    }

    /// Falla con ese mensaje y sin dejar temporal.
    fn falla(doble: Arc<Doble>, activo: &Activo, opciones: OpcionesDescarga) -> String {
        let carpeta = opciones.carpeta.clone();
        let error = descargar_activo(doble, activo, opciones).unwrap_err();
        assert_eq!(fs::read_dir(carpeta).unwrap().count(), 0, "{error}");
        error
    }

    #[test]
    fn escribe_un_temporal_privado_de_nombre_aleatorio_y_verificado() {
        let carpeta = Carpeta::new();
        let dentro = carpeta.0.join("no/estaba");
        let visto: Arc<Mutex<Vec<(u64, u64)>>> = Arc::default();
        let apunta = Arc::clone(&visto);
        let mut opciones = OpcionesDescarga::en(&dentro);
        opciones.progreso = Some(Box::new(move |b, t| apunta.lock().unwrap().push((b, t))));
        let hecho = descargar_activo(sirve(200, CUERPO), &activo(), opciones).unwrap();
        assert!(hecho.verificado);
        assert_eq!(hecho.sha256, SHA);
        assert_eq!(fs::read(&hecho.archivo).unwrap(), CUERPO);
        assert_eq!(hecho.archivo.parent(), Some(dentro.as_path()));
        let nombre = hecho.archivo.file_name().unwrap().to_str().unwrap();
        let azar = nombre
            .strip_prefix("gvmarket-")
            .and_then(|n| n.strip_suffix(".part"))
            .expect("nombre");
        assert_eq!(azar.len(), 24);
        assert!(azar.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_eq!(*visto.lock().unwrap(), [(14, 14)]);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let modo = fs::metadata(&hecho.archivo).unwrap().permissions().mode();
            assert_eq!(modo & 0o777, 0o600);
        }
    }

    #[test]
    fn la_sha256_de_un_archivo_es_la_de_todos_sus_bloques() {
        let carpeta = Carpeta::new();
        let ruta = carpeta.0.join("a");
        assert!(sha256_archivo(&ruta).is_err());
        fs::write(&ruta, CUERPO).unwrap();
        assert_eq!(sha256_archivo(&ruta).unwrap(), SHA);
        // `head -c 200000 /dev/zero | sha256sum`: más de tres bloques.
        fs::write(&ruta, vec![0; 200_000]).unwrap();
        assert_eq!(
            sha256_archivo(&ruta).unwrap(),
            "4cbbd9be0cba685835755f827758705db5a413c5494c34262cd25946a73e7582"
        );
    }

    #[test]
    fn sin_sha256_no_queda_verificado() {
        let carpeta = Carpeta::new();
        let sin = Activo {
            sha256: None,
            ..activo()
        };
        let opciones = OpcionesDescarga::en(&carpeta.0);
        let hecho = descargar_activo(sirve(200, CUERPO), &sin, opciones).unwrap();
        assert!(!hecho.verificado);
        assert_eq!(hecho.sha256, SHA);
    }

    #[test]
    fn un_activo_de_cero_bytes_deja_su_archivo_vacio() {
        let carpeta = Carpeta::new();
        let vacio = Activo {
            size: 0,
            sha256: None,
            ..activo()
        };
        let opciones = OpcionesDescarga::en(&carpeta.0);
        let hecho = descargar_activo(sirve(200, b""), &vacio, opciones).unwrap();
        assert_eq!(fs::read(hecho.archivo).unwrap(), b"");
    }

    #[test]
    fn sha256_tamano_y_estado_que_no_cuadran() {
        let carpeta = Carpeta::new();
        let opciones = || OpcionesDescarga::en(&carpeta.0);
        let mal = Activo {
            sha256: Some("a".repeat(64)),
            ..activo()
        };
        assert_eq!(
            falla(sirve(200, CUERPO), &mal, opciones()),
            "../evil.AppImage: sha256 does not match the catalog"
        );
        let corto = Activo {
            size: 3,
            ..activo()
        };
        assert_eq!(
            falla(sirve(200, CUERPO), &corto, opciones()),
            "../evil.AppImage: larger than the 3 bytes the catalog says"
        );
        let largo = Activo {
            size: 100,
            ..activo()
        };
        assert_eq!(
            falla(sirve(200, CUERPO), &largo, opciones()),
            "../evil.AppImage: 14 bytes, the catalog says 100"
        );
        assert_eq!(
            falla(sirve(404, b"no"), &activo(), opciones()),
            "https://example.com/a: HTTP 404"
        );
        assert_eq!(
            falla(sirve(204, b""), &activo(), opciones()),
            "https://example.com/a: empty response"
        );
        let http = Doble::default().con(URL, || Ok(redireccion(302, "http://example.com/a")));
        assert_eq!(
            falla(Arc::new(http), &activo(), opciones()),
            "https://example.com/a: redirected to a URL that is not https"
        );
    }

    #[test]
    fn corta_en_cuanto_pasa_del_tamano_sin_esperar_al_final() {
        let carpeta = Carpeta::new();
        let (doble, envio) = a_trozos();
        envio.send(Ok(b"hola".to_vec())).unwrap();
        let corto = Activo {
            size: 3,
            ..activo()
        };
        // El cuerpo no acaba: solo se sale por el tamaño.
        let error = falla(doble, &corto, OpcionesDescarga::en(&carpeta.0));
        assert!(error.contains("larger than the 3 bytes"), "{error}");
    }

    #[test]
    fn un_error_de_lectura_a_mitad_borra_el_temporal() {
        let carpeta = Carpeta::new();
        let (doble, envio) = a_trozos();
        envio.send(Ok(b"hel".to_vec())).unwrap();
        envio.send(Err("connection reset".to_string())).unwrap();
        assert_eq!(
            falla(doble, &activo(), OpcionesDescarga::en(&carpeta.0)),
            "https://example.com/a: connection reset"
        );
    }

    #[test]
    fn un_cuerpo_que_se_cuelga_caduca_por_inactividad() {
        let carpeta = Carpeta::new();
        let (doble, envio) = a_trozos();
        envio.send(Ok(b"hel".to_vec())).unwrap();
        let mut opciones = OpcionesDescarga::en(&carpeta.0);
        opciones.inactividad = Duration::from_millis(80);
        assert_eq!(
            falla(doble, &activo(), opciones),
            "https://example.com/a: no data for 80 ms"
        );
    }

    #[test]
    fn una_descarga_que_avanza_no_caduca_aunque_tarde_mas_que_la_inactividad() {
        let carpeta = Carpeta::new();
        let (doble, envio) = a_trozos();
        envio.send(Ok(CUERPO[..1].to_vec())).unwrap();
        let mut opciones = OpcionesDescarga::en(&carpeta.0);
        opciones.inactividad = Duration::from_millis(500);
        let mut enviados = 1;
        // Cada bloque escrito tarda 100 ms y pide el siguiente: 1,4 s en total.
        opciones.progreso = Some(Box::new(move |_, _| {
            thread::sleep(Duration::from_millis(100));
            if let Some(byte) = CUERPO.get(enviados) {
                envio.send(Ok(vec![*byte])).unwrap();
                enviados += 1;
            } else {
                envio.send(Ok(Vec::new())).unwrap();
            }
        }));
        assert!(descargar_activo(doble, &activo(), opciones).is_ok());
    }

    #[test]
    fn cancelada_antes_no_pide_nada() {
        let carpeta = Carpeta::new();
        let doble = sirve(200, CUERPO);
        let opciones = OpcionesDescarga::en(&carpeta.0);
        opciones.cancelar.store(true, Ordering::SeqCst);
        assert_eq!(falla(Arc::clone(&doble), &activo(), opciones), CANCELADA);
        assert!(doble.llamadas.lock().unwrap().is_empty());
    }

    #[test]
    fn cancelada_durante_borra_el_temporal() {
        let carpeta = Carpeta::new();
        let (doble, envio) = a_trozos();
        envio.send(Ok(b"hel".to_vec())).unwrap();
        let mut opciones = OpcionesDescarga::en(&carpeta.0);
        let cancelar = Arc::clone(&opciones.cancelar);
        let dentro = carpeta.0.clone();
        opciones.progreso = Some(Box::new(move |_, _| {
            assert_eq!(fs::read_dir(&dentro).unwrap().count(), 1);
            let cancelar = Arc::clone(&cancelar);
            // Se cancela con el cuerpo ya parado, desde fuera.
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(80));
                cancelar.store(true, Ordering::SeqCst);
            });
        }));
        assert_eq!(falla(doble, &activo(), opciones), CANCELADA);
        drop(envio);
    }
}
