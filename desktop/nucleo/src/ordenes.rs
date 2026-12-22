//! Las órdenes `list`, `install`, `update` y `remove`: port de `src/client/commands.ts`. Bloquean, no saben nada de la
//! interfaz y devuelven resultados tipados; los textos salen de `mensajes` con la `Clave` que lleva cada fallo.

mod deb;
mod nsis;

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::appimage::{
    Conservadas, FalloAppImage, OpcionesAppImage, descargar_icono, instalar_appimage,
    migrar_appimage, preparar_appimage, quitar_appimage,
};
use crate::archivo_registro::{con_lock_registro, escribir_registro, leer_registro};
use crate::carga::cargar_catalogo;
use crate::catalogo::{
    Activo, Catalogo, Eleccion, OpcionesEleccion, Plataforma, Producto, TextoLocalizado,
    elegir_descarga,
};
use crate::descarga::{CANCELADA, Descargado, OpcionesDescarga, Temporal, descargar_activo};
use crate::ejecutor::Ejecutor;
use crate::escritorio::tipo_cambiado;
use crate::https::Transporte;
use crate::mensajes::{Clave, Idioma, mensaje};
use crate::registro::{Entrada, Registro, TipoRegistro, buscar_entrada, con_entrada, sin_entrada};
use crate::rutas::{Rutas, rutas_cliente};

/// Cada cuánto se pasa la cancelación a la descarga mientras no hay progreso.
const SONDEO: Duration = Duration::from_millis(50);

/// Todo lo que una orden usa de fuera.
pub struct Contexto<'a> {
    pub entorno: &'a HashMap<String, String>,
    /// Carpeta personal, absoluta.
    pub casa: &'a str,
    pub plataforma: Plataforma,
    pub transporte: Arc<dyn Transporte>,
    pub ejecutor: &'a dyn Ejecutor,
    pub interfaz: &'a dyn Interfaz,
    /// Puesto a `true`, `instalar`, `actualizar` y `quitar` paran donde aún se puede parar sin dejar nada a medias.
    pub cancelar: &'a AtomicBool,
    /// URL https o archivo del catálogo.
    pub catalogo: &'a str,
    /// El reloj de `installedAt`.
    pub ahora: fn() -> SystemTime,
}

/// Quien habla con la persona. Se llama siempre desde el hilo de la orden y nunca con el lock del registro tomado.
pub trait Interfaz {
    /// `true` solo si la persona dice que sí.
    fn preguntar(&self, pregunta: &Pregunta) -> bool;
    fn avisar(&self, aviso: &Mensaje);
    /// Bytes descargados de `total`.
    fn progreso(&self, id: &str, bytes: u64, total: u64);
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pregunta {
    /// El catálogo no trae la sha256: solo se comprobará el tamaño.
    SinSha256 {
        id: String,
        archivo: String,
        tamano: u64,
    },
    /// `install` de algo que instaló un script, que nadie sabe quitar: lo anterior queda en el sistema y sin registrar.
    TipoCambiado {
        id: String,
        instalado: TipoRegistro,
        nuevo: TipoRegistro,
    },
    /// `se_instalan` y `se_quitan`: los demás paquetes, según la simulación de apt.
    InstalarDeb {
        id: String,
        paquete: String,
        sha256: Option<String>,
        tamano: u64,
        se_instalan: Vec<String>,
        se_quitan: Vec<String>,
    },
    QuitarDeb {
        id: String,
        paquete: String,
        se_instalan: Vec<String>,
        se_quitan: Vec<String>,
    },
    InstalarNsis {
        id: String,
        archivo: String,
        sha256: Option<String>,
        tamano: u64,
    },
    QuitarNsis {
        id: String,
    },
    /// Windows no tiene su clave de desinstalación: con un sí se borra solo la entrada, sin ejecutar nada.
    OlvidarNsis {
        id: String,
    },
}

/// Un mensaje sin traducir.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mensaje {
    pub clave: Clave,
    pub valores: Vec<(&'static str, String)>,
}

impl Mensaje {
    pub fn nuevo(clave: Clave, valores: &[(&'static str, &str)]) -> Self {
        Self {
            clave,
            valores: valores.iter().map(|(n, v)| (*n, (*v).into())).collect(),
        }
    }

    pub fn texto(&self, idioma: Idioma) -> String {
        let valores: Vec<_> = self.valores.iter().map(|(n, v)| (*n, v.as_str())).collect();
        mensaje(idioma, self.clave, &valores)
    }
}

/// Por qué no se hizo una orden.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fallo {
    pub mensaje: Mensaje,
    /// Las del catálogo, cuando ayudan a hacerlo a mano.
    pub instrucciones: Vec<TextoLocalizado>,
}

impl Fallo {
    pub fn nuevo(clave: Clave, valores: &[(&'static str, &str)]) -> Self {
        Self {
            mensaje: Mensaje::nuevo(clave, valores),
            instrucciones: Vec::new(),
        }
    }

    fn con_instrucciones<'a>(
        mut self,
        textos: impl IntoIterator<Item = &'a TextoLocalizado>,
    ) -> Self {
        self.instrucciones.extend(textos.into_iter().cloned());
        self
    }
}

/// Los errores del resto del núcleo son un motivo en inglés, como en `gvmarket`.
impl From<String> for Fallo {
    fn from(motivo: String) -> Self {
        Self::nuevo(Clave::Error, &[("reason", &motivo)])
    }
}

/// Lo que para una orden: solo `Fallo` es un error.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Corte {
    Cancelada,
    Rechazada,
    Fallo(Fallo),
}

impl From<Fallo> for Corte {
    fn from(fallo: Fallo) -> Self {
        Self::Fallo(fallo)
    }
}

impl From<String> for Corte {
    fn from(motivo: String) -> Self {
        Self::Fallo(motivo.into())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Instalado {
    AppImage { version: String, ruta: String },
    Deb { version: String, paquete: String },
    Nsis { version: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motivo {
    Script,
    Plugin,
    /// Es un deb y aquí faltan `apt-get`, `dpkg-deb` o `pkexec`.
    DebSinHerramientas,
}

/// Lo que se enseña de un producto que la app no instala.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instrucciones {
    pub motivo: Motivo,
    pub texto: Option<TextoLocalizado>,
    /// La URL de la release.
    pub release: String,
    /// La orden de terminal que lo instala, si la hay.
    pub orden: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Instalacion {
    Hecha(Instalado),
    /// No se instaló nada.
    Instrucciones(Instrucciones),
    /// La persona dijo que no a una pregunta.
    Rechazada,
    Cancelada,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Actualizacion {
    AlDia { version: String },
    Intentada(Instalacion),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Actualizado {
    pub id: String,
    pub resultado: Result<Actualizacion, Fallo>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Retirada {
    /// Con `conservadas`, los dos archivos que no se borraron porque no se sabe cuál es de `gvmarket`.
    Hecha {
        conservadas: Option<Conservadas>,
    },
    Rechazada,
    Cancelada,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Estado {
    SinInstalar,
    AlDia(Entrada),
    Actualizable(Entrada),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Fila {
    pub producto: Producto,
    pub estado: Estado,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Listado {
    /// En el orden del catálogo.
    pub productos: Vec<Fila>,
    /// Lo instalado que ya no está en el catálogo: se puede quitar.
    pub fuera_del_catalogo: Vec<Entrada>,
}

/// Lo que reciben `deb` y `nsis` para instalar.
pub(crate) struct Pedido<'a> {
    pub producto: &'a Producto,
    pub activo: &'a Activo,
    pub instrucciones: Option<&'a TextoLocalizado>,
    /// El temporal ya comprobado; se puede mover, y si sigue ahí al acabar lo borra `ordenes`.
    pub archivo: &'a Path,
    /// La que se calculó al descargarlo, y la del catálogo si la publica: lo que se ejecuta tiene que seguir siéndolo.
    pub sha256: &'a str,
    /// La entrada del registro antes de preguntar y descargar.
    pub previa: Option<&'a Entrada>,
    pub actualizando: bool,
}

impl Pedido<'_> {
    /// Se llama antes de instalar. Falla si otro proceso quitó lo que se actualiza, o si el id consta de otra forma o,
    /// en un deb, como otro paquete que `paquete`: seguir perdería el rastro de esa instalación.
    pub fn comprobar_registro(
        &self,
        registro: &Registro,
        nuevo: TipoRegistro,
        paquete: Option<&str>,
    ) -> Result<(), Fallo> {
        let id = self.producto.id.as_str();
        let choque = match buscar_entrada(registro, id) {
            None if self.actualizando => Some(Choque::Tipo),
            None => None,
            Some(hay) => chocar(hay, nuevo, paquete, self.previa),
        };
        match choque {
            None => Ok(()),
            Some(Choque::Tipo) => Err(Fallo::nuevo(Clave::RegistryChanged, &[("id", id)])),
            Some(Choque::Paquete { registrado, nuevo }) => Err(Fallo::nuevo(
                Clave::DebPackageChanged,
                &[("id", id), ("registered", registrado), ("package", nuevo)],
            )),
        }
    }
}

/// Lo que impide escribir una entrada encima de otra.
enum Choque<'a> {
    Tipo,
    Paquete { registrado: &'a str, nuevo: &'a str },
}

/// Compara `hay` con lo que se va a apuntar. Lo de un script se sustituye si ya estaba en `previa`: la persona lo
/// aceptó en `Pregunta::TipoCambiado`.
fn chocar<'a>(
    hay: &'a Entrada,
    nuevo: TipoRegistro,
    paquete: Option<&'a str>,
    previa: Option<&Entrada>,
) -> Option<Choque<'a>> {
    if hay.tipo != nuevo {
        let aceptado = hay.tipo == TipoRegistro::Script
            && previa.is_some_and(|p| p.tipo == TipoRegistro::Script);
        return (!aceptado).then_some(Choque::Tipo);
    }
    match (hay.paquete.as_deref(), paquete) {
        (Some(registrado), Some(nuevo)) if registrado != nuevo => {
            Some(Choque::Paquete { registrado, nuevo })
        }
        _ => None,
    }
}

impl Contexto<'_> {
    fn rutas(&self) -> Result<Rutas, String> {
        rutas_cliente(self.entorno, self.casa, self.plataforma)
    }

    fn cargar(&self) -> Result<Catalogo, String> {
        cargar_catalogo(Arc::clone(&self.transporte), self.catalogo)
    }

    /// Sin terminal no hay `sudo`: solo vale `pkexec`.
    fn puede_deb(&self) -> bool {
        self.plataforma == Plataforma::LinuxX64
            && [deb::APT_GET, deb::DPKG_DEB, deb::PKEXEC]
                .iter()
                .all(|programa| self.ejecutor.existe(programa))
    }

    fn elegir<'p>(&self, producto: &'p Producto) -> Eleccion<'p> {
        elegir_descarga(
            producto,
            OpcionesEleccion {
                platform: Some(self.plataforma),
                deb_tools: self.puede_deb(),
            },
        )
    }

    /// Corta si se pidió cancelar.
    pub(crate) fn seguir(&self) -> Result<(), Corte> {
        if self.cancelar.load(Ordering::SeqCst) {
            Err(Corte::Cancelada)
        } else {
            Ok(())
        }
    }

    /// Corta si la respuesta es no. Nunca con el lock tomado: caduca al minuto.
    pub(crate) fn preguntar(&self, pregunta: Pregunta) -> Result<(), Corte> {
        self.seguir()?;
        let si = self.interfaz.preguntar(&pregunta);
        self.seguir()?;
        if si { Ok(()) } else { Err(Corte::Rechazada) }
    }

    fn avisar(&self, clave: Clave, valores: &[(&'static str, &str)]) {
        self.interfaz.avisar(&Mensaje::nuevo(clave, valores));
    }

    /// La entrada que se escribe tras instalar `producto`; `paquete`, solo en un deb.
    pub(crate) fn entrada(
        &self,
        producto: &Producto,
        tipo: TipoRegistro,
        paquete: Option<String>,
    ) -> Entrada {
        Entrada::nueva(
            &producto.id,
            tipo,
            &producto.version,
            &producto.tag,
            fecha_iso((self.ahora)()),
            paquete,
        )
    }
}

/// `Date.toISOString()`, para los años 0 a 9999.
fn fecha_iso(momento: SystemTime) -> String {
    let ms = match momento.duration_since(UNIX_EPOCH) {
        Ok(desde) => desde.as_millis() as i64,
        Err(antes) => -(antes.duration().as_nanos().div_ceil(1_000_000) as i64),
    };
    let (dias, resto) = (ms.div_euclid(86_400_000), ms.rem_euclid(86_400_000));
    // Días a fecha civil con años que empiezan en marzo, así el 29 de febrero cae al final:
    // https://howardhinnant.github.io/date_algorithms.html#civil_from_days
    let z = dias + 719_468;
    let era = z.div_euclid(146_097);
    let dia_era = z.rem_euclid(146_097);
    let ano_era = (dia_era - dia_era / 1460 + dia_era / 36_524 - dia_era / 146_096) / 365;
    let dia_ano = dia_era - (365 * ano_era + ano_era / 4 - ano_era / 100);
    let mes_marzo = (5 * dia_ano + 2) / 153;
    let dia = dia_ano - (153 * mes_marzo + 2) / 5 + 1;
    let mes = if mes_marzo < 10 {
        mes_marzo + 3
    } else {
        mes_marzo - 9
    };
    let ano = ano_era + era * 400 + i64::from(mes <= 2);
    format!(
        "{ano:04}-{mes:02}-{dia:02}T{:02}:{:02}:{:02}.{:03}Z",
        resto / 3_600_000,
        resto / 60_000 % 60,
        resto / 1000 % 60,
        resto % 1000
    )
}

/// Lee el registro y corre `trabajo` con su lock tomado. Dentro, ni red ni preguntas: el lock caduca al minuto.
pub(crate) fn con_registro<T>(
    rutas: &Rutas,
    trabajo: impl FnOnce(&Registro) -> Result<T, Corte>,
) -> Result<T, Corte> {
    let archivo = Path::new(&rutas.registro);
    con_lock_registro(archivo, || Ok(trabajo(&leer_registro(archivo)?)))?
}

pub(crate) fn escribir(rutas: &Rutas, registro: &Registro) -> Result<(), String> {
    escribir_registro(Path::new(&rutas.registro), registro)
}

/// Borra solo la entrada de algo que ya no está en el sistema, si sigue siendo `entrada`.
pub(crate) fn olvidar_entrada(
    ctx: &Contexto,
    rutas: &Rutas,
    entrada: &Entrada,
) -> Result<(), Corte> {
    let id = entrada.id.as_str();
    con_registro(rutas, |registro| {
        // Se pudo cancelar mientras se esperaba el lock.
        ctx.seguir()?;
        match buscar_entrada(registro, id) {
            None => Ok(()),
            // Entera: lo mismo, reinstalado entretanto por otro proceso, tiene otra fecha.
            Some(hay) if hay == entrada => Ok(escribir(rutas, &sin_entrada(registro, id))?),
            Some(_) => Err(Fallo::nuevo(Clave::RegistryChanged, &[("id", id)]).into()),
        }
    })
}

/// Apunta lo que `deb` o `nsis` ya instalaron, salvo que entretanto otro proceso apuntara el id de otra forma o como
/// otro paquete: pisarlo lo dejaría sin rastro. `previa` es la de `Pedido`. El error es el motivo que va en
/// `DebNotRegistered` y `NsisNotRegistered`.
pub(crate) fn registrar(
    rutas: &Rutas,
    entrada: Entrada,
    previa: Option<&Entrada>,
) -> Result<(), String> {
    let archivo = Path::new(&rutas.registro);
    con_lock_registro(archivo, || {
        let registro = leer_registro(archivo)?;
        if let Some(hay) = buscar_entrada(&registro, &entrada.id) {
            let id = &entrada.id;
            match chocar(hay, entrada.tipo, entrada.paquete.as_deref(), previa) {
                None => {}
                Some(Choque::Tipo) => {
                    return Err(format!(
                        "another process registered '{id}' as {} meanwhile",
                        hay.tipo.como_texto()
                    ));
                }
                Some(Choque::Paquete { registrado, .. }) => {
                    return Err(format!("'{id}' is registered as the package {registrado}"));
                }
            }
        }
        escribir(rutas, &con_entrada(&registro, entrada))
    })
}

fn desconocido(id: &str) -> Fallo {
    Fallo::nuevo(Clave::UnknownProduct, &[("id", id)])
}

fn no_instalado(id: &str) -> Fallo {
    Fallo::nuevo(Clave::NotInstalled, &[("id", id)])
}

/// Lo que ve quien llama: decir que no y cancelar no son errores.
fn cerrar(hecho: Result<Instalacion, Corte>) -> Result<Instalacion, Fallo> {
    match hecho {
        Ok(instalacion) => Ok(instalacion),
        Err(Corte::Rechazada) => Ok(Instalacion::Rechazada),
        Err(Corte::Cancelada) => Ok(Instalacion::Cancelada),
        Err(Corte::Fallo(fallo)) => Err(fallo),
    }
}

/// `list`
pub fn listar(ctx: &Contexto) -> Result<Listado, Fallo> {
    let rutas = ctx.rutas()?;
    let catalogo = ctx.cargar()?;
    let registro = leer_registro(Path::new(&rutas.registro))?;
    let fuera_del_catalogo = registro
        .productos
        .iter()
        .filter(|entrada| !catalogo.products.iter().any(|p| p.id == entrada.id))
        .cloned()
        .collect();
    let productos = catalogo
        .products
        .into_iter()
        .map(|producto| {
            let estado = match buscar_entrada(&registro, &producto.id) {
                None => Estado::SinInstalar,
                Some(entrada) if entrada.tag == producto.tag => Estado::AlDia(entrada.clone()),
                Some(entrada) => Estado::Actualizable(entrada.clone()),
            };
            Fila { producto, estado }
        })
        .collect();
    Ok(Listado {
        productos,
        fuera_del_catalogo,
    })
}

/// `install`
pub fn instalar(ctx: &Contexto, id: &str) -> Result<Instalacion, Fallo> {
    let rutas = ctx.rutas()?;
    let catalogo = ctx.cargar()?;
    let producto = catalogo
        .products
        .iter()
        .find(|p| p.id == id)
        .ok_or_else(|| desconocido(id))?;
    let registro = leer_registro(Path::new(&rutas.registro))?;
    let previa = buscar_entrada(&registro, id);
    cerrar(instalar_producto(ctx, &rutas, producto, previa, false))
}

/// Las instrucciones de lo que la app no instala; un script lleva la orden de `gvmarket`, que sí lo corre.
fn solo_instrucciones(
    producto: &Producto,
    motivo: Motivo,
    texto: Option<&TextoLocalizado>,
) -> Instalacion {
    Instalacion::Instrucciones(Instrucciones {
        motivo,
        texto: texto.cloned(),
        release: producto.release_url.clone(),
        orden: (motivo == Motivo::Script).then(|| format!("gvmarket install {}", producto.id)),
    })
}

/// `installProduct`: la red y las preguntas van antes de tomar el lock.
fn instalar_producto(
    ctx: &Contexto,
    rutas: &Rutas,
    producto: &Producto,
    previa: Option<&Entrada>,
    actualizando: bool,
) -> Result<Instalacion, Corte> {
    ctx.seguir()?;
    let id = &producto.id;
    let eleccion = ctx.elegir(producto);
    // Ni la app ni `gvmarket` pueden quitar un script, así que no se puede pedir que se quite antes: se pregunta.
    let sobre_script = !actualizando && previa.is_some_and(|p| p.tipo == TipoRegistro::Script);
    if let Some(previa) = previa.filter(|_| !sobre_script) {
        comprobar_tipo(ctx, &eleccion, previa)?;
    }
    let instrucciones =
        |motivo, texto: &Option<_>| Ok(solo_instrucciones(producto, motivo, texto.as_ref()));
    let (descarga, nuevo) = match eleccion {
        Eleccion::Appimage { download } => (download, TipoRegistro::AppImage),
        Eleccion::Deb { download } => (download, TipoRegistro::Deb),
        Eleccion::Nsis { download } => (download, TipoRegistro::Nsis),
        Eleccion::Script { download } => {
            return instrucciones(Motivo::Script, &download.instructions);
        }
        Eleccion::Plugin { download } => {
            return instrucciones(Motivo::Plugin, &download.instructions);
        }
        Eleccion::DebInstructions { download } => {
            return instrucciones(Motivo::DebSinHerramientas, &download.instructions);
        }
        Eleccion::Unsupported { downloads } => {
            let valores = [("id", id.as_str()), ("url", producto.release_url.as_str())];
            return Err(Fallo::nuevo(Clave::Unsupported, &valores)
                .con_instrucciones(downloads.iter().filter_map(|d| d.instructions.as_ref()))
                .into());
        }
    };
    let activo = descarga
        .asset
        .as_ref()
        .expect("`elegir_descarga` solo da una AppImage, un deb o un NSIS con archivo");
    if sobre_script {
        ctx.preguntar(Pregunta::TipoCambiado {
            id: id.clone(),
            instalado: TipoRegistro::Script,
            nuevo,
        })?;
    }
    if activo.sha256.is_none() {
        ctx.preguntar(Pregunta::SinSha256 {
            id: id.clone(),
            archivo: activo.name.clone(),
            tamano: activo.size,
        })?;
    }
    if let Some(previa) = previa.filter(|_| actualizando) {
        ctx.avisar(
            Clave::Updating,
            &[
                ("id", id),
                ("from", &previa.version),
                ("to", &producto.version),
            ],
        );
    }
    ctx.avisar(Clave::Downloading, &[("name", &activo.name)]);
    let descargado = descargar(ctx, rutas, id, activo)?;
    let _temporal = Temporal {
        ruta: &descargado.archivo,
        conservar: false,
    };
    ctx.seguir()?;
    let pedido = Pedido {
        producto,
        activo,
        instrucciones: descarga.instructions.as_ref(),
        archivo: &descargado.archivo,
        sha256: &descargado.sha256,
        previa,
        actualizando,
    };
    match nuevo {
        TipoRegistro::Deb => deb::instalar(ctx, rutas, &pedido),
        TipoRegistro::Nsis => nsis::instalar(ctx, rutas, &pedido),
        _ => poner_appimage(ctx, rutas, &pedido),
    }
    .map(Instalacion::Hecha)
}

/// Baja `activo` en otro hilo; en este se pasan el progreso a la interfaz y la cancelación a la descarga, que los
/// quiere suyos y no prestados.
fn descargar(
    ctx: &Contexto,
    rutas: &Rutas,
    id: &str,
    activo: &Activo,
) -> Result<Descargado, Corte> {
    ctx.seguir()?;
    let mut opciones = OpcionesDescarga::en(Path::new(&rutas.datos).join("tmp"));
    let parar = Arc::clone(&opciones.cancelar);
    let (envio, recibo) = mpsc::channel();
    opciones.progreso = Some(Box::new(move |bytes, total| {
        let _ = envio.send((bytes, total));
    }));
    let transporte = Arc::clone(&ctx.transporte);
    let hecho = thread::scope(|ambito| {
        let hilo = ambito.spawn(move || descargar_activo(transporte, activo, opciones));
        loop {
            match recibo.recv_timeout(SONDEO) {
                Ok((bytes, total)) => ctx.interfaz.progreso(id, bytes, total),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            if ctx.seguir().is_err() {
                parar.store(true, Ordering::SeqCst);
            }
        }
        hilo.join()
            .unwrap_or_else(|_| Err(format!("{}: download interrupted", activo.url)))
    });
    hecho.map_err(|motivo| {
        if motivo == CANCELADA {
            Corte::Cancelada
        } else {
            motivo.into()
        }
    })
}

/// Coloca la AppImage y la apunta en el registro bajo un mismo lock, para que otra orden no vea ni pise una sin la
/// otra. Lo que puede tardar (el icono y copiarla a otro sistema de archivos) va antes.
fn poner_appimage(ctx: &Contexto, rutas: &Rutas, pedido: &Pedido) -> Result<Instalado, Corte> {
    let producto = pedido.producto;
    let id = &producto.id;
    let icono = descargar_icono(Arc::clone(&ctx.transporte), &producto.icon, ctx.cancelar);
    ctx.seguir()?;
    let preparada = preparar_appimage(rutas, id, pedido.archivo)?;
    let (ruta, confirmada) = con_registro(rutas, |registro| {
        ctx.seguir()?;
        pedido.comprobar_registro(registro, TipoRegistro::AppImage, None)?;
        let propia = buscar_entrada(registro, id).is_some_and(|e| e.tipo == TipoRegistro::AppImage);
        let instalada = instalar_appimage(OpcionesAppImage {
            rutas,
            id,
            nombre: &producto.name,
            archivo: &preparada,
            icono: icono.as_ref(),
            propia,
        })
        .map_err(|fallo| fallo_appimage(id, fallo))?;
        let entrada = ctx.entrada(producto, TipoRegistro::AppImage, None);
        if let Err(error) = escribir(rutas, &con_entrada(registro, entrada)) {
            return Err(match instalada.deshacer() {
                Ok(()) => error,
                // El segundo dice dónde quedó la versión anterior.
                Err(otro) => format!("{error}; could not undo: {otro}"),
            }
            .into());
        }
        let ruta = instalada.appimage.clone();
        Ok((ruta, instalada.confirmar()))
    })?;
    // Ya está instalada y registrada: lo que sobra no es un fallo de la orden.
    if let Err(motivo) = confirmada {
        ctx.avisar(Clave::Leftovers, &[("id", id), ("reason", &motivo)]);
    }
    Ok(Instalado::AppImage {
        version: producto.version.clone(),
        ruta,
    })
}

fn fallo_appimage(id: &str, fallo: FalloAppImage) -> Fallo {
    match fallo {
        FalloAppImage::Ambiguas { actual, antigua } => Fallo::nuevo(
            Clave::Ambiguous,
            &[("id", id), ("current", &actual), ("old", &antigua)],
        ),
        FalloAppImage::Otro(motivo) => motivo.into(),
    }
}

/// `update`: un producto, o todos sin `id` (una lista vacía: nada instalado). El fallo de uno no para a los demás; la
/// cancelación sí, y es el resultado del último de la lista.
pub fn actualizar(ctx: &Contexto, id: Option<&str>) -> Result<Vec<Actualizado>, Fallo> {
    let rutas = ctx.rutas()?;
    let catalogo = ctx.cargar()?;
    let registro = leer_registro(Path::new(&rutas.registro))?;
    let entradas: Vec<&Entrada> = match id {
        None => registro.productos.iter().collect(),
        Some(id) => vec![buscar_entrada(&registro, id).ok_or_else(|| no_instalado(id))?],
    };
    let mut hechos = Vec::with_capacity(entradas.len());
    for entrada in entradas {
        let resultado = actualizar_entrada(ctx, &rutas, &catalogo, entrada);
        let cancelada = resultado == Ok(Actualizacion::Intentada(Instalacion::Cancelada));
        hechos.push(Actualizado {
            id: entrada.id.clone(),
            resultado,
        });
        if cancelada {
            break;
        }
    }
    Ok(hechos)
}

fn actualizar_entrada(
    ctx: &Contexto,
    rutas: &Rutas,
    catalogo: &Catalogo,
    entrada: &Entrada,
) -> Result<Actualizacion, Fallo> {
    let id = &entrada.id;
    if ctx.seguir().is_err() {
        return Ok(Actualizacion::Intentada(Instalacion::Cancelada));
    }
    // Antes de mirar el catálogo: también se mudan los que están al día o ya no están en él.
    if entrada.tipo == TipoRegistro::AppImage {
        mudar(ctx, rutas, id)?;
    }
    let producto = catalogo
        .products
        .iter()
        .find(|p| p.id == *id)
        .ok_or_else(|| desconocido(id))?;
    if producto.tag == entrada.tag {
        return Ok(Actualizacion::AlDia {
            version: entrada.version.clone(),
        });
    }
    cerrar(instalar_producto(ctx, rutas, producto, Some(entrada), true))
        .map(Actualizacion::Intentada)
}

/// `moveOld` (decisión 41): trae a su carpeta la AppImage que quedó en `~/Applications`.
fn mudar(ctx: &Contexto, rutas: &Rutas, id: &str) -> Result<(), Fallo> {
    let archivo = Path::new(&rutas.registro);
    let migrada = con_lock_registro(archivo, || {
        let registro = leer_registro(archivo)?;
        let sigue = buscar_entrada(&registro, id).is_some_and(|e| e.tipo == TipoRegistro::AppImage);
        Ok(if sigue {
            migrar_appimage(rutas, id)
        } else {
            Ok(None)
        })
    })?
    .map_err(|fallo| fallo_appimage(id, fallo))?;
    if let Some(migrada) = migrada {
        ctx.avisar(
            Clave::Moved,
            &[
                ("id", id),
                ("from", &migrada.desde),
                ("path", &migrada.hasta),
            ],
        );
    }
    Ok(())
}

/// `changed`, también en `install`: seguir dejaría sin registrar lo que hay. Un deb en un sistema sin sus herramientas
/// no es un cambio de tipo.
fn comprobar_tipo(ctx: &Contexto, eleccion: &Eleccion, entrada: &Entrada) -> Result<(), Fallo> {
    let clase = match eleccion {
        Eleccion::Appimage { .. } => "appimage",
        Eleccion::Deb { .. } => "deb",
        Eleccion::Nsis { .. } => "nsis",
        Eleccion::Script { .. } => "script",
        Eleccion::DebInstructions { .. }
        | Eleccion::Plugin { .. }
        | Eleccion::Unsupported { .. } => return Ok(()),
    };
    let valores = [("id", entrada.id.as_str())];
    if entrada.tipo == TipoRegistro::Deb && clase == "script" && !ctx.puede_deb() {
        return Err(Fallo::nuevo(Clave::DebUpdateToolsMissing, &valores));
    }
    if tipo_cambiado(clase, entrada.tipo) {
        return Err(Fallo::nuevo(Clave::TypeChanged, &valores));
    }
    Ok(())
}

/// `remove`. Un `id` que no es válido nunca está en el registro, que los comprueba al leerse.
pub fn quitar(ctx: &Contexto, id: &str) -> Result<Retirada, Fallo> {
    let rutas = ctx.rutas()?;
    let registro = leer_registro(Path::new(&rutas.registro))?;
    let entrada = buscar_entrada(&registro, id).ok_or_else(|| no_instalado(id))?;
    let hecho = ctx.seguir().and_then(|()| match entrada.tipo {
        TipoRegistro::Deb => deb::quitar(ctx, &rutas, entrada).map(|()| None),
        TipoRegistro::Nsis => nsis::quitar(ctx, &rutas, entrada).map(|()| None),
        TipoRegistro::Script => Err(Fallo::nuevo(Clave::CannotRemoveScript, &[("id", id)]).into()),
        TipoRegistro::AppImage => retirar_appimage(ctx, &rutas, id),
    });
    match hecho {
        Ok(conservadas) => Ok(Retirada::Hecha { conservadas }),
        Err(Corte::Rechazada) => Ok(Retirada::Rechazada),
        Err(Corte::Cancelada) => Ok(Retirada::Cancelada),
        Err(Corte::Fallo(fallo)) => Err(fallo),
    }
}

/// Primero el registro: si falla no se borró nada, y si falla lo de después solo quedan archivos sueltos. Los archivos
/// se borran con el lock tomado, para no llevarse los de una instalación que empiece ahora.
fn retirar_appimage(ctx: &Contexto, rutas: &Rutas, id: &str) -> Result<Option<Conservadas>, Corte> {
    con_registro(rutas, |registro| {
        // Se pudo cancelar mientras se esperaba el lock.
        ctx.seguir()?;
        // Pudo dejar de ser una AppImage mientras se esperaba el lock.
        if buscar_entrada(registro, id).is_none_or(|e| e.tipo != TipoRegistro::AppImage) {
            return Err(no_instalado(id).into());
        }
        escribir(rutas, &sin_entrada(registro, id))?;
        Ok(quitar_appimage(rutas, id)?)
    })
}

/// Lo que comparten los tests de las órdenes, los de `deb` y los de `nsis`.
#[cfg(all(test, unix))]
pub(crate) mod doble {
    use std::cell::RefCell;
    use std::fs;
    use std::path::PathBuf;

    use serde_json::{Value, json};
    use sha2::{Digest, Sha256};

    use super::*;
    use crate::ejecutor::doble::EjecutorDoble;
    use crate::https::dobles::{Carpeta, Doble, bytes};

    type Responde = Box<dyn Fn(&Pregunta) -> bool>;

    /// Contesta con una función y apunta lo que recibe.
    pub struct InterfazDoble {
        responde: Responde,
        /// Se llama en cada progreso, con los bytes.
        pub al_avanzar: Box<dyn Fn(u64)>,
        pub preguntas: RefCell<Vec<Pregunta>>,
        pub avisos: RefCell<Vec<Mensaje>>,
        pub progresos: RefCell<Vec<(String, u64, u64)>>,
    }

    impl InterfazDoble {
        pub fn con(responde: impl Fn(&Pregunta) -> bool + 'static) -> Self {
            Self {
                responde: Box::new(responde),
                al_avanzar: Box::new(|_| {}),
                preguntas: RefCell::default(),
                avisos: RefCell::default(),
                progresos: RefCell::default(),
            }
        }

        pub fn claves(&self) -> Vec<Clave> {
            self.avisos.borrow().iter().map(|a| a.clave).collect()
        }
    }

    impl Interfaz for InterfazDoble {
        fn preguntar(&self, pregunta: &Pregunta) -> bool {
            self.preguntas.borrow_mut().push(pregunta.clone());
            (self.responde)(pregunta)
        }

        fn avisar(&self, aviso: &Mensaje) {
            self.avisos.borrow_mut().push(aviso.clone());
        }

        fn progreso(&self, id: &str, bytes: u64, total: u64) {
            self.progresos.borrow_mut().push((id.into(), bytes, total));
            (self.al_avanzar)(bytes);
        }
    }

    /// Escribe `entrada` sin mirar lo que hay, como haría otro proceso.
    pub fn apuntar(rutas: &Rutas, entrada: Entrada) {
        con_registro(rutas, |registro| {
            Ok(escribir(rutas, &con_entrada(registro, entrada))?)
        })
        .unwrap();
    }

    /// Una casa temporal con su catálogo, y los dobles de la red, los procesos y la persona.
    pub struct Banco {
        pub carpeta: Carpeta,
        pub rutas: Rutas,
        pub entorno: HashMap<String, String>,
        pub transporte: Arc<Doble>,
        pub ejecutor: EjecutorDoble,
        pub interfaz: InterfazDoble,
        pub cancelar: Arc<AtomicBool>,
        pub plataforma: Plataforma,
        catalogo: PathBuf,
    }

    impl Banco {
        /// Con el catálogo vacío, sin nada en el `PATH` y una persona que dice que sí a todo.
        pub fn nuevo() -> Self {
            let carpeta = Carpeta::new();
            let entorno = HashMap::new();
            let rutas =
                rutas_cliente(&entorno, carpeta.0.to_str().unwrap(), Plataforma::LinuxX64).unwrap();
            let banco = Self {
                catalogo: carpeta.0.join("catalogo.json"),
                carpeta,
                rutas,
                entorno,
                transporte: Arc::default(),
                ejecutor: EjecutorDoble::con(&[], |_, _| Ok((0, String::new()))),
                interfaz: InterfazDoble::con(|_| true),
                cancelar: Arc::default(),
                plataforma: Plataforma::LinuxX64,
            };
            banco.catalogar(&[]);
            banco
        }

        pub fn catalogar(&self, productos: &[Value]) {
            let catalogo = json!({
                "schemaVersion": 1, "beta": true, "generatedAt": "2026-12-11T10:00:00Z", "products": productos,
            });
            fs::write(&self.catalogo, catalogo.to_string()).unwrap();
        }

        /// La red sirve `contenido` en cada URL.
        pub fn servir(&mut self, sirve: &[(&str, &'static [u8])]) {
            let doble = sirve
                .iter()
                .fold(Doble::default(), |doble, (url, contenido)| {
                    let contenido = *contenido;
                    doble.con(url, move || Ok(bytes(200, contenido)))
                });
            self.transporte = Arc::new(doble);
        }

        pub fn contexto(&self) -> Contexto<'_> {
            Contexto {
                entorno: &self.entorno,
                casa: self.carpeta.0.to_str().unwrap(),
                plataforma: self.plataforma,
                transporte: Arc::clone(&self.transporte) as _,
                ejecutor: &self.ejecutor,
                interfaz: &self.interfaz,
                cancelar: &self.cancelar,
                catalogo: self.catalogo.to_str().unwrap(),
                ahora: || UNIX_EPOCH + Duration::from_millis(1_765_447_200_123),
            }
        }

        pub fn registro(&self) -> Registro {
            leer_registro(Path::new(&self.rutas.registro)).unwrap()
        }

        /// Añade al registro una entrada con la versión `tag` sin la `v`.
        pub fn registrar(&self, id: &str, tipo: TipoRegistro, tag: &str, paquete: Option<&str>) {
            let version = tag.trim_start_matches('v');
            let entrada = Entrada::nueva(
                id,
                tipo,
                version,
                tag,
                "2026-01-01T00:00:00.000Z",
                paquete.map(Into::into),
            );
            apuntar(&self.rutas, entrada);
        }

        /// Lo que queda en la carpeta de las descargas.
        pub fn temporales(&self) -> usize {
            fs::read_dir(Path::new(&self.rutas.datos).join("tmp")).map_or(0, Iterator::count)
        }
    }

    /// Un producto del catálogo con sus descargas de `plataforma` (`linux-x64`).
    pub fn producto(id: &str, tag: &str, plataforma: &str, descargas: Value) -> Value {
        json!({
            "repo": "example/demo", "id": id, "name": "Demo",
            "description": { "es": "x", "gl": "x", "en": "x" },
            "icon": "https://x.test/icon.svg", "license": "MIT", "website": "https://x.test/",
            "version": tag.trim_start_matches('v'), "tag": tag, "publishedAt": "2026-12-11T10:00:00Z",
            "releaseUrl": format!("https://x.test/rel/{id}"),
            "platforms": { plataforma: descargas },
        })
    }

    pub fn instrucciones(texto: &str) -> Value {
        json!({ "es": format!("{texto} es"), "gl": format!("{texto} gl"), "en": format!("{texto} en") })
    }

    /// Un archivo del catálogo con el tamaño y la sha256 de `contenido`.
    pub fn activo(nombre: &str, url: &str, contenido: &[u8]) -> Value {
        let sha256: String = Sha256::digest(contenido)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        json!({ "name": nombre, "url": url, "size": contenido.len(), "sha256": sha256 })
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::sync::Mutex;

    use serde_json::{Value, json};

    use super::doble::*;
    use super::*;
    use crate::ejecutor::FalloArranque;
    use crate::ejecutor::doble::EjecutorDoble;
    use crate::https::dobles::{Canal, Doble, bytes, respuesta};
    use crate::rutas::{ruta_acceso, ruta_appimage, ruta_appimage_antigua};

    const URL: &str = "https://x.test/a";
    const URL_B: &str = "https://x.test/b";
    const LINUX: &str = "linux-x64";
    const APT: [&str; 3] = [deb::APT_GET, deb::DPKG_DEB, deb::PKEXEC];

    fn app(id: &str, tag: &str, contenido: &[u8]) -> Value {
        app_en(id, tag, URL, contenido)
    }

    fn app_en(id: &str, tag: &str, url: &str, contenido: &[u8]) -> Value {
        let asset = activo("a.AppImage", url, contenido);
        producto(
            id,
            tag,
            LINUX,
            json!([{ "type": "appimage", "asset": asset }]),
        )
    }

    fn deb(id: &str, tag: &str) -> Value {
        let asset = activo("a.deb", URL, b"bits");
        producto(id, tag, LINUX, json!([{ "type": "deb", "asset": asset }]))
    }

    fn guion(id: &str, tag: &str) -> Value {
        let descarga = json!([{
            "type": "script", "instructions": instrucciones("corre"), "asset": activo("a.sh", URL, b"bits"),
        }]);
        producto(id, tag, LINUX, descarga)
    }

    /// Un banco con esos productos en el catálogo y `bits` en la red.
    fn banco(productos: &[Value]) -> Banco {
        let mut banco = Banco::nuevo();
        banco.catalogar(productos);
        banco.servir(&[(URL, b"bits")]);
        banco
    }

    /// `demo` v1.0.0 instalado como AppImage con `bits`, y v2.0.0 (`new!`) en el catálogo.
    fn con_version_nueva() -> Banco {
        let mut banco = banco(&[app("demo", "v1.0.0", b"bits")]);
        assert!(matches!(
            instalar(&banco.contexto(), "demo"),
            Ok(Instalacion::Hecha(_))
        ));
        banco.interfaz = InterfazDoble::con(|_| true);
        banco.catalogar(&[app("demo", "v2.0.0", b"new!")]);
        banco.servir(&[(URL, b"new!")]);
        banco
    }

    fn appimage(banco: &Banco, id: &str) -> PathBuf {
        ruta_appimage(&banco.rutas, id).unwrap().into()
    }

    fn contenido(ruta: &Path) -> String {
        fs::read_to_string(ruta).unwrap()
    }

    /// Deja `~/Applications/<id>.AppImage` como la ponía antes `gvmarket`.
    fn poner_antigua(banco: &Banco, id: &str) -> PathBuf {
        let ruta = PathBuf::from(ruta_appimage_antigua(&banco.rutas, id).unwrap());
        fs::create_dir_all(ruta.parent().unwrap()).unwrap();
        fs::write(&ruta, "old").unwrap();
        ruta
    }

    fn tags(banco: &Banco) -> Vec<(String, String)> {
        let registro = banco.registro();
        registro
            .productos
            .iter()
            .map(|e| (e.id.clone(), e.tag.clone()))
            .collect()
    }

    fn par(id: &str, tag: &str) -> (String, String) {
        (id.into(), tag.into())
    }

    fn clave<T: std::fmt::Debug>(resultado: Result<T, Fallo>) -> Clave {
        resultado.unwrap_err().mensaje.clave
    }

    fn motivo<T: std::fmt::Debug>(resultado: Result<T, Fallo>) -> String {
        let fallo = resultado.unwrap_err();
        assert_eq!(fallo.mensaje.clave, Clave::Error);
        fallo.mensaje.valores[0].1.clone()
    }

    /// El resultado del único producto que se actualizó.
    fn uno(banco: &Banco) -> Result<Actualizacion, Fallo> {
        let mut hechos = actualizar(&banco.contexto(), Some("demo")).unwrap();
        assert_eq!(hechos.len(), 1);
        hechos.remove(0).resultado
    }

    /// Corre `hacer` sin que se pueda escribir en `carpeta`.
    fn bloqueada<T>(carpeta: &str, hacer: impl FnOnce() -> T) -> T {
        fs::create_dir_all(carpeta).unwrap();
        fs::set_permissions(carpeta, fs::Permissions::from_mode(0o500)).unwrap();
        let sale = hacer();
        fs::set_permissions(carpeta, fs::Permissions::from_mode(0o700)).unwrap();
        sale
    }

    #[test]
    fn la_fecha_es_la_de_to_iso_string() {
        // Los esperados son de `new Date(ms).toISOString()` en Node.
        for (ms, esperada) in [
            (0, "1970-01-01T00:00:00.000Z"),
            (951_782_400_000, "2000-02-29T00:00:00.000Z"),
            (951_868_800_000, "2000-03-01T00:00:00.000Z"),
            (1_709_251_199_999, "2024-02-29T23:59:59.999Z"),
            (1_735_689_599_999, "2024-12-31T23:59:59.999Z"),
            (1_735_689_600_000, "2025-01-01T00:00:00.000Z"),
            (4_107_542_400_000, "2100-03-01T00:00:00.000Z"),
            (4_107_456_000_000, "2100-02-28T00:00:00.000Z"),
            (253_402_300_799_999, "9999-12-31T23:59:59.999Z"),
        ] {
            assert_eq!(fecha_iso(UNIX_EPOCH + Duration::from_millis(ms)), esperada);
        }
        let antes = UNIX_EPOCH - Duration::from_millis(1);
        assert_eq!(fecha_iso(antes), "1969-12-31T23:59:59.999Z");
    }

    #[test]
    fn instala_una_appimage_y_la_registra() {
        let banco = banco(&[app("demo", "v1.0.0", b"bits")]);
        let ruta = appimage(&banco, "demo");
        assert_eq!(
            instalar(&banco.contexto(), "demo"),
            Ok(Instalacion::Hecha(Instalado::AppImage {
                version: "1.0.0".into(),
                ruta: ruta.to_str().unwrap().into(),
            }))
        );
        assert_eq!(contenido(&ruta), "bits");
        let registro = banco.registro();
        let entrada = &registro.productos[0];
        assert_eq!(
            (entrada.tipo, entrada.tag.as_str()),
            (TipoRegistro::AppImage, "v1.0.0")
        );
        assert_eq!(entrada.instalado_el, "2025-12-11T10:00:00.123Z");
        assert!(banco.interfaz.preguntas.borrow().is_empty());
        assert_eq!(
            *banco.interfaz.avisos.borrow(),
            [Mensaje::nuevo(
                Clave::Downloading,
                &[("name", "a.AppImage")]
            )]
        );
        assert_eq!(*banco.interfaz.progresos.borrow(), [("demo".into(), 4, 4)]);
        assert_eq!(banco.temporales(), 0);
    }

    #[test]
    fn un_id_desconocido_no_descarga_nada() {
        let banco = banco(&[app("demo", "v1.0.0", b"bits")]);
        let fallo = instalar(&banco.contexto(), "nope").unwrap_err();
        assert_eq!(
            fallo.mensaje.texto(Idioma::En),
            "'nope' is not in the catalog."
        );
        assert!(banco.transporte.llamadas.lock().unwrap().is_empty());
    }

    #[test]
    fn sin_sha256_pregunta_y_un_no_no_descarga() {
        let mut producto = app("demo", "v1.0.0", b"bits");
        let asset = &mut producto["platforms"][LINUX][0]["asset"];
        asset.as_object_mut().unwrap().remove("sha256");
        let mut banco = banco(&[producto]);
        banco.interfaz = InterfazDoble::con(|_| false);
        assert_eq!(
            instalar(&banco.contexto(), "demo"),
            Ok(Instalacion::Rechazada)
        );
        assert_eq!(
            *banco.interfaz.preguntas.borrow(),
            [Pregunta::SinSha256 {
                id: "demo".into(),
                archivo: "a.AppImage".into(),
                tamano: 4,
            }]
        );
        assert!(banco.transporte.llamadas.lock().unwrap().is_empty());
        assert!(!appimage(&banco, "demo").exists());
        banco.interfaz = InterfazDoble::con(|_| true);
        assert!(matches!(
            instalar(&banco.contexto(), "demo"),
            Ok(Instalacion::Hecha(_))
        ));
    }

    #[test]
    fn una_sha256_mal_escrita_para_en_el_catalogo_y_una_que_no_coincide_en_la_descarga() {
        let mut mala = app("demo", "v1.0.0", b"bits");
        mala["platforms"][LINUX][0]["asset"]["sha256"] = "zz".into();
        let banco = banco(&[mala]);
        let porque = motivo(instalar(&banco.contexto(), "demo"));
        assert!(porque.contains("sha256"), "{porque}");
        assert!(banco.transporte.llamadas.lock().unwrap().is_empty());

        let mut banco = con_version_nueva();
        banco.servir(&[(URL, b"bad!")]);
        let porque = motivo(uno(&banco));
        assert!(porque.contains("sha256 does not match"), "{porque}");
        assert_eq!(contenido(&appimage(&banco, "demo")), "bits");
        assert_eq!(tags(&banco), [par("demo", "v1.0.0")]);
        assert_eq!(banco.temporales(), 0);
    }

    #[test]
    fn un_catalogo_roto_no_cambia_nada() {
        let banco = banco(&[]);
        fs::write(banco.contexto().catalogo, "{").unwrap();
        let porque = motivo(instalar(&banco.contexto(), "demo"));
        assert!(porque.contains("not valid JSON"), "{porque}");
    }

    #[test]
    fn un_registro_roto_para_cada_orden_sin_tocarlo_ni_descargar() {
        let banco = banco(&[app("demo", "v1.0.0", b"bits")]);
        let registro = Path::new(&banco.rutas.registro);
        fs::create_dir_all(registro.parent().unwrap()).unwrap();
        fs::write(registro, "{").unwrap();
        let ctx = banco.contexto();
        for porque in [
            motivo(listar(&ctx)),
            motivo(instalar(&ctx, "demo")),
            motivo(actualizar(&ctx, None)),
            motivo(quitar(&ctx, "demo")),
        ] {
            assert!(porque.ends_with("fix or remove it by hand"), "{porque}");
        }
        assert_eq!(contenido(registro), "{");
        assert!(banco.transporte.llamadas.lock().unwrap().is_empty());
    }

    #[test]
    fn si_no_se_puede_escribir_el_acceso_no_queda_nada() {
        let banco = banco(&[app("demo", "v1.0.0", b"bits")]);
        let sale = bloqueada(&banco.rutas.accesos, || instalar(&banco.contexto(), "demo"));
        assert!(motivo(sale).starts_with("EACCES"));
        assert!(!appimage(&banco, "demo").exists());
        assert!(!Path::new(&banco.rutas.registro).exists());
    }

    #[test]
    fn si_no_se_puede_escribir_el_registro_se_deshace() {
        let mut banco = con_version_nueva();
        let acceso = PathBuf::from(ruta_acceso(&banco.rutas, "demo").unwrap());
        let antes = contenido(&acceso);
        // El reloj corre entre colocar la AppImage y escribir su entrada.
        thread_local! {
            static DATOS: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
        }
        DATOS.set(banco.rutas.datos.clone());
        let bloquear = || {
            DATOS.with_borrow(|datos| {
                fs::set_permissions(datos, fs::Permissions::from_mode(0o500)).unwrap();
            });
            UNIX_EPOCH
        };
        let soltar = |banco: &Banco| {
            let datos = Path::new(&banco.rutas.datos);
            fs::set_permissions(datos, fs::Permissions::from_mode(0o700)).unwrap();
            let _ = fs::remove_file(datos.join("installed.json.lock"));
        };
        let sale = actualizar(
            &Contexto {
                ahora: bloquear,
                ..banco.contexto()
            },
            Some("demo"),
        );
        soltar(&banco);
        let porque = motivo(sale.unwrap().remove(0).resultado);
        assert!(porque.starts_with("EACCES"), "{porque}");
        assert_eq!(contenido(&appimage(&banco, "demo")), "bits");
        assert_eq!(contenido(&acceso), antes);
        assert_eq!(tags(&banco), [par("demo", "v1.0.0")]);
        let aplicaciones = fs::read_dir(&banco.rutas.aplicaciones).unwrap();
        assert_eq!(aplicaciones.count(), 1, "queda la copia de seguridad");

        // Y en una instalación nueva no queda la AppImage.
        banco.catalogar(&[app("otra", "v1.0.0", b"bits")]);
        banco.servir(&[(URL, b"bits")]);
        let sale = instalar(
            &Contexto {
                ahora: bloquear,
                ..banco.contexto()
            },
            "otra",
        );
        soltar(&banco);
        assert!(motivo(sale).starts_with("EACCES"));
        assert!(!appimage(&banco, "otra").exists());
        assert_eq!(tags(&banco), [par("demo", "v1.0.0")]);
    }

    #[test]
    fn no_pisa_una_appimage_ajena() {
        let banco = banco(&[app("demo", "v1.0.0", b"bits")]);
        let ruta = appimage(&banco, "demo");
        fs::create_dir_all(ruta.parent().unwrap()).unwrap();
        fs::write(&ruta, "mine").unwrap();
        let porque = motivo(instalar(&banco.contexto(), "demo"));
        assert!(porque.contains("not installed by gvmarket"), "{porque}");
        assert_eq!(contenido(&ruta), "mine");
        assert_eq!(banco.temporales(), 0);
    }

    #[test]
    fn instalar_sobre_otro_tipo_se_rechaza_como_al_actualizar() {
        let mut banco = banco(&[app("demo", "v1.0.0", b"bits")]);
        banco.registrar("demo", TipoRegistro::Deb, "v0.9.0", Some("demo-pkg"));
        assert_eq!(
            clave(instalar(&banco.contexto(), "demo")),
            Clave::TypeChanged
        );
        // Las instrucciones de un script acabarían en lo mismo.
        banco.catalogar(&[guion("demo", "v1.0.0")]);
        banco.ejecutor = EjecutorDoble::con(&APT, |_, _| unreachable!());
        assert_eq!(
            clave(instalar(&banco.contexto(), "demo")),
            Clave::TypeChanged
        );
        assert!(banco.interfaz.preguntas.borrow().is_empty());
        assert!(banco.transporte.llamadas.lock().unwrap().is_empty());
        assert_eq!(tags(&banco), [par("demo", "v0.9.0")]);
    }

    #[test]
    fn instalar_sobre_un_script_pregunta_antes_de_descargar() {
        let mut banco = banco(&[app("demo", "v1.0.0", b"bits")]);
        banco.registrar("demo", TipoRegistro::Script, "v0.9.0", None);
        banco.interfaz = InterfazDoble::con(|_| false);
        assert_eq!(
            instalar(&banco.contexto(), "demo"),
            Ok(Instalacion::Rechazada)
        );
        assert_eq!(
            *banco.interfaz.preguntas.borrow(),
            [Pregunta::TipoCambiado {
                id: "demo".into(),
                instalado: TipoRegistro::Script,
                nuevo: TipoRegistro::AppImage,
            }]
        );
        assert!(banco.transporte.llamadas.lock().unwrap().is_empty());
        assert_eq!(tags(&banco), [par("demo", "v0.9.0")]);
        banco.interfaz = InterfazDoble::con(|_| true);
        assert!(matches!(
            instalar(&banco.contexto(), "demo"),
            Ok(Instalacion::Hecha(_))
        ));
        assert_eq!(banco.registro().productos[0].tipo, TipoRegistro::AppImage);
    }

    #[test]
    fn un_registro_que_cambia_durante_la_descarga_no_se_pisa() {
        // Otro proceso lo instaló como deb.
        let mut banco = banco(&[app("demo", "v1.0.0", b"bits")]);
        let rutas = banco.rutas.clone();
        banco.interfaz.al_avanzar = Box::new(move |_| {
            let tipo = TipoRegistro::Deb;
            let entrada = Entrada::nueva("demo", tipo, "3", "v3", "x", Some("demo-pkg".into()));
            apuntar(&rutas, entrada);
        });
        assert_eq!(
            instalar(&banco.contexto(), "demo"),
            Err(Fallo::nuevo(Clave::RegistryChanged, &[("id", "demo")]))
        );
        assert_eq!(banco.registro().productos[0].tipo, TipoRegistro::Deb);
        assert!(!appimage(&banco, "demo").exists());
        assert_eq!(banco.temporales(), 0);

        // Otro proceso lo quitó: actualizar no lo vuelve a instalar.
        let mut banco = con_version_nueva();
        let rutas = banco.rutas.clone();
        banco.interfaz.al_avanzar = Box::new(move |_| {
            con_registro(&rutas, |registro| {
                escribir(&rutas, &sin_entrada(registro, "demo"))?;
                Ok(quitar_appimage(&rutas, "demo")?)
            })
            .unwrap();
        });
        assert_eq!(clave(uno(&banco)), Clave::RegistryChanged);
        assert!(tags(&banco).is_empty());
        assert!(!appimage(&banco, "demo").exists());
    }

    #[test]
    fn lo_que_otro_proceso_apunta_durante_la_descarga_se_conserva() {
        let mut banco = banco(&[app("demo", "v1.0.0", b"bits")]);
        let rutas = banco.rutas.clone();
        banco.interfaz.al_avanzar = Box::new(move |_| {
            let entrada = Entrada::nueva("otra", TipoRegistro::Script, "1", "v1", "x", None);
            apuntar(&rutas, entrada);
        });
        instalar(&banco.contexto(), "demo").unwrap();
        assert_eq!(tags(&banco), [par("otra", "v1"), par("demo", "v1.0.0")]);
    }

    #[test]
    fn ni_la_red_ni_las_preguntas_ocurren_con_el_lock_tomado() {
        let mut producto = app("demo", "v1.0.0", b"bits");
        let asset = &mut producto["platforms"][LINUX][0]["asset"];
        asset.as_object_mut().unwrap().remove("sha256");
        let mut banco = banco(&[producto]);
        let lock = PathBuf::from(format!("{}.lock", banco.rutas.registro));
        let visto = lock.clone();
        banco.interfaz = InterfazDoble::con(move |_| !visto.exists());
        let icono = Arc::new(Mutex::new(None));
        let (apunta, de_url) = (Arc::clone(&icono), lock.clone());
        banco.transporte = Arc::new(
            Doble::default()
                .con(URL, move || {
                    assert!(!lock.exists());
                    Ok(bytes(200, b"bits"))
                })
                .con("https://x.test/icon.svg", move || {
                    *apunta.lock().unwrap() = Some(de_url.exists());
                    Ok(bytes(200, b"<svg/>"))
                }),
        );
        assert!(matches!(
            instalar(&banco.contexto(), "demo"),
            Ok(Instalacion::Hecha(_))
        ));
        assert_eq!(*icono.lock().unwrap(), Some(false));
    }

    #[test]
    fn cancelar_a_mitad_de_la_descarga_no_deja_nada() {
        let mut banco = con_version_nueva();
        // Manda la mitad y se queda colgado: `envio` sigue vivo.
        let (envio, recibo) = mpsc::channel();
        envio.send(Ok(b"ne".to_vec())).unwrap();
        let recibo = Mutex::new(Some(recibo));
        banco.transporte = Arc::new(Doble::default().con(URL, move || {
            let recibo = recibo.lock().unwrap().take().expect("una sola petición");
            Ok(respuesta(200, Canal(Mutex::new(recibo))))
        }));
        let cancelar = Arc::clone(&banco.cancelar);
        banco.interfaz.al_avanzar = Box::new(move |_| cancelar.store(true, Ordering::SeqCst));
        assert_eq!(
            uno(&banco),
            Ok(Actualizacion::Intentada(Instalacion::Cancelada))
        );
        assert_eq!(*banco.interfaz.progresos.borrow(), [("demo".into(), 2, 4)]);
        assert_eq!(banco.temporales(), 0);
        assert_eq!(contenido(&appimage(&banco, "demo")), "bits");
        assert_eq!(tags(&banco), [par("demo", "v1.0.0")]);
        drop(envio);
    }

    #[test]
    fn cancelar_con_la_descarga_ya_entera_tambien_borra_el_temporal() {
        let mut banco = con_version_nueva();
        let cancelar = Arc::clone(&banco.cancelar);
        banco.interfaz.al_avanzar = Box::new(move |_| {
            // Da tiempo a que la descarga acabe antes de cancelar.
            thread::sleep(Duration::from_millis(200));
            cancelar.store(true, Ordering::SeqCst);
        });
        assert_eq!(
            uno(&banco),
            Ok(Actualizacion::Intentada(Instalacion::Cancelada))
        );
        assert_eq!(banco.temporales(), 0);
        assert_eq!(contenido(&appimage(&banco, "demo")), "bits");
    }

    #[test]
    fn cancelar_mientras_llega_el_icono_no_instala() {
        let mut banco = banco(&[app("demo", "v1.0.0", b"bits")]);
        let cancelar = Arc::clone(&banco.cancelar);
        banco.transporte = Arc::new(Doble::default().con(URL, || Ok(bytes(200, b"bits"))).con(
            "https://x.test/icon.svg",
            move || {
                cancelar.store(true, Ordering::SeqCst);
                Ok(bytes(200, b"<svg/>"))
            },
        ));
        assert_eq!(
            instalar(&banco.contexto(), "demo"),
            Ok(Instalacion::Cancelada)
        );
        assert!(!Path::new(&banco.rutas.aplicaciones).exists());
        assert!(tags(&banco).is_empty());
        assert_eq!(banco.temporales(), 0);
    }

    #[test]
    fn cancelar_durante_una_pregunta_cuenta_mas_que_la_respuesta() {
        for respuesta in [true, false] {
            let mut banco = banco(&[app("demo", "v1.0.0", b"bits")]);
            banco.registrar("demo", TipoRegistro::Script, "v0.9.0", None);
            let cancelar = Arc::clone(&banco.cancelar);
            banco.interfaz = InterfazDoble::con(move |_| {
                cancelar.store(true, Ordering::SeqCst);
                respuesta
            });
            assert_eq!(
                instalar(&banco.contexto(), "demo"),
                Ok(Instalacion::Cancelada)
            );
            assert!(banco.interfaz.avisos.borrow().is_empty());
            assert!(banco.transporte.llamadas.lock().unwrap().is_empty());
        }
    }

    #[test]
    fn actualiza_lo_registrado_aunque_falte_su_acceso_de_menu() {
        let banco = con_version_nueva();
        fs::remove_file(ruta_acceso(&banco.rutas, "demo").unwrap()).unwrap();
        assert!(matches!(
            uno(&banco),
            Ok(Actualizacion::Intentada(Instalacion::Hecha(_)))
        ));
        assert_eq!(contenido(&appimage(&banco, "demo")), "new!");
    }

    #[test]
    fn un_script_da_sus_instrucciones_y_la_orden_y_no_se_descarga() {
        let banco = banco(&[guion("demo", "v2.0.0")]);
        banco.registrar("demo", TipoRegistro::Script, "v1.0.0", None);
        let ctx = banco.contexto();
        let Ok(Instalacion::Instrucciones(hecho)) = instalar(&ctx, "demo") else {
            panic!("no son instrucciones");
        };
        assert_eq!(hecho.motivo, Motivo::Script);
        assert_eq!(hecho.texto.as_ref().unwrap().gl, "corre gl");
        assert_eq!(hecho.orden.as_deref(), Some("gvmarket install demo"));
        // Uno instalado con `gvmarket` se lista, y ni se actualiza ni se quita.
        assert_eq!(
            uno(&banco),
            Ok(Actualizacion::Intentada(Instalacion::Instrucciones(hecho)))
        );
        assert!(banco.interfaz.avisos.borrow().is_empty());
        assert_eq!(clave(quitar(&ctx, "demo")), Clave::CannotRemoveScript);
        let estado = listar(&ctx).unwrap().productos.remove(0).estado;
        assert!(matches!(estado, Estado::Actualizable(e) if e.tipo == TipoRegistro::Script));
        assert_eq!(tags(&banco), [par("demo", "v1.0.0")]);
        assert!(banco.transporte.llamadas.lock().unwrap().is_empty());
        assert!(banco.ejecutor.llamadas.lock().unwrap().is_empty());
        assert!(banco.interfaz.preguntas.borrow().is_empty());
    }

    #[test]
    fn un_plugin_un_deb_sin_apt_y_lo_que_no_es_de_este_sistema() {
        let plugin = json!([{ "type": "plugin", "instructions": instrucciones("copia") }]);
        let nsis = json!([{ "type": "nsis", "asset": activo("a.exe", URL, b"bits"), "instructions": instrucciones("abre") }]);
        let mut banco = banco(&[
            producto("plug", "v1", LINUX, plugin),
            deb("paquete", "v1"),
            producto("ventana", "v1", "windows-x64", nsis),
        ]);
        let instrucciones = |banco: &Banco, id| match instalar(&banco.contexto(), id) {
            Ok(Instalacion::Instrucciones(i)) => (i.motivo, i.orden, i.release),
            otro => panic!("{otro:?}"),
        };
        assert_eq!(
            instrucciones(&banco, "plug"),
            (Motivo::Plugin, None, "https://x.test/rel/plug".into())
        );
        // Sin `pkexec` no vale con tener `apt-get`: la app no tiene terminal para `sudo`.
        // Ni con uno que está en el `PATH` pero no en `/usr/bin`, que es el que se arranca.
        for hay in [
            [deb::APT_GET, deb::DPKG_DEB, "sudo"],
            [deb::APT_GET, deb::DPKG_DEB, "pkexec"],
            ["apt-get", deb::DPKG_DEB, deb::PKEXEC],
            [deb::APT_GET, "dpkg-deb", deb::PKEXEC],
        ] {
            banco.ejecutor = EjecutorDoble::con(&hay, |_, _| unreachable!());
            assert_eq!(
                instrucciones(&banco, "paquete").0,
                Motivo::DebSinHerramientas
            );
        }
        assert_eq!(
            clave(instalar(&banco.contexto(), "ventana")),
            Clave::Unsupported
        );
        banco.plataforma = Plataforma::WindowsX64;
        assert_eq!(
            clave(instalar(&banco.contexto(), "paquete")),
            Clave::Unsupported
        );
        assert!(banco.transporte.llamadas.lock().unwrap().is_empty());
    }

    #[test]
    fn lo_que_no_se_puede_instalar_lleva_las_instrucciones_de_su_plataforma() {
        let script = json!([{ "type": "script", "instructions": instrucciones("corre") }]);
        let mut banco = banco(&[producto("demo", "v1", "windows-x64", script)]);
        banco.plataforma = Plataforma::WindowsX64;
        // Las rutas de Windows no existen aquí: el registro se lee como vacío.
        let fallo = instalar(&banco.contexto(), "demo").unwrap_err();
        assert_eq!(fallo.mensaje.clave, Clave::Unsupported);
        assert_eq!(fallo.instrucciones[0].en, "corre en");
    }

    #[test]
    fn lista_el_estado_de_cada_producto_y_lo_que_ya_no_esta_en_el_catalogo() {
        let banco = banco(&[
            app("nada", "v1.0.0", b"bits"),
            app("igual", "v1.0.0", b"bits"),
            app("vieja", "v2.0.0", b"bits"),
        ]);
        banco.registrar("igual", TipoRegistro::AppImage, "v1.0.0", None);
        banco.registrar("vieja", TipoRegistro::AppImage, "v1.0.0", None);
        banco.registrar("fuera", TipoRegistro::AppImage, "v1.0.0", None);
        let listado = listar(&banco.contexto()).unwrap();
        let estados: Vec<_> = listado
            .productos
            .iter()
            .map(|f| match &f.estado {
                Estado::SinInstalar => (f.producto.id.as_str(), "no", ""),
                Estado::AlDia(e) => (f.producto.id.as_str(), "al día", e.version.as_str()),
                Estado::Actualizable(e) => (f.producto.id.as_str(), "vieja", e.version.as_str()),
            })
            .collect();
        assert_eq!(
            estados,
            [
                ("nada", "no", ""),
                ("igual", "al día", "1.0.0"),
                ("vieja", "vieja", "1.0.0")
            ]
        );
        assert_eq!(listado.fuera_del_catalogo.len(), 1);
        assert_eq!(listado.fuera_del_catalogo[0].id, "fuera");
    }

    #[test]
    fn actualiza_si_el_tag_cambia_y_deja_lo_que_esta_al_dia() {
        let banco = con_version_nueva();
        assert!(matches!(
            uno(&banco),
            Ok(Actualizacion::Intentada(Instalacion::Hecha(_)))
        ));
        assert_eq!(contenido(&appimage(&banco, "demo")), "new!");
        assert_eq!(tags(&banco), [par("demo", "v2.0.0")]);
        let valores = [("id", "demo"), ("from", "1.0.0"), ("to", "2.0.0")];
        assert_eq!(
            *banco.interfaz.avisos.borrow(),
            [
                Mensaje::nuevo(Clave::Updating, &valores),
                Mensaje::nuevo(Clave::Downloading, &[("name", "a.AppImage")]),
            ]
        );
        let pedidas = banco.transporte.llamadas.lock().unwrap().len();
        assert_eq!(
            uno(&banco),
            Ok(Actualizacion::AlDia {
                version: "2.0.0".into()
            })
        );
        assert_eq!(banco.transporte.llamadas.lock().unwrap().len(), pedidas);
        let aplicaciones = fs::read_dir(&banco.rutas.aplicaciones).unwrap();
        assert_eq!(aplicaciones.count(), 1, "queda la copia de seguridad");
    }

    #[test]
    fn el_fallo_de_uno_no_para_a_los_demas() {
        let mut banco = banco(&[
            app("mala", "v2.0.0", b"otra"),
            app_en("buena", "v2.0.0", URL_B, b"bien"),
        ]);
        banco.servir(&[(URL, b"rota"), (URL_B, b"bien")]);
        for id in ["mala", "fuera", "buena"] {
            banco.registrar(id, TipoRegistro::AppImage, "v1.0.0", None);
        }
        let hechos = actualizar(&banco.contexto(), None).unwrap();
        let ids: Vec<_> = hechos.iter().map(|h| h.id.as_str()).collect();
        assert_eq!(ids, ["mala", "fuera", "buena"]);
        let [mala, fuera, buena] = <[_; 3]>::try_from(hechos).unwrap().map(|h| h.resultado);
        assert!(motivo(mala).contains("sha256"));
        assert_eq!(clave(fuera), Clave::UnknownProduct);
        assert!(matches!(
            buena,
            Ok(Actualizacion::Intentada(Instalacion::Hecha(_)))
        ));
    }

    #[test]
    fn cancelar_para_el_resto_de_las_actualizaciones() {
        let mut banco = banco(&[
            app("una", "v2.0.0", b"bits"),
            app_en("dos", "v2.0.0", URL_B, b"bien"),
        ]);
        for id in ["una", "dos"] {
            banco.registrar(id, TipoRegistro::AppImage, "v1.0.0", None);
        }
        let cancelar = Arc::clone(&banco.cancelar);
        banco.interfaz.al_avanzar = Box::new(move |_| cancelar.store(true, Ordering::SeqCst));
        assert_eq!(
            actualizar(&banco.contexto(), None),
            Ok(vec![Actualizado {
                id: "una".into(),
                resultado: Ok(Actualizacion::Intentada(Instalacion::Cancelada)),
            }])
        );
        assert_eq!(tags(&banco), [par("una", "v1.0.0"), par("dos", "v1.0.0")]);
    }

    #[test]
    fn actualizar_sin_nada_instalado_o_un_id_que_no_lo_esta() {
        let banco = banco(&[app("demo", "v1.0.0", b"bits")]);
        assert_eq!(actualizar(&banco.contexto(), None), Ok(vec![]));
        assert_eq!(
            clave(actualizar(&banco.contexto(), Some("demo"))),
            Clave::NotInstalled
        );
    }

    #[test]
    fn actualizar_rechaza_un_cambio_de_tipo() {
        let mut banco = banco(&[app("demo", "v2.0.0", b"bits")]);
        banco.registrar("demo", TipoRegistro::Deb, "v1.0.0", Some("demo-pkg"));
        assert_eq!(clave(uno(&banco)), Clave::TypeChanged);
        // Un deb que ahora es un script: con las herramientas, otro tipo; sin ellas, faltan las herramientas.
        banco.catalogar(&[guion("demo", "v2.0.0")]);
        assert_eq!(clave(uno(&banco)), Clave::DebUpdateToolsMissing);
        banco.ejecutor = EjecutorDoble::con(&APT, |_, _| unreachable!());
        assert_eq!(clave(uno(&banco)), Clave::TypeChanged);
        // Sobre un script solo se sigue en `install`.
        banco.catalogar(&[app("demo", "v2.0.0", b"bits")]);
        banco.registrar("demo", TipoRegistro::Script, "v1.0.0", None);
        assert_eq!(clave(uno(&banco)), Clave::TypeChanged);
        assert_eq!(tags(&banco), [par("demo", "v1.0.0")]);
        assert!(banco.transporte.llamadas.lock().unwrap().is_empty());
        assert!(banco.interfaz.preguntas.borrow().is_empty());
    }

    #[test]
    fn actualizar_muda_lo_antiguo_aunque_ya_no_este_en_el_catalogo() {
        let banco = banco(&[]);
        banco.registrar("demo", TipoRegistro::AppImage, "v1.0.0", None);
        let antigua = poner_antigua(&banco, "demo");
        assert_eq!(clave(uno(&banco)), Clave::UnknownProduct);
        assert!(!antigua.exists());
        assert_eq!(contenido(&appimage(&banco, "demo")), "old");
        assert_eq!(banco.interfaz.claves(), [Clave::Moved]);
    }

    #[test]
    fn dos_copias_que_no_se_distinguen_se_dicen_y_no_se_tocan() {
        let banco = banco(&[app("demo", "v2.0.0", b"bits")]);
        banco.registrar("demo", TipoRegistro::AppImage, "v1.0.0", None);
        let antigua = poner_antigua(&banco, "demo");
        let actual = appimage(&banco, "demo");
        fs::create_dir_all(actual.parent().unwrap()).unwrap();
        fs::write(&actual, "other").unwrap();
        let rutas = [actual.to_str().unwrap(), antigua.to_str().unwrap()];
        for fallo in [
            uno(&banco).unwrap_err(),
            instalar(&banco.contexto(), "demo").unwrap_err(),
        ] {
            assert_eq!(
                fallo.mensaje,
                Mensaje::nuevo(
                    Clave::Ambiguous,
                    &[("id", "demo"), ("current", rutas[0]), ("old", rutas[1])]
                )
            );
        }
        let Ok(Retirada::Hecha {
            conservadas: Some(conservadas),
        }) = quitar(&banco.contexto(), "demo")
        else {
            panic!("no dice cuáles conservó");
        };
        assert_eq!([conservadas.actual.as_str(), &conservadas.antigua], rutas);
        assert_eq!(
            (contenido(&actual), contenido(&antigua)),
            ("other".into(), "old".into())
        );
    }

    #[test]
    fn quita_una_appimage_y_su_entrada_sin_leer_el_catalogo() {
        let banco = con_version_nueva();
        fs::write(banco.contexto().catalogo, "{").unwrap();
        assert_eq!(
            quitar(&banco.contexto(), "demo"),
            Ok(Retirada::Hecha { conservadas: None })
        );
        assert!(!appimage(&banco, "demo").exists());
        assert!(!Path::new(&ruta_acceso(&banco.rutas, "demo").unwrap()).exists());
        assert!(tags(&banco).is_empty());
    }

    #[test]
    fn quitar_no_borra_nada_si_no_puede_escribir_el_registro() {
        let banco = con_version_nueva();
        // Con un nombre así de largo cabe el del lock, pero no el del temporal con que se escribe.
        let mut rutas = banco.rutas.clone();
        rutas.registro = format!("{}/{}", rutas.datos, "r".repeat(245));
        fs::copy(&banco.rutas.registro, &rutas.registro).unwrap();
        let Err(Corte::Fallo(fallo)) = retirar_appimage(&banco.contexto(), &rutas, "demo") else {
            panic!("no falló");
        };
        let porque = motivo::<()>(Err(fallo));
        assert!(porque.starts_with("ENAMETOOLONG"), "{porque}");
        assert_eq!(contenido(&appimage(&banco, "demo")), "bits");
    }

    #[test]
    fn quitar_lo_que_dejo_de_ser_una_appimage_no_toca_nada() {
        let banco = con_version_nueva();
        banco.registrar("demo", TipoRegistro::Deb, "v3.0.0", Some("demo-pkg"));
        assert_eq!(
            retirar_appimage(&banco.contexto(), &banco.rutas, "demo"),
            Err(no_instalado("demo").into())
        );
        assert_eq!(tags(&banco), [par("demo", "v3.0.0")]);
        assert!(appimage(&banco, "demo").exists());
    }

    #[test]
    fn quitar_un_id_con_ruta_uno_que_no_esta_y_con_la_orden_cancelada() {
        let banco = con_version_nueva();
        for id in ["../demo", "otra", ""] {
            assert_eq!(clave(quitar(&banco.contexto(), id)), Clave::NotInstalled);
        }
        banco.cancelar.store(true, Ordering::SeqCst);
        assert_eq!(quitar(&banco.contexto(), "demo"), Ok(Retirada::Cancelada));
        assert_eq!(tags(&banco), [par("demo", "v1.0.0")]);
    }

    /// Tiene el lock del registro como otro proceso hasta que `listo` o 4 s; antes de soltarlo, cancela la orden.
    /// Da si `listo` llegó a cumplirse.
    fn cancelar_en_la_espera<T>(
        banco: &Banco,
        listo: impl Fn() -> bool + Send,
        orden: impl FnOnce() -> T,
    ) -> (bool, T) {
        let lock = PathBuf::from(format!("{}.lock", banco.rutas.registro));
        fs::create_dir_all(lock.parent().unwrap()).unwrap();
        fs::write(&lock, "otro").unwrap();
        let cancelar = Arc::clone(&banco.cancelar);
        thread::scope(|ambito| {
            let hilo = ambito.spawn(move || {
                let mut visto = false;
                for _ in 0..400 {
                    visto = listo();
                    if visto {
                        break;
                    }
                    thread::sleep(Duration::from_millis(10));
                }
                cancelar.store(true, Ordering::SeqCst);
                fs::remove_file(&lock).unwrap();
                visto
            });
            let sale = orden();
            (hilo.join().unwrap(), sale)
        })
    }

    #[test]
    fn cancelar_mientras_se_espera_el_lock_no_quita_nada() {
        let banco = con_version_nueva();
        let desde = std::time::Instant::now();
        let (_, sale) = cancelar_en_la_espera(
            &banco,
            move || desde.elapsed() > Duration::from_millis(300),
            || quitar(&banco.contexto(), "demo"),
        );
        assert_eq!(sale, Ok(Retirada::Cancelada));
        assert_eq!(contenido(&appimage(&banco, "demo")), "bits");
        assert_eq!(tags(&banco), [par("demo", "v1.0.0")]);
    }

    #[test]
    fn la_appimage_llega_a_su_carpeta_antes_de_tomar_el_lock_y_no_queda_si_se_cancela() {
        let banco = banco(&[app("demo", "v1.0.0", b"bits")]);
        let aplicaciones = PathBuf::from(&banco.rutas.aplicaciones);
        let copiada = || {
            fs::read_dir(&aplicaciones).is_ok_and(|mut hay| {
                hay.any(|e| fs::read(e.unwrap().path()).is_ok_and(|datos| datos == b"bits"))
            })
        };
        let (visto, sale) =
            cancelar_en_la_espera(&banco, copiada, || instalar(&banco.contexto(), "demo"));
        assert!(visto, "se copia con el lock tomado");
        assert_eq!(sale, Ok(Instalacion::Cancelada));
        assert_eq!(fs::read_dir(&aplicaciones).unwrap().count(), 0);
        assert_eq!(banco.temporales(), 0);
    }

    thread_local! {
        static CARPETAS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    /// Actualiza `demo` sin que se pueda escribir en `carpetas` desde que la AppImage está en su sitio: el reloj corre
    /// entre colocarla y escribir su entrada.
    fn actualizar_bloqueando(banco: &Banco, carpetas: &[&str]) -> Result<Actualizacion, Fallo> {
        CARPETAS.set(carpetas.iter().map(|c| (*c).to_string()).collect());
        fn poner_modo(modo: u32) {
            CARPETAS.with_borrow(|carpetas| {
                for carpeta in carpetas {
                    fs::set_permissions(carpeta, fs::Permissions::from_mode(modo)).unwrap();
                }
            });
        }
        let ahora = || {
            poner_modo(0o500);
            UNIX_EPOCH
        };
        let ctx = Contexto {
            ahora,
            ..banco.contexto()
        };
        let sale = actualizar(&ctx, Some("demo")).unwrap().remove(0).resultado;
        poner_modo(0o700);
        let _ = fs::remove_file(format!("{}.lock", banco.rutas.registro));
        sale
    }

    fn respaldo(banco: &Banco) -> String {
        let mut hay = fs::read_dir(&banco.rutas.aplicaciones).unwrap();
        let ruta = hay.find_map(|e| {
            let ruta = e.unwrap().path();
            (ruta.extension()? == "bak").then_some(ruta)
        });
        ruta.expect("sin respaldo").to_str().unwrap().into()
    }

    #[test]
    fn si_no_se_borra_lo_que_sobra_queda_instalada_y_se_avisa() {
        let banco = con_version_nueva();
        let sale = actualizar_bloqueando(&banco, &[&banco.rutas.aplicaciones]);
        assert!(
            matches!(sale, Ok(Actualizacion::Intentada(Instalacion::Hecha(_)))),
            "{sale:?}"
        );
        assert_eq!(contenido(&appimage(&banco, "demo")), "new!");
        assert_eq!(tags(&banco), [par("demo", "v2.0.0")]);
        let avisos = banco.interfaz.avisos.borrow();
        let ultimo = avisos.last().unwrap();
        assert_eq!(ultimo.clave, Clave::Leftovers);
        assert_eq!(ultimo.valores[0], ("id", "demo".into()));
        let porque = &ultimo.valores[1].1;
        assert!(porque.contains(&respaldo(&banco)), "{porque}");
    }

    #[test]
    fn si_no_se_puede_deshacer_dice_donde_quedo_la_version_anterior() {
        let banco = con_version_nueva();
        let porque = motivo(actualizar_bloqueando(
            &banco,
            &[&banco.rutas.datos, &banco.rutas.aplicaciones],
        ));
        let copia = respaldo(&banco);
        assert_eq!(contenido(Path::new(&copia)), "bits");
        assert!(porque.starts_with("EACCES"), "{porque}");
        assert!(porque.contains("; could not undo: "), "{porque}");
        assert!(porque.ends_with(&copia), "{porque}");
    }

    #[test]
    fn registrar_no_pisa_lo_que_otro_proceso_apunto_de_otra_forma() {
        let nueva = |tipo, paquete: Option<&str>| {
            Entrada::nueva("demo", tipo, "2", "v2", "x", paquete.map(Into::into))
        };
        let (deb, nsis) = (TipoRegistro::Deb, TipoRegistro::Nsis);
        let paquete = Some("demo-pkg");
        for (hay, su_paquete, entrada, dice) in [
            (
                TipoRegistro::AppImage,
                None,
                nueva(deb, paquete),
                "appimage",
            ),
            (TipoRegistro::AppImage, None, nueva(nsis, None), "appimage"),
            (TipoRegistro::Script, None, nueva(deb, paquete), "script"),
            (deb, Some("otro-pkg"), nueva(deb, paquete), "otro-pkg"),
        ] {
            let banco = banco(&[]);
            banco.registrar("demo", hay, "v1", su_paquete);
            let porque = registrar(&banco.rutas, entrada, None).unwrap_err();
            assert!(porque.contains(dice), "{porque}");
            // Va dentro de «apt instaló… pero no se pudo registrar».
            assert!(!porque.contains("nothing was installed"), "{porque}");
            assert_eq!(tags(&banco), [par("demo", "v1")]);
        }
        let banco = banco(&[]);
        registrar(&banco.rutas, nueva(deb, paquete), None).unwrap();
        registrar(&banco.rutas, nueva(deb, paquete), None).unwrap();
        // El script que la persona aceptó sustituir.
        banco.registrar("demo", TipoRegistro::Script, "v1", None);
        let previa = banco.registro().productos.remove(0);
        registrar(&banco.rutas, nueva(deb, paquete), Some(&previa)).unwrap();
        assert_eq!(tags(&banco), [par("demo", "v2")]);
    }

    /// Llama a `usar` con el pedido de `demo`, cuya descarga es un archivo cualquiera.
    fn con_pedido<T>(
        banco: &Banco,
        previa: Option<&Entrada>,
        usar: impl FnOnce(&Contexto, &Pedido) -> T,
    ) -> T {
        let ctx = banco.contexto();
        let catalogo = ctx.cargar().unwrap();
        let producto = &catalogo.products[0];
        let descarga = &producto.platforms[&banco.plataforma][0];
        let archivo = banco.carpeta.0.join("descarga");
        fs::write(&archivo, b"bits").unwrap();
        let pedido = Pedido {
            producto,
            activo: descarga.asset.as_ref().unwrap(),
            instrucciones: descarga.instructions.as_ref(),
            archivo: &archivo,
            sha256: &crate::descarga::sha256_archivo(&archivo).unwrap(),
            previa,
            actualizando: false,
        };
        usar(&ctx, &pedido)
    }

    #[test]
    fn comprobar_registro_mira_el_tipo_y_el_paquete() {
        let banco = banco(&[deb("demo", "v2.0.0")]);
        banco.registrar("demo", TipoRegistro::Deb, "v1.0.0", Some("demo-pkg"));
        let registro = banco.registro();
        let comprobar = |previa, nuevo, paquete| {
            con_pedido(&banco, previa, |_, pedido| {
                pedido.comprobar_registro(&registro, nuevo, paquete)
            })
        };
        let previa = &registro.productos[0];
        for previa in [None, Some(previa)] {
            assert_eq!(
                comprobar(previa, TipoRegistro::Deb, Some("demo-pkg")),
                Ok(())
            );
            let valores = [
                ("id", "demo"),
                ("registered", "demo-pkg"),
                ("package", "otro"),
            ];
            assert_eq!(
                comprobar(previa, TipoRegistro::Deb, Some("otro")),
                Err(Fallo::nuevo(Clave::DebPackageChanged, &valores))
            );
            // Que ya fuera de otro tipo al empezar no lo hace sustituible.
            assert_eq!(
                clave(comprobar(previa, TipoRegistro::AppImage, None)),
                Clave::RegistryChanged
            );
        }
    }

    #[test]
    fn con_la_orden_cancelada_no_se_llega_a_preguntar() {
        let banco = banco(&[]);
        banco.cancelar.store(true, Ordering::SeqCst);
        let pregunta = Pregunta::QuitarNsis { id: "demo".into() };
        assert_eq!(banco.contexto().preguntar(pregunta), Err(Corte::Cancelada));
        assert!(banco.interfaz.preguntas.borrow().is_empty());
    }

    #[test]
    fn mudar_no_toca_lo_que_dejo_de_ser_una_appimage() {
        let banco = banco(&[]);
        banco.registrar("demo", TipoRegistro::Deb, "v1.0.0", Some("demo-pkg"));
        let antigua = poner_antigua(&banco, "demo");
        assert_eq!(mudar(&banco.contexto(), &banco.rutas, "demo"), Ok(()));
        assert_eq!(contenido(&antigua), "old");
        assert!(!appimage(&banco, "demo").exists());
        assert!(banco.interfaz.avisos.borrow().is_empty());
    }

    /// `demo` como deb o como NSIS, en su plataforma y con procesos que no arrancan y dicen de qué sistema eran.
    fn con_instalador(tipo: TipoRegistro) -> Banco {
        let mut banco = if tipo == TipoRegistro::Deb {
            banco(&[deb("demo", "v1.0.0")])
        } else {
            let asset = activo("a.exe", URL, b"bits");
            let descarga = json!([{ "type": "nsis", "asset": asset }]);
            let mut banco = banco(&[producto("demo", "v1.0.0", "windows-x64", descarga)]);
            banco.plataforma = Plataforma::WindowsX64;
            banco
        };
        banco.ejecutor = EjecutorDoble::con(&APT, |programa, _| {
            let de_apt = APT.contains(&programa);
            Err(FalloArranque {
                pide_elevacion: false,
                motivo: if de_apt { "apt" } else { "windows" }.into(),
            })
        });
        banco
    }

    /// `instalar_producto` con las rutas de Linux: las de Windows no existen aquí.
    fn instalar_demo(banco: &Banco) -> Result<Instalacion, Corte> {
        let ctx = banco.contexto();
        let catalogo = ctx.cargar().unwrap();
        instalar_producto(&ctx, &banco.rutas, &catalogo.products[0], None, false)
    }

    #[test]
    fn cancelar_con_un_deb_o_un_nsis_ya_descargado_no_llega_a_su_modulo() {
        for tipo in [TipoRegistro::Deb, TipoRegistro::Nsis] {
            let mut banco = con_instalador(tipo);
            let cancelar = Arc::clone(&banco.cancelar);
            banco.interfaz.al_avanzar = Box::new(move |_| {
                // Da tiempo a que la descarga acabe antes de cancelar.
                thread::sleep(Duration::from_millis(200));
                cancelar.store(true, Ordering::SeqCst);
            });
            assert_eq!(instalar_demo(&banco), Err(Corte::Cancelada));
            assert!(banco.ejecutor.llamadas.lock().unwrap().is_empty());
            assert_eq!(banco.temporales(), 0);
        }
    }

    #[test]
    fn un_deb_y_un_nsis_llegan_a_su_modulo_en_cada_orden() {
        // Lo que se espera es lo que contesta cada módulo llamado directamente, sea lo que sea.
        let tipos = [TipoRegistro::Deb, TipoRegistro::Nsis];
        let puestos = tipos.map(|tipo| {
            let banco = con_instalador(tipo);
            let esperado = con_pedido(&banco, None, |ctx, pedido| match tipo {
                TipoRegistro::Deb => deb::instalar(ctx, &banco.rutas, pedido),
                _ => nsis::instalar(ctx, &banco.rutas, pedido),
            });
            let esperado = esperado.expect_err("instaló sin procesos");
            banco.transporte.llamadas.lock().unwrap().clear();
            assert_eq!(instalar_demo(&banco).as_ref(), Err(&esperado));
            assert_eq!(*banco.transporte.llamadas.lock().unwrap(), [URL]);
            assert_eq!(banco.temporales(), 0);
            assert!(tags(&banco).is_empty());
            esperado
        });
        assert_ne!(puestos[0], puestos[1]);

        let quitados = tipos.map(|tipo| {
            let banco = con_instalador(tipo);
            let paquete = (tipo == TipoRegistro::Deb).then_some("demo-pkg");
            banco.registrar("demo", tipo, "v1.0.0", paquete);
            let entrada = banco.registro().productos.remove(0);
            // `quitar` calcula las rutas de la plataforma, y las de Windows no existen aquí.
            let ctx = Contexto {
                plataforma: Plataforma::LinuxX64,
                ..banco.contexto()
            };
            let esperado = match tipo {
                TipoRegistro::Deb => deb::quitar(&ctx, &banco.rutas, &entrada),
                _ => nsis::quitar(&ctx, &banco.rutas, &entrada),
            };
            let Err(Corte::Fallo(esperado)) = esperado else {
                panic!("{esperado:?}");
            };
            assert_eq!(quitar(&ctx, "demo").as_ref(), Err(&esperado));
            assert_eq!(tags(&banco), [par("demo", "v1.0.0")]);
            esperado
        });
        assert_ne!(quitados[0], quitados[1]);
    }
}
