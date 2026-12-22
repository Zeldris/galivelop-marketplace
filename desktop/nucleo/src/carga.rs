//! Lee el catálogo de una URL https o de un archivo (`loadCatalog` y `read` de `src/client/catalog.ts`).

use std::fs;
use std::io::{self, Read};
use std::sync::Arc;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use crate::catalogo::{Catalogo, DEFAULT_CATALOG_URL, MAX_CATALOG_BYTES, parsear_catalogo_texto};
use crate::https::{Transporte, https_get};

/// La dirección del catálogo publicado.
pub const URL_CATALOGO: &str = DEFAULT_CATALOG_URL;
/// Plazo total para traer el catálogo.
const PLAZO: Duration = Duration::from_secs(30);

/// El catálogo de `origen` (URL https o archivo), validado; si no, falla con el motivo.
pub fn cargar_catalogo(transporte: Arc<dyn Transporte>, origen: &str) -> Result<Catalogo, String> {
    cargar_con_plazo(transporte, origen, PLAZO)
}

fn cargar_con_plazo(
    transporte: Arc<dyn Transporte>,
    origen: &str,
    plazo: Duration,
) -> Result<Catalogo, String> {
    let texto = if origen.starts_with("https://") {
        traer(transporte, origen, plazo)?
    } else {
        leer_archivo(origen)?
    };
    parsear_catalogo_texto(&texto).map_err(|e| format!("catalog {origen}: {e}"))
}

fn leer_archivo(origen: &str) -> Result<String, String> {
    if origen.is_empty() || origen.contains("://") {
        return Err(format!("catalog '{origen}': not a file or an https URL"));
    }
    let datos = fs::read(origen).map_err(|e| {
        // El código que da Node.
        let codigo = match e.kind() {
            io::ErrorKind::NotFound => "ENOENT",
            io::ErrorKind::PermissionDenied => "EACCES",
            io::ErrorKind::IsADirectory => "EISDIR",
            io::ErrorKind::NotADirectory => "ENOTDIR",
            _ => "error",
        };
        format!("catalog {origen}: cannot read the file ({codigo})")
    })?;
    Ok(String::from_utf8_lossy(&datos).into_owned())
}

/// El plazo es total, así que se pide en un hilo. Si se le abandona, deja de leer en el primer bloque que llegue
/// pasado el plazo o, si está parado, cuando vence el plazo por lectura del transporte.
fn traer(transporte: Arc<dyn Transporte>, url: &str, plazo: Duration) -> Result<String, String> {
    let caducado = format!("catalog {url}: The operation was aborted due to timeout");
    let limite = Instant::now() + plazo;
    let (envio, recibo) = mpsc::channel();
    let (url, tarde) = (url.to_string(), caducado.clone());
    thread::spawn(move || {
        let _ = envio.send(pedir(transporte.as_ref(), &url, limite, &tarde));
    });
    recibo.recv_timeout(plazo).map_err(|_| caducado)?
}

fn pedir(
    transporte: &dyn Transporte,
    url: &str,
    limite: Instant,
    caducado: &str,
) -> Result<String, String> {
    // Los errores de `https_get` ya empiezan por la URL.
    let mut respuesta = https_get(transporte, url).map_err(|e| format!("catalog {e}"))?;
    if !respuesta.correcta() {
        return Err(format!("catalog {url}: HTTP {}", respuesta.estado));
    }
    let grande = || format!("catalog {url}: larger than {MAX_CATALOG_BYTES} bytes");
    let anunciado = respuesta
        .content_length
        .as_deref()
        .and_then(|n| n.trim().parse::<f64>().ok());
    if anunciado.is_some_and(|n| n > MAX_CATALOG_BYTES as f64) {
        return Err(grande());
    }
    let mut datos = Vec::new();
    let mut bufer = vec![0; 64 * 1024];
    loop {
        if Instant::now() >= limite {
            return Err(caducado.to_string());
        }
        match respuesta.cuerpo.read(&mut bufer) {
            Ok(0) => return Ok(String::from_utf8_lossy(&datos).into_owned()),
            Ok(n) if datos.len() + n > MAX_CATALOG_BYTES => return Err(grande()),
            Ok(n) => datos.extend_from_slice(&bufer[..n]),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(format!("catalog {url}: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::https::dobles::*;
    use std::sync::Mutex;

    const VACIO: &str =
        r#"{"schemaVersion":1,"beta":true,"generatedAt":"2026-12-11T11:25:23.562Z","products":[]}"#;
    const URL: &str = "https://a.test/catalog.json";
    const TS: &str = include_str!("../../../src/client/catalog.ts");

    fn sirve(fabrica: impl Fn() -> crate::https::Respuesta + Send + Sync + 'static) -> Arc<Doble> {
        Arc::new(Doble::default().con(URL, move || Ok(fabrica())))
    }

    fn error(doble: Arc<Doble>, origen: &str) -> String {
        cargar_catalogo(doble, origen).unwrap_err()
    }

    #[test]
    fn la_url_es_la_del_ts() {
        let linea = format!("export const DEFAULT_CATALOG_URL = '{URL_CATALOGO}';");
        assert!(TS.contains(&linea), "{linea}");
    }

    #[test]
    fn lee_un_archivo_y_una_url() {
        let carpeta = Carpeta::new();
        let ruta = carpeta.0.join("c.json");
        fs::write(&ruta, VACIO).unwrap();
        let doble = sirve(|| bytes(200, VACIO.as_bytes()));
        let de_archivo = cargar_catalogo(Arc::clone(&doble) as _, ruta.to_str().unwrap());
        assert!(de_archivo.unwrap().products.is_empty());
        assert!(doble.llamadas.lock().unwrap().is_empty());
        assert!(cargar_catalogo(doble, URL).unwrap().products.is_empty());
    }

    #[test]
    fn origen_vacio_o_que_no_es_https() {
        for origen in [
            "",
            "http://a.test/c.json",
            "file:///tmp/c.json",
            "HTTPS://a.test/",
        ] {
            let doble = Arc::new(Doble::default());
            assert_eq!(
                error(Arc::clone(&doble), origen),
                format!("catalog '{origen}': not a file or an https URL")
            );
            assert!(doble.llamadas.lock().unwrap().is_empty());
        }
    }

    #[test]
    fn un_archivo_que_no_existe_no_es_un_catalogo_vacio() {
        assert_eq!(
            error(Arc::default(), "/nonexistent/gvmarket/catalog.json"),
            "catalog /nonexistent/gvmarket/catalog.json: cannot read the file (ENOENT)"
        );
    }

    #[test]
    fn el_prefijo_de_cada_error_es_el_del_ts() {
        let caso = |doble: Arc<Doble>, esperado: &str| assert_eq!(error(doble, URL), esperado);
        caso(
            sirve(|| bytes(404, b"")),
            "catalog https://a.test/catalog.json: HTTP 404",
        );
        caso(
            sirve(|| redireccion(302, "http://evil.test/c.json")),
            "catalog https://a.test/catalog.json: redirected to a URL that is not https",
        );
        caso(
            sirve(|| bytes(200, b"<html>")),
            "catalog https://a.test/catalog.json: not valid JSON",
        );
        // Con `parseCatalog`, el TS repite `catalog` en los errores de la raíz.
        caso(
            sirve(|| bytes(200, br#"{"schemaVersion":1}"#)),
            "catalog https://a.test/catalog.json: catalog.beta: not true",
        );
        caso(
            Arc::new(Doble::default().con(URL, || Err("boom".to_string()))),
            "catalog https://a.test/catalog.json: boom",
        );
    }

    #[test]
    fn el_tope_por_content_length_y_por_bytes_leidos() {
        let grande = "catalog https://a.test/catalog.json: larger than 5242880 bytes";
        // Sin `Content-Length`: un cuerpo que no acaba.
        let sin = sirve(|| respuesta(200, io::repeat(b' ')));
        assert_eq!(error(sin, URL), grande);
        let justo_de_mas = sirve(|| respuesta(200, io::repeat(b' ').take(5_242_881)));
        assert_eq!(error(justo_de_mas, URL), grande);
        let justo = sirve(|| respuesta(200, io::repeat(b' ').take(5_242_880)));
        assert!(error(justo, URL).ends_with("not valid JSON"));
        // Con `Content-Length`: se rechaza sin leer, aunque el cuerpo sea válido.
        let anunciado = sirve(|| {
            let mut r = bytes(200, VACIO.as_bytes());
            r.content_length = Some("5242881".to_string());
            r
        });
        assert_eq!(error(anunciado, URL), grande);
    }

    #[test]
    fn utf8_roto_no_impide_leer() {
        let doble = sirve(|| {
            let mut datos = VACIO.replace("562Z", "562Z?").into_bytes();
            let i = datos.iter().position(|&b| b == b'?').unwrap();
            datos[i] = 0xff;
            bytes(200, &datos)
        });
        assert!(cargar_catalogo(doble, URL).is_ok());
    }

    #[test]
    fn un_error_de_lectura_y_el_plazo_total() {
        let (envio, recibo) = mpsc::channel();
        let recibo = Mutex::new(Some(recibo));
        let doble = sirve(move || {
            let recibo = recibo.lock().unwrap().take().expect("una sola petición");
            respuesta(200, Canal(Mutex::new(recibo)))
        });
        envio.send(Err("connection reset".to_string())).unwrap();
        assert_eq!(
            error(doble, URL),
            "catalog https://a.test/catalog.json: connection reset"
        );

        let (envio, recibo) = mpsc::channel::<Result<Vec<u8>, String>>();
        let recibo = Mutex::new(Some(recibo));
        let colgado = sirve(move || {
            let recibo = recibo.lock().unwrap().take().expect("una sola petición");
            respuesta(200, Canal(Mutex::new(recibo)))
        });
        assert_eq!(
            cargar_con_plazo(colgado, URL, Duration::from_millis(50)).unwrap_err(),
            "catalog https://a.test/catalog.json: The operation was aborted due to timeout"
        );
        drop(envio);
    }
}
