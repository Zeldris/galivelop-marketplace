//! GET solo por https, con las redirecciones a mano (`src/client/https.ts`): las automáticas aceptarían un salto por
//! http. La red queda detrás de `Transporte`, que en los tests se sustituye por un doble.

use std::io::Read;
use std::time::Duration;

use url::Url;

/// Redirecciones que se siguen como mucho.
pub const MAXIMO_REDIRECCIONES: u32 = 5;
const REDIRECCIONES: [u16; 5] = [301, 302, 303, 307, 308];
/// Plazo para conectar, para recibir las cabeceras y entre dos lecturas.
const PLAZO: Duration = Duration::from_secs(30);

/// La respuesta a un solo GET.
pub struct Respuesta {
    pub estado: u16,
    pub location: Option<String>,
    pub content_length: Option<String>,
    pub cuerpo: Box<dyn Read + Send>,
}

impl Respuesta {
    /// `response.ok` de `fetch`.
    pub fn correcta(&self) -> bool {
        (200..300).contains(&self.estado)
    }
}

pub trait Transporte: Send + Sync {
    /// Un GET sin seguir redirecciones; un estado 4xx o 5xx es una respuesta, no un error.
    fn get(&self, url: &str) -> Result<Respuesta, String>;
}

/// El transporte de verdad: `ureq` con rustls.
pub struct TransporteUreq {
    agente: ureq::Agent,
}

impl TransporteUreq {
    pub fn new() -> Self {
        Self {
            agente: configuracion(PLAZO).build().new_agent(),
        }
    }
}

impl Default for TransporteUreq {
    fn default() -> Self {
        Self::new()
    }
}

fn configuracion(plazo: Duration) -> ureq::config::ConfigBuilder<ureq::typestate::AgentScope> {
    ureq::Agent::config_builder()
        .user_agent("gvmarket")
        // El tamaño y la sha256 son los de los bytes servidos: que no lleguen comprimidos.
        .accept_encoding("identity")
        .https_only(true)
        // `ureq` tomaría el proxy del entorno (y sin `socks-proxy` se saltaría uno SOCKS sin avisar); `gvmarket` no usa ninguno.
        .proxy(None)
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_resolve(Some(plazo))
        .timeout_connect(Some(plazo))
        .timeout_recv_response(Some(plazo))
        // Sin plazo total (una descarga larga que avanza no caduca), pero una lectura parada sí termina.
        .timeout_per_read(Some(plazo))
}

impl Transporte for TransporteUreq {
    fn get(&self, url: &str) -> Result<Respuesta, String> {
        let respuesta = self.agente.get(url).call().map_err(|e| e.to_string())?;
        let cabecera = |nombre: &str| {
            // Byte a byte, como las cabeceras de `fetch`.
            respuesta
                .headers()
                .get(nombre)
                .map(|v| v.as_bytes().iter().map(|&b| char::from(b)).collect())
        };
        let estado = respuesta.status().as_u16();
        let location = cabecera("location");
        let content_length = cabecera("content-length");
        Ok(Respuesta {
            estado,
            location,
            content_length,
            cuerpo: Box::new(respuesta.into_body().into_reader()),
        })
    }
}

/// La respuesta final de `url`; falla si `url` o algún `Location` no es https, o tras `MAXIMO_REDIRECCIONES` saltos.
pub fn https_get(transporte: &dyn Transporte, url: &str) -> Result<Respuesta, String> {
    let mut actual = solo_https(Url::parse(url), url, url)?;
    let mut saltos = 0;
    loop {
        let respuesta = transporte
            .get(actual.as_str())
            .map_err(|e| format!("{url}: {e}"))?;
        if !REDIRECCIONES.contains(&respuesta.estado) {
            return Ok(respuesta);
        }
        let Some(destino) = respuesta.location.filter(|l| !l.is_empty()) else {
            return Err(format!("{url}: redirect without Location"));
        };
        if saltos >= MAXIMO_REDIRECCIONES {
            return Err(format!("{url}: more than {MAXIMO_REDIRECCIONES} redirects"));
        }
        saltos += 1;
        let siguiente = actual.join(&destino);
        // El destino tal como queda resuelto, para saber si es la propia `url`.
        let resuelto = siguiente.as_ref().map_or("", Url::as_str).to_string();
        actual = solo_https(siguiente, &resuelto, url)?;
    }
}

fn solo_https(
    leida: Result<Url, url::ParseError>,
    destino: &str,
    origen: &str,
) -> Result<Url, String> {
    let leida = leida.map_err(|_| format!("{origen}: not a URL"))?;
    if leida.scheme() == "https" {
        return Ok(leida);
    }
    Err(if destino == origen {
        format!("{origen}: not an https URL")
    } else {
        format!("{origen}: redirected to a URL that is not https")
    })
}

/// Dobles y ayudas de los tests de red (también de `descarga` y `carga`).
#[cfg(test)]
pub(crate) mod dobles {
    use super::*;
    use std::collections::HashMap;
    use std::io;
    use std::path::PathBuf;
    use std::sync::Mutex;
    use std::sync::mpsc::Receiver;

    type Fabrica = Box<dyn Fn() -> Result<Respuesta, String> + Send + Sync>;

    /// Contesta desde una tabla y apunta cada llamada.
    #[derive(Default)]
    pub struct Doble {
        tabla: HashMap<String, Fabrica>,
        pub llamadas: Mutex<Vec<String>>,
    }

    impl Doble {
        pub fn con(
            mut self,
            url: &str,
            fabrica: impl Fn() -> Result<Respuesta, String> + Send + Sync + 'static,
        ) -> Self {
            self.tabla.insert(url.to_string(), Box::new(fabrica));
            self
        }
    }

    impl Transporte for Doble {
        fn get(&self, url: &str) -> Result<Respuesta, String> {
            self.llamadas.lock().unwrap().push(url.to_string());
            match self.tabla.get(url) {
                Some(fabrica) => fabrica(),
                None => Err(format!("unexpected {url}")),
            }
        }
    }

    pub fn respuesta(estado: u16, cuerpo: impl Read + Send + 'static) -> Respuesta {
        Respuesta {
            estado,
            location: None,
            content_length: None,
            cuerpo: Box::new(cuerpo),
        }
    }

    pub fn bytes(estado: u16, datos: &[u8]) -> Respuesta {
        respuesta(estado, io::Cursor::new(datos.to_vec()))
    }

    pub fn redireccion(estado: u16, destino: &str) -> Respuesta {
        let mut r = bytes(estado, b"");
        r.location = Some(destino.to_string());
        r
    }

    /// Entrega lo que le mandan por el canal y se queda colgado mientras el emisor viva; un `Err` es un fallo de
    /// lectura.
    pub struct Canal(pub Mutex<Receiver<Result<Vec<u8>, String>>>);

    impl Read for Canal {
        fn read(&mut self, destino: &mut [u8]) -> io::Result<usize> {
            match self.0.lock().unwrap().recv() {
                Ok(Ok(datos)) => {
                    destino[..datos.len()].copy_from_slice(&datos);
                    Ok(datos.len())
                }
                Ok(Err(e)) => Err(io::Error::other(e)),
                Err(_) => Ok(0),
            }
        }
    }

    /// Una carpeta temporal propia que se borra al soltarla.
    pub struct Carpeta(pub PathBuf);

    impl Carpeta {
        pub fn new() -> Self {
            let nombre = format!(
                "gvmk-red-{}",
                crate::aleatorio::hex_aleatorio(8).expect("aleatorio")
            );
            let ruta = std::env::temp_dir().join(nombre);
            std::fs::create_dir(&ruta).expect("carpeta");
            Self(ruta)
        }
    }

    impl Drop for Carpeta {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::dobles::*;
    use super::*;
    use std::io::Write;
    use std::net::TcpListener;

    fn texto(mut r: Respuesta) -> String {
        let mut s = String::new();
        r.cuerpo.read_to_string(&mut s).unwrap();
        s
    }

    fn error(doble: &Doble, url: &str) -> String {
        https_get(doble, url).map(|r| r.estado).unwrap_err()
    }

    #[test]
    fn una_respuesta_directa_se_devuelve_errores_incluidos() {
        let doble = Doble::default()
            .con("https://a.test/x", || Ok(bytes(200, b"ok")))
            .con("https://a.test/404", || Ok(bytes(404, b"")));
        assert_eq!(texto(https_get(&doble, "https://a.test/x").unwrap()), "ok");
        assert_eq!(https_get(&doble, "https://a.test/404").unwrap().estado, 404);
    }

    #[test]
    fn sigue_cada_redireccion_y_resuelve_la_location_relativa() {
        for estado in REDIRECCIONES {
            let doble = Doble::default()
                .con("https://a.test/d/x", move || Ok(redireccion(estado, "y")))
                .con("https://a.test/d/y", || Ok(bytes(200, b"y")));
            assert_eq!(texto(https_get(&doble, "https://a.test/d/x").unwrap()), "y");
            assert_eq!(
                *doble.llamadas.lock().unwrap(),
                ["https://a.test/d/x", "https://a.test/d/y"]
            );
        }
    }

    #[test]
    fn lo_que_no_es_https_no_se_pide() {
        let doble = Doble::default();
        assert_eq!(
            error(&doble, "http://a.test/x"),
            "http://a.test/x: not an https URL"
        );
        assert_eq!(error(&doble, "nothing"), "nothing: not a URL");
        assert!(doble.llamadas.lock().unwrap().is_empty());
    }

    #[test]
    fn un_salto_por_http_se_rechaza_sin_pedirlo() {
        let doble = Doble::default().con("https://a.test/x", || {
            Ok(redireccion(302, "http://b.test/y"))
        });
        assert_eq!(
            error(&doble, "https://a.test/x"),
            "https://a.test/x: redirected to a URL that is not https"
        );
        assert_eq!(*doble.llamadas.lock().unwrap(), ["https://a.test/x"]);
    }

    #[test]
    fn una_redireccion_sin_location_o_con_una_imposible_falla() {
        let doble = Doble::default()
            .con("https://a.test/x", || Ok(bytes(302, b"")))
            .con("https://a.test/v", || Ok(redireccion(302, "")))
            .con("https://a.test/m", || Ok(redireccion(302, "https://[")));
        for url in ["https://a.test/x", "https://a.test/v"] {
            assert_eq!(
                error(&doble, url),
                format!("{url}: redirect without Location")
            );
        }
        assert_eq!(
            error(&doble, "https://a.test/m"),
            "https://a.test/m: not a URL"
        );
    }

    #[test]
    fn cinco_redirecciones_valen_y_la_sexta_no() {
        let cadena = |n: u32| {
            let mut doble = Doble::default();
            for i in 0..n {
                doble = doble.con(&format!("https://a.test/{i}"), move || {
                    Ok(redireccion(302, &format!("/{}", i + 1)))
                });
            }
            doble.con(&format!("https://a.test/{n}"), || Ok(bytes(200, b"fin")))
        };
        let url = "https://a.test/0";
        assert_eq!(texto(https_get(&cadena(5), url).unwrap()), "fin");
        let seis = cadena(6);
        assert_eq!(error(&seis, url), "https://a.test/0: more than 5 redirects");
        assert_eq!(seis.llamadas.lock().unwrap().len(), 6);
    }

    #[test]
    fn un_fallo_del_transporte_nombra_la_url() {
        let doble = Doble::default().con("https://a.test/x", || Err("boom".to_string()));
        assert_eq!(error(&doble, "https://a.test/x"), "https://a.test/x: boom");
    }

    #[test]
    fn el_transporte_de_verdad_no_sale_por_http() {
        let fallo = TransporteUreq::new()
            .get("http://127.0.0.1:1/")
            .map(|r| r.estado)
            .unwrap_err();
        assert!(fallo.contains("https"), "{fallo}");
    }

    // Prueba de humo del transporte de verdad contra un servidor local: sin red ni certificado, por http.
    #[test]
    fn humo_del_transporte_de_verdad() {
        let servidor = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", servidor.local_addr().unwrap());
        let hilo = std::thread::spawn(move || {
            let respuestas = [
                "302 Found\r\nLocation: http://127.0.0.1:1/otra\r\nContent-Length: 0\r\n\r\n",
                "404 Not Found\r\nContent-Length: 2\r\n\r\nno",
            ];
            let mut pedidas = Vec::new();
            for r in respuestas {
                let (mut conexion, _) = servidor.accept().unwrap();
                let mut pedido = Vec::new();
                let mut trozo = [0u8; 1024];
                while !pedido.ends_with(b"\r\n\r\n") {
                    let n = conexion.read(&mut trozo).unwrap();
                    assert!(n > 0);
                    pedido.extend_from_slice(&trozo[..n]);
                }
                pedidas.push(String::from_utf8_lossy(&pedido).to_lowercase());
                let r = format!(
                    "HTTP/1.1 {}",
                    r.replacen("\r\n", "\r\nConnection: close\r\n", 1)
                );
                conexion.write_all(r.as_bytes()).unwrap();
            }
            pedidas
        });
        let transporte = TransporteUreq {
            agente: configuracion(PLAZO).https_only(false).build().new_agent(),
        };
        let uno = transporte.get(&url).unwrap();
        assert_eq!(uno.estado, 302);
        assert_eq!(uno.location.as_deref(), Some("http://127.0.0.1:1/otra"));
        let dos = transporte.get(&url).unwrap();
        assert_eq!(
            (dos.estado, dos.content_length.as_deref()),
            (404, Some("2"))
        );
        assert_eq!(texto(dos), "no");
        let pedidas = hilo.join().unwrap();
        assert!(
            pedidas[0].contains("user-agent: gvmarket\r\n"),
            "{pedidas:?}"
        );
        assert!(pedidas[0].contains("accept-encoding: identity\r\n"));
    }

    // El entorno es de todo el proceso: la prueba de humo se repite en otro, con un proxy que no contesta.
    #[test]
    fn no_usa_el_proxy_del_entorno() {
        let mut orden = std::process::Command::new(std::env::current_exe().unwrap());
        orden.args(["--exact", "https::tests::humo_del_transporte_de_verdad"]);
        for variable in ["ALL_PROXY", "HTTPS_PROXY", "HTTP_PROXY"] {
            orden.env(variable, "http://127.0.0.1:1");
            orden.env(variable.to_lowercase(), "http://127.0.0.1:1");
        }
        let salida = orden
            .env_remove("NO_PROXY")
            .env_remove("no_proxy")
            .output()
            .unwrap();
        let texto = String::from_utf8_lossy(&salida.stdout);
        assert!(
            salida.status.success() && texto.contains("1 passed"),
            "{texto}"
        );
    }

    // De este plazo depende que termine el hilo de una descarga abandonada.
    #[test]
    fn una_lectura_parada_termina_por_su_plazo() {
        let servidor = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", servidor.local_addr().unwrap());
        let hilo = std::thread::spawn(move || {
            let (mut conexion, _) = servidor.accept().unwrap();
            let mut trozo = [0u8; 1024];
            assert!(conexion.read(&mut trozo).unwrap() > 0);
            conexion
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\na")
                .unwrap();
            // Se para hasta que el cliente cierra; el tope evita que un fallo cuelgue la prueba.
            conexion
                .set_read_timeout(Some(Duration::from_secs(10)))
                .unwrap();
            let _ = conexion.read(&mut trozo);
        });
        let transporte = TransporteUreq {
            agente: configuracion(Duration::from_millis(500))
                .https_only(false)
                .build()
                .new_agent(),
        };
        let mut respuesta = transporte.get(&url).unwrap();
        let fallo = respuesta
            .cuerpo
            .read_to_end(&mut Vec::new())
            .unwrap_err()
            .to_string();
        assert!(fallo.contains("per read"), "{fallo}");
        drop(respuesta);
        hilo.join().unwrap();
    }
}
