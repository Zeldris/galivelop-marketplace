//! Instalar y quitar un paquete deb con `pkexec apt-get`: port de `installDeb` y `removeDeb` de
//! `src/client/commands.ts`. Sin terminal apt no puede preguntar, así que se corre con `-y` y lo que haría se enseña
//! antes, simulado sin privilegios.

use std::path::Path;

use super::{Contexto, Corte, Fallo, Instalado, Pedido, Pregunta};
use super::{con_registro, escribir, registrar};
use crate::archivo_registro::{con_lock_registro, leer_registro};
use crate::catalogo::{Plataforma, es_id_valido, tiene_control};
use crate::descarga::{Temporal, sha256_archivo};
use crate::disco::colocar;
use crate::mensajes::Clave;
use crate::registro::{Entrada, TipoRegistro, buscar_entrada, es_nombre_paquete, sin_entrada};
use crate::rutas::Rutas;

// Con su ruta, la de Debian: `pkexec` busca un nombre suelto en el `PATH` de la persona, y lo que hallara ahí correría
// como root.
pub(super) const APT_GET: &str = "/usr/bin/apt-get";
pub(super) const DPKG_DEB: &str = "/usr/bin/dpkg-deb";
pub(super) const PKEXEC: &str = "/usr/bin/pkexec";
const DPKG_QUERY: &str = "/usr/bin/dpkg-query";

/// Instala el deb de `pedido.archivo` y lo registra. Lo llama `ordenes` con la descarga ya comprobada y sin el lock.
pub(super) fn instalar(ctx: &Contexto, rutas: &Rutas, pedido: &Pedido) -> Result<Instalado, Corte> {
    let (id, activo) = (&pedido.producto.id, pedido.activo);
    if !es_id_valido(id) {
        return Err(format!("'{id}': not a valid product id").into());
    }
    // apt quiere un nombre acabado en `.deb`, y la ruta absoluta nunca se lee como una opción.
    let ruta = format!("{}/debs/{id}.deb", rutas.datos);
    let archivo = Path::new(&ruta);
    let _temporal = Temporal {
        ruta: archivo,
        conservar: false,
    };
    colocar(pedido.archivo, archivo, 0o600)?;

    // Los demás procesos de la persona pueden escribir en él: el que se lee, el que se acepta y el que recibe apt
    // tienen que ser el que se descargó.
    let publicada = activo.sha256.clone().filter(|s| !s.is_empty());
    let sin_cambios = |nombre: &str| -> Result<(), Corte> {
        if sha256_archivo(archivo)? == pedido.sha256 {
            return Ok(());
        }
        Err(Fallo::nuevo(Clave::DebChanged, &[("package", nombre)]).into())
    };
    sin_cambios(&mostrar(&activo.name))?;

    let args = ["-f", &ruta, "Package"].map(String::from);
    let (codigo, salida) = ctx
        .ejecutor
        .capturar(DPKG_DEB, &args)
        .map_err(|fallo| fallo.motivo)?;
    let paquete = salida.trim();
    if codigo != 0 || !es_nombre_paquete(paquete) {
        return Err(paquete_malo(&activo.name, paquete));
    }
    let comprobar_registro = || {
        con_registro(rutas, |registro| {
            Ok(pedido.comprobar_registro(registro, TipoRegistro::Deb, Some(paquete))?)
        })
    };
    comprobar_registro()?;
    ctx.avisar(
        Clave::DebPackage,
        &[("name", &activo.name), ("package", paquete)],
    );

    let apt = Apt {
        accion: "install",
        objeto: &ruta,
        fallida: Clave::DebFailed,
    };
    let simular = || {
        let mut cambios = apt.simular(ctx)?;
        // Que se quite el propio paquete (el de otra arquitectura) sí se enseña.
        olvidar(&mut cambios.se_instalan, paquete);
        Ok::<_, Corte>(cambios)
    };
    let mut cambios = simular()?;
    loop {
        ctx.preguntar(Pregunta::InstalarDeb {
            id: id.clone(),
            paquete: paquete.into(),
            sha256: publicada.clone(),
            tamano: activo.size,
            se_instalan: cambios.se_instalan.clone(),
            se_quitan: cambios.se_quitan.clone(),
        })?;
        let ahora = simular();
        comprobar_registro()?;
        // Lo último antes de apt, y antes de mirar la simulación: la de otro archivo no dice nada de este.
        sin_cambios(paquete)?;
        let ahora = ahora?;
        if ahora == cambios {
            break;
        }
        cambios = ahora;
    }
    ctx.seguir()?;
    apt.correr(ctx)?;

    // Ya está instalado: hasta apuntarlo no se mira la cancelación.
    let entrada = ctx.entrada(pedido.producto, TipoRegistro::Deb, Some(paquete.into()));
    registrar(rutas, entrada, pedido.previa).map_err(|motivo| {
        let valores = [("package", paquete), ("reason", motivo.as_str())];
        Fallo::nuevo(Clave::DebNotRegistered, &valores)
    })?;
    Ok(Instalado::Deb {
        version: pedido.producto.version.clone(),
        paquete: paquete.into(),
    })
}

/// Quita el paquete de `entrada` y la borra del registro. Se llama sin el lock. Si dpkg dice que el paquete ya no está,
/// solo borra la entrada: no hay nada que preguntar ni que elevar, así que tampoco hace falta `pkexec`.
pub(super) fn quitar(ctx: &Contexto, rutas: &Rutas, entrada: &Entrada) -> Result<(), Corte> {
    let id = entrada.id.as_str();
    let paquete = entrada.paquete.as_deref().unwrap_or_default();
    // Ya lo comprobó el registro al leerse; aquí, justo antes de llegar a una línea de órdenes.
    if !es_nombre_paquete(paquete) {
        return Err(paquete_malo(id, paquete));
    }
    if ya_no_esta(ctx, paquete) {
        ctx.seguir()?;
        // Entera: el mismo paquete, reinstalado entretanto por otro proceso, tiene otra fecha.
        return borrar_entrada(rutas, id, |e| e == entrada);
    }
    if !ctx.puede_deb() {
        return Err(Fallo::nuevo(Clave::CannotRemoveDeb, &[("id", id)]).into());
    }
    let apt = Apt {
        accion: "remove",
        objeto: paquete,
        fallida: Clave::RemoveFailed,
    };
    let simular = || {
        let mut cambios = apt.simular(ctx)?;
        olvidar(&mut cambios.se_quitan, paquete);
        Ok::<_, Corte>(cambios)
    };
    let mut cambios = simular()?;
    loop {
        ctx.preguntar(Pregunta::QuitarDeb {
            id: id.into(),
            paquete: paquete.into(),
            se_instalan: cambios.se_instalan.clone(),
            se_quitan: cambios.se_quitan.clone(),
        })?;
        let ahora = simular()?;
        if ahora == cambios {
            break;
        }
        cambios = ahora;
    }
    ctx.seguir()?;
    apt.correr(ctx)?;

    borrar_entrada(rutas, id, |e| {
        e.tipo == TipoRegistro::Deb && e.paquete.as_deref() == Some(paquete)
    })
}

/// Si dpkg dice con certeza que `paquete` no está: no lo conoce (código 1, sin salida) o su estado es `not-installed`.
/// Ante cualquier otra respuesta puede estar puesto, y olvidarlo lo dejaría sin rastro. Sin `apt-get` no se pregunta:
/// un dpkg suelto en otra distribución no conoce ningún paquete.
fn ya_no_esta(ctx: &Contexto, paquete: &str) -> bool {
    if ctx.plataforma != Plataforma::LinuxX64 || !ctx.ejecutor.existe(APT_GET) {
        return false;
    }
    let args = ["-W", "-f", "${db:Status-Status}", paquete].map(String::from);
    match ctx.ejecutor.capturar(DPKG_QUERY, &args) {
        Ok((1, salida)) => salida.is_empty(),
        Ok((0, salida)) => salida == "not-installed",
        _ => false,
    }
}

/// Borra la entrada de `id`, si sigue siendo `la_misma`.
fn borrar_entrada(
    rutas: &Rutas,
    id: &str,
    la_misma: impl Fn(&Entrada) -> bool,
) -> Result<(), Corte> {
    let registro = Path::new(&rutas.registro);
    con_lock_registro(registro, || {
        let actual = leer_registro(registro)?;
        if buscar_entrada(&actual, id).is_some_and(&la_misma) {
            escribir(rutas, &sin_entrada(&actual, id))?;
        }
        Ok(())
    })
    .map_err(|motivo| {
        let valores = [("id", id), ("reason", motivo.as_str())];
        Fallo::nuevo(Clave::RemovedNotUnregistered, &valores).into()
    })
}

/// Una orden de `apt-get`, para simularla y luego correrla igual.
struct Apt<'a> {
    accion: &'static str,
    /// El archivo o el paquete.
    objeto: &'a str,
    /// Lo que se dice si acaba con un código distinto de cero.
    fallida: Clave,
}

impl Apt<'_> {
    fn args<'s>(&'s self, antes: &[&'s str]) -> Vec<String> {
        [antes, &[self.accion, "-y", self.objeto]]
            .concat()
            .into_iter()
            .map(String::from)
            .collect()
    }

    fn fallo(&self, codigo: i32) -> Corte {
        Fallo::nuevo(self.fallida, &[("code", &codigo.to_string())]).into()
    }

    /// Lo que haría, sin privilegios.
    fn simular(&self, ctx: &Contexto) -> Result<Cambios, Corte> {
        let (codigo, salida) = ctx
            .ejecutor
            .capturar(APT_GET, &self.args(&["-s"]))
            .map_err(|fallo| fallo.motivo)?;
        if codigo != 0 {
            return Err(self.fallo(codigo));
        }
        Ok(leer_simulacion(&salida))
    }

    /// Nunca con el lock tomado: la contraseña puede tardar.
    fn correr(&self, ctx: &Contexto) -> Result<(), Corte> {
        let codigo = ctx
            .ejecutor
            .ejecutar(PKEXEC, &self.args(&[APT_GET]))
            .map_err(|fallo| fallo.motivo)?;
        match codigo {
            0 => Ok(()),
            // Los dos códigos propios de pkexec: 126, la persona cerró el diálogo de la contraseña; 127, sin
            // autorización o un error, que no se distingue de que `apt-get` no se pudiera arrancar.
            126 => Err(Corte::Rechazada),
            127 => Err(
                "pkexec ended with code 127: not authorised, or apt-get could not be run"
                    .to_owned()
                    .into(),
            ),
            _ => Err(self.fallo(codigo)),
        }
    }
}

/// Los paquetes que apt instala (o cambia de versión) y quita, ordenados y sin repetir.
#[derive(Debug, Default, PartialEq, Eq)]
struct Cambios {
    se_instalan: Vec<String>,
    se_quitan: Vec<String>,
}

/// Lee `Inst paquete[:arquitectura] [versión instalada] (versión nueva …)` y `Remv …`, que apt no traduce. `Purg` es el
/// `Remv` de quien tiene `APT::Get::Purge` en su configuración.
fn leer_simulacion(salida: &str) -> Cambios {
    let mut cambios = Cambios::default();
    for linea in salida.lines() {
        let Some((marca, resto)) = linea.split_once(' ') else {
            continue;
        };
        let lista = match marca {
            "Inst" => &mut cambios.se_instalan,
            "Remv" | "Purg" => &mut cambios.se_quitan,
            _ => continue,
        };
        if let Some(nombre) = resto.split_whitespace().next() {
            lista.push(mostrar(nombre));
        }
    }
    for lista in [&mut cambios.se_instalan, &mut cambios.se_quitan] {
        lista.sort();
        lista.dedup();
    }
    cambios
}

/// Saca de `lista` el paquete de la orden, que la pregunta ya nombra. apt solo le pone la arquitectura si no es la del
/// sistema; si salen las dos, la otra se queda.
fn olvidar(lista: &mut Vec<String>, paquete: &str) {
    let propio = lista.iter().position(|n| n == paquete).or_else(|| {
        lista.iter().position(|n| {
            n.split_once(':')
                .is_some_and(|(nombre, _)| nombre == paquete)
        })
    });
    if let Some(i) = propio {
        lista.remove(i);
    }
}

fn paquete_malo(nombre: &str, paquete: &str) -> Corte {
    let valores = [("name", nombre), ("package", &mostrar(paquete))];
    Fallo::nuevo(Clave::BadPackage, &valores).into()
}

/// `shown`: un texto ajeno sin caracteres de control y corto.
fn mostrar(texto: &str) -> String {
    let limpio = |c: char| {
        if tiene_control(c.encode_utf8(&mut [0; 4])) {
            '?'
        } else {
            c
        }
    };
    texto.chars().take(100).map(limpio).collect()
}

#[cfg(all(test, unix))]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;
    use std::time::Duration;

    use serde_json::json;

    use super::*;
    use crate::ejecutor::FalloArranque;
    use crate::ejecutor::doble::EjecutorDoble;
    use crate::ordenes::doble::{Banco, InterfazDoble, activo, apuntar, producto};
    use crate::ordenes::{self, Actualizacion, Instalacion, Retirada};

    const URL: &str = "https://x.test/a";
    const APT: [&str; 3] = [APT_GET, DPKG_DEB, PKEXEC];
    type Salida = Result<(i32, String), FalloArranque>;

    const INST: &str = "NOTE: This is only a simulation!\n\
        Remv vieja [1.0]\n\
        Inst libx:i386 [1.0] (1.1 Debian:12/stable [i386]) []\n\
        Inst demo-app (2.0 local-deb [amd64])\n\
        Conf demo-app (2.0 local-deb [amd64])\n";
    const REMV: &str = "Remv plugin [1.0] [demo-app ]\nRemv demo-app [1.0]\n";

    /// Un sistema donde todo va bien.
    fn sistema(programa: &str, args: &[String]) -> Salida {
        let salida = match (programa, args.get(1).map(String::as_str)) {
            (DPKG_DEB, _) => "demo-app\n",
            (DPKG_QUERY, _) => "installed",
            (APT_GET, Some("install")) => INST,
            (APT_GET, Some("remove")) => REMV,
            _ => "",
        };
        Ok((0, salida.into()))
    }

    /// `demo` v2.0.0 en el catálogo, un deb con `bits`.
    fn banco() -> Banco {
        let mut banco = Banco::nuevo();
        catalogar(&banco, true);
        banco.servir(&[(URL, b"bits")]);
        banco.ejecutor = EjecutorDoble::con(&APT, sistema);
        banco
    }

    fn catalogar(banco: &Banco, con_sha256: bool) {
        let mut asset = activo("demo_2.0_amd64.deb", URL, b"bits");
        if !con_sha256 {
            asset.as_object_mut().unwrap().remove("sha256");
        }
        let descargas = json!([{ "type": "deb", "asset": asset }]);
        banco.catalogar(&[producto("demo", "v2.0.0", "linux-x64", descargas)]);
    }

    /// El mismo sistema, salvo lo que conteste `otro`.
    fn sustituir(
        banco: &mut Banco,
        otro: impl Fn(&str, &[String]) -> Option<Salida> + Send + Sync + 'static,
    ) {
        banco.ejecutor = EjecutorDoble::con(&APT, move |programa, args| {
            otro(programa, args).unwrap_or_else(|| sistema(programa, args))
        });
    }

    /// Hace `algo` mientras corre pkexec.
    fn en_pkexec(banco: &mut Banco, algo: impl Fn() + Send + Sync + 'static) {
        sustituir(banco, move |programa, _| {
            if programa == PKEXEC {
                algo();
            }
            None
        });
    }

    /// `primera` en la primera simulación y `luego` en las demás.
    fn simulaciones(banco: &mut Banco, primera: (i32, &'static str), luego: (i32, &'static str)) {
        secuencia(banco, vec![primera, luego]);
    }

    /// Una respuesta por simulación; la última vale también para las que sigan.
    fn secuencia(banco: &mut Banco, respuestas: Vec<(i32, &'static str)>) {
        let van = AtomicUsize::new(0);
        sustituir(banco, move |programa, _| {
            (programa == APT_GET).then(|| {
                let i = van.fetch_add(1, Ordering::SeqCst);
                let (codigo, salida) = respuestas[i.min(respuestas.len() - 1)];
                Ok((codigo, salida.into()))
            })
        });
    }

    fn sha256_de(contenido: &[u8]) -> String {
        activo("", "", contenido)["sha256"].as_str().unwrap().into()
    }

    fn deb(banco: &Banco) -> PathBuf {
        Path::new(&banco.rutas.datos).join("debs/demo.deb")
    }

    fn poner(banco: &Banco) -> Result<Instalacion, Fallo> {
        let hecho = ordenes::instalar(&banco.contexto(), "demo");
        // En toda salida se borran los dos.
        assert!(!deb(banco).exists());
        assert_eq!(banco.temporales(), 0);
        hecho
    }

    fn sacar(banco: &Banco) -> Result<Retirada, Fallo> {
        ordenes::quitar(&banco.contexto(), "demo")
    }

    fn hecha() -> Result<Instalacion, Fallo> {
        Ok(Instalacion::Hecha(Instalado::Deb {
            version: "2.0.0".into(),
            paquete: "demo-app".into(),
        }))
    }

    const SACADA: Result<Retirada, Fallo> = Ok(Retirada::Hecha { conservadas: None });

    fn llamadas(banco: &Banco) -> Vec<String> {
        let llamadas = banco.ejecutor.llamadas.lock().unwrap();
        llamadas.iter().map(|l| l.join(" ")).collect()
    }

    fn simuladas(banco: &Banco) -> usize {
        let llamadas = llamadas(banco);
        llamadas.iter().filter(|l| l.starts_with(APT_GET)).count()
    }

    fn con_pkexec(banco: &Banco) -> bool {
        llamadas(banco).iter().any(|l| l.starts_with(PKEXEC))
    }

    fn preguntas(banco: &Banco) -> usize {
        banco.interfaz.preguntas.borrow().len()
    }

    /// `(tipo, tag, paquete)` de lo registrado.
    fn registrado(banco: &Banco) -> Vec<(TipoRegistro, String, Option<String>)> {
        let productos = banco.registro().productos;
        productos
            .into_iter()
            .map(|e| (e.tipo, e.tag, e.paquete))
            .collect()
    }

    fn como_deb(tag: &str, paquete: &str) -> Vec<(TipoRegistro, String, Option<String>)> {
        vec![(TipoRegistro::Deb, tag.into(), Some(paquete.into()))]
    }

    fn ya_puesto(paquete: &str) -> Banco {
        let banco = banco();
        banco.registrar("demo", TipoRegistro::Deb, "v1.0.0", Some(paquete));
        banco
    }

    fn entrada(tipo: TipoRegistro, paquete: Option<&str>) -> Entrada {
        let fecha = "2026-01-01T00:00:00.000Z";
        Entrada::nueva("demo", tipo, "9", "v9", fecha, paquete.map(Into::into))
    }

    fn falla(clave: Clave, valores: &[(&'static str, &str)]) -> Fallo {
        Fallo::nuevo(clave, valores)
    }

    #[test]
    fn lee_la_simulacion() {
        let salida = "Reading package lists...\nInst\nInst \nInstalando x\n Inst sangrada (1)\n\
            Inst b [1.0] (1.1 Debian:12/stable [amd64]) [c:amd64 ]\nInst a:i386 (2 X [i386])\n\
            Inst b (1.1)\nConf b (1.1)\nRemv z [1]\nPurg y:i386 [1]\nInst Rara\u{1b}[31m (1)\n";
        let cambios = leer_simulacion(salida);
        assert_eq!(cambios.se_instalan, ["Rara?[31m", "a:i386", "b"]);
        assert_eq!(cambios.se_quitan, ["y:i386", "z"]);
        assert_eq!(leer_simulacion(""), Cambios::default());
    }

    #[test]
    fn olvida_solo_el_paquete_de_la_orden() {
        let casos: [(&[&str], &[&str]); 4] = [
            (&["demo", "demo-data"], &["demo-data"]),
            (&["demo-data", "demo:i386"], &["demo-data"]),
            (&["demo:i386", "demo"], &["demo:i386"]),
            (&["demo-data"], &["demo-data"]),
        ];
        for (lista, quedan) in casos {
            let mut lista: Vec<String> = lista.iter().map(|n| n.to_string()).collect();
            olvidar(&mut lista, "demo");
            assert_eq!(lista, quedan);
        }
    }

    #[test]
    fn instala_con_pkexec_y_registra_el_paquete() {
        let mut banco = banco();
        let (archivo, lock) = (deb(&banco), format!("{}.lock", banco.rutas.registro));
        en_pkexec(&mut banco, move || {
            assert_eq!(fs::read(&archivo).unwrap(), b"bits");
            let modo = fs::metadata(&archivo).unwrap().permissions().mode();
            assert_eq!(modo & 0o777, 0o600);
            assert!(!Path::new(&lock).exists(), "pkexec con el lock tomado");
        });
        assert_eq!(poner(&banco), hecha());
        let ruta = deb(&banco);
        assert!(ruta.is_absolute());
        let ruta = ruta.display();
        let simulada = format!("/usr/bin/apt-get -s install -y {ruta}");
        assert_eq!(
            llamadas(&banco),
            [
                format!("/usr/bin/dpkg-deb -f {ruta} Package"),
                simulada.clone(),
                simulada,
                format!("/usr/bin/pkexec /usr/bin/apt-get install -y {ruta}"),
            ]
        );
        let sha256 = Some(sha256_de(b"bits"));
        assert_eq!(
            *banco.interfaz.preguntas.borrow(),
            [Pregunta::InstalarDeb {
                id: "demo".into(),
                paquete: "demo-app".into(),
                sha256,
                tamano: 4,
                se_instalan: vec!["libx:i386".into()],
                se_quitan: vec!["vieja".into()],
            }]
        );
        assert!(banco.interfaz.claves().contains(&Clave::DebPackage));
        assert_eq!(registrado(&banco), como_deb("v2.0.0", "demo-app"));
    }

    #[test]
    fn actualiza_el_mismo_paquete() {
        let banco = ya_puesto("demo-app");
        let hechos = ordenes::actualizar(&banco.contexto(), Some("demo")).unwrap();
        assert_eq!(
            hechos[0].resultado,
            hecha().map(Actualizacion::Intentada),
            "{hechos:?}"
        );
        assert_eq!(registrado(&banco), como_deb("v2.0.0", "demo-app"));
    }

    #[test]
    fn un_no_no_instala_nada() {
        let mut banco = banco();
        banco.interfaz = InterfazDoble::con(|_| false);
        assert_eq!(poner(&banco), Ok(Instalacion::Rechazada));
        assert!(!con_pkexec(&banco));
        assert!(registrado(&banco).is_empty());
    }

    #[test]
    fn un_nombre_de_paquete_malo_se_rechaza_antes_de_preguntar() {
        let casos = [
            (0, "-y"),
            (0, "Demo"),
            (0, "a"),
            (0, "demo;rm"),
            (0, ""),
            (0, "demo\u{1b}x"),
            (2, "demo-app"),
        ];
        for (codigo, nombre) in casos {
            let mut banco = banco();
            sustituir(&mut banco, move |programa, _| {
                (programa == DPKG_DEB).then(|| Ok((codigo, format!("{nombre}\n"))))
            });
            let valores = [
                ("name", "demo_2.0_amd64.deb"),
                ("package", &nombre.replace('\u{1b}', "?")),
            ];
            assert_eq!(poner(&banco), Err(falla(Clave::BadPackage, &valores)));
            assert_eq!((preguntas(&banco), llamadas(&banco).len()), (0, 1));
        }
    }

    #[test]
    fn un_archivo_cambiado_mientras_se_pregunta_no_se_instala() {
        for con_sha256 in [true, false] {
            let mut banco = banco();
            catalogar(&banco, con_sha256);
            // La simulación del cambiado falla, pero lo que se dice es que cambió.
            simulaciones(&mut banco, (0, INST), (100, ""));
            let archivo = deb(&banco);
            banco.interfaz = InterfazDoble::con(move |pregunta| {
                if let Pregunta::InstalarDeb { sha256, .. } = pregunta {
                    assert_eq!(sha256.is_some(), con_sha256);
                    fs::write(&archivo, "otro").unwrap();
                }
                true
            });
            let valores = [("package", "demo-app")];
            assert_eq!(poner(&banco), Err(falla(Clave::DebChanged, &valores)));
            assert!(!con_pkexec(&banco));
            assert!(registrado(&banco).is_empty());
        }
    }

    #[test]
    fn un_archivo_cambiado_en_la_segunda_simulacion_no_se_instala() {
        // Lo cambia otro proceso mientras se simula, o después, mientras se espera el lock que él tiene.
        for (con_sha256, con_lock) in [(true, false), (false, false), (true, true), (false, true)] {
            let mut banco = banco();
            catalogar(&banco, con_sha256);
            let (archivo, van) = (deb(&banco), AtomicUsize::new(0));
            let lock = format!("{}.lock", banco.rutas.registro);
            sustituir(&mut banco, move |programa, _| {
                if programa == APT_GET && van.fetch_add(1, Ordering::SeqCst) == 1 {
                    if con_lock {
                        fs::write(&lock, "otro").unwrap();
                        let (lock, archivo) = (lock.clone(), archivo.clone());
                        thread::spawn(move || {
                            thread::sleep(Duration::from_millis(200));
                            fs::write(archivo, "otro").unwrap();
                            fs::remove_file(lock).unwrap();
                        });
                    } else {
                        fs::write(&archivo, "otro").unwrap();
                    }
                }
                None
            });
            let valores = [("package", "demo-app")];
            assert_eq!(poner(&banco), Err(falla(Clave::DebChanged, &valores)));
            assert_eq!((simuladas(&banco), con_pkexec(&banco)), (2, false));
            assert!(registrado(&banco).is_empty());
        }
    }

    /// Llama a `instalar` de este módulo con el id `id` y un temporal con `contenido`, que al descargarse tenía `bits`.
    fn directo(banco: &Banco, id: &str, contenido: &str) -> Result<Instalado, Corte> {
        let ctx = banco.contexto();
        let mut producto = ctx.cargar().unwrap().products.remove(0);
        producto.id = id.into();
        let descarga = producto.platforms[&banco.plataforma][0].clone();
        let archivo = banco.carpeta.0.join("descarga.part");
        fs::write(&archivo, contenido).unwrap();
        let pedido = Pedido {
            producto: &producto,
            activo: descarga.asset.as_ref().unwrap(),
            instrucciones: None,
            archivo: &archivo,
            sha256: &sha256_de(b"bits"),
            previa: None,
            actualizando: false,
        };
        instalar(&ctx, &banco.rutas, &pedido)
    }

    #[test]
    fn un_archivo_que_no_es_el_descargado_no_llega_a_dpkg_deb() {
        for con_sha256 in [true, false] {
            let banco = banco();
            catalogar(&banco, con_sha256);
            let valores = [("package", "demo_2.0_amd64.deb")];
            assert_eq!(
                directo(&banco, "demo", "evil"),
                Err(falla(Clave::DebChanged, &valores).into())
            );
            assert!(llamadas(&banco).is_empty());
            assert!(!deb(&banco).exists());
        }
    }

    #[test]
    fn un_id_malo_no_sale_de_su_carpeta() {
        let banco = banco();
        assert_eq!(
            directo(&banco, "../demo", "bits"),
            Err("'../demo': not a valid product id".to_owned().into())
        );
        assert!(llamadas(&banco).is_empty());
    }

    #[test]
    fn otro_paquete_que_el_registrado_se_rechaza_tambien_al_instalar() {
        let valores = [
            ("id", "demo"),
            ("registered", "old-app"),
            ("package", "demo-app"),
        ];
        let esperado = falla(Clave::DebPackageChanged, &valores);
        for actualizando in [false, true] {
            let banco = ya_puesto("old-app");
            let fallo = if actualizando {
                let mut hechos = ordenes::actualizar(&banco.contexto(), None).unwrap();
                hechos.remove(0).resultado.unwrap_err()
            } else {
                poner(&banco).unwrap_err()
            };
            assert_eq!(fallo, esperado);
            assert_eq!((preguntas(&banco), llamadas(&banco).len()), (0, 1));
            assert_eq!(registrado(&banco), como_deb("v1.0.0", "old-app"));
        }
    }

    #[test]
    fn si_el_registro_cambia_mientras_se_pregunta_no_se_instala() {
        let casos = [
            (TipoRegistro::Deb, Some("old-app"), Clave::DebPackageChanged),
            (TipoRegistro::AppImage, None, Clave::RegistryChanged),
        ];
        for (tipo, paquete, clave) in casos {
            let mut banco = banco();
            let rutas = banco.rutas.clone();
            banco.interfaz = InterfazDoble::con(move |_| {
                apuntar(&rutas, entrada(tipo, paquete));
                true
            });
            assert_eq!(poner(&banco).unwrap_err().mensaje.clave, clave);
            assert!(!con_pkexec(&banco));
        }
    }

    #[test]
    fn una_simulacion_fallida_para_ahi() {
        let fallos = [((100, INST), (0, INST), 0), ((0, INST), (100, INST), 1)];
        for (primera, luego, preguntadas) in fallos {
            let mut banco = banco();
            simulaciones(&mut banco, primera, luego);
            let valores = [("code", "100")];
            assert_eq!(poner(&banco), Err(falla(Clave::DebFailed, &valores)));
            assert_eq!(preguntas(&banco), preguntadas);
            assert!(!con_pkexec(&banco));

            let mut banco = ya_puesto("demo-app");
            simulaciones(&mut banco, primera, luego);
            assert_eq!(sacar(&banco), Err(falla(Clave::RemoveFailed, &valores)));
            assert_eq!(preguntas(&banco), preguntadas);
            assert!(!con_pkexec(&banco));
        }
    }

    /// Lo que se quita según cada pregunta.
    fn quitados(banco: &Banco) -> Vec<Vec<String>> {
        let preguntas = banco.interfaz.preguntas.borrow();
        preguntas
            .iter()
            .map(|pregunta| match pregunta {
                Pregunta::InstalarDeb { se_quitan, .. } | Pregunta::QuitarDeb { se_quitan, .. } => {
                    se_quitan.clone()
                }
                otra => panic!("{otra:?}"),
            })
            .collect()
    }

    #[test]
    fn si_la_simulacion_cambia_se_pregunta_otra_vez() {
        let dos = [vec!["uno".to_owned()], vec!["dos".to_owned()]];
        let cambia = |banco: &mut Banco| {
            simulaciones(banco, (0, "Remv uno [1]\n"), (0, "Remv dos [1]\n"));
        };
        for acepta in [true, false] {
            // El segundo no, el de lo nuevo, también vale.
            let responde = move |p: &Pregunta| {
                acepta
                    || matches!(p, Pregunta::InstalarDeb { se_quitan, .. }
                        | Pregunta::QuitarDeb { se_quitan, .. } if se_quitan == &["uno"])
            };
            let mut banco = banco();
            cambia(&mut banco);
            banco.interfaz = InterfazDoble::con(responde);
            let esperado = if acepta {
                hecha()
            } else {
                Ok(Instalacion::Rechazada)
            };
            assert_eq!(poner(&banco), esperado);
            assert_eq!(quitados(&banco), dos);
            assert_eq!(con_pkexec(&banco), acepta);

            let mut banco = ya_puesto("demo-app");
            cambia(&mut banco);
            banco.interfaz = InterfazDoble::con(responde);
            let esperado = if acepta {
                SACADA
            } else {
                Ok(Retirada::Rechazada)
            };
            assert_eq!(sacar(&banco), esperado);
            assert_eq!(quitados(&banco), dos);
            assert_eq!(con_pkexec(&banco), acepta);
        }
    }

    #[test]
    fn se_pregunta_hasta_que_dos_simulaciones_seguidas_coinciden() {
        let cambia = |banco: &mut Banco| {
            let [uno, dos, tres] = ["Remv uno [1]\n", "Remv dos [1]\n", "Remv tres [1]\n"];
            secuencia(banco, vec![(0, uno), (0, dos), (0, tres), (0, tres)]);
        };
        let tres = [["uno"], ["dos"], ["tres"]];

        let mut banco = banco();
        cambia(&mut banco);
        assert_eq!(poner(&banco), hecha());
        assert_eq!(quitados(&banco), tres);
        assert_eq!((simuladas(&banco), con_pkexec(&banco)), (4, true));

        let mut banco = ya_puesto("demo-app");
        cambia(&mut banco);
        assert_eq!(sacar(&banco), SACADA);
        assert_eq!(quitados(&banco), tres);
        assert_eq!((simuladas(&banco), con_pkexec(&banco)), (4, true));
    }

    #[test]
    fn un_paquete_mas_que_se_instala_tambien_se_pregunta() {
        let cambia = |banco: &mut Banco| {
            simulaciones(
                banco,
                (0, "Remv x [1]\n"),
                (0, "Remv x [1]\nInst liby (1)\n"),
            );
        };
        let instalados = |banco: &Banco| -> Vec<Vec<String>> {
            let preguntas = banco.interfaz.preguntas.borrow();
            preguntas
                .iter()
                .map(|pregunta| match pregunta {
                    Pregunta::InstalarDeb { se_instalan, .. }
                    | Pregunta::QuitarDeb { se_instalan, .. } => se_instalan.clone(),
                    otra => panic!("{otra:?}"),
                })
                .collect()
        };
        let dos = [vec![], vec!["liby".to_owned()]];

        let mut banco = banco();
        cambia(&mut banco);
        assert_eq!(poner(&banco), hecha());
        assert_eq!(instalados(&banco), dos);

        let mut banco = ya_puesto("demo-app");
        cambia(&mut banco);
        assert_eq!(sacar(&banco), SACADA);
        assert_eq!(instalados(&banco), dos);
    }

    #[test]
    fn los_codigos_de_pkexec_y_de_apt() {
        let en_ingles = |motivo: &str| Some(Fallo::from(motivo.to_owned()));
        let sin_permiso = "pkexec ended with code 127: not authorised, or apt-get could not be run";
        // `None`: decir que no, no un error.
        let casos = |clave| {
            [
                (Ok(126), None),
                (Ok(127), en_ingles(sin_permiso)),
                (Ok(100), Some(falla(clave, &[("code", "100")]))),
                (Err("no arranca"), en_ingles("no arranca")),
            ]
        };
        let sale = |banco: &mut Banco, codigo: Result<i32, &'static str>| {
            sustituir(banco, move |programa, _| {
                (programa == PKEXEC).then(|| match codigo {
                    Ok(codigo) => Ok((codigo, String::new())),
                    Err(motivo) => Err(FalloArranque {
                        pide_elevacion: false,
                        motivo: motivo.into(),
                    }),
                })
            });
        };
        for (codigo, fallo) in casos(Clave::DebFailed) {
            let mut banco = banco();
            sale(&mut banco, codigo);
            assert_eq!(poner(&banco), fallo.map_or(Ok(Instalacion::Rechazada), Err));
            assert!(registrado(&banco).is_empty());
        }
        for (codigo, fallo) in casos(Clave::RemoveFailed) {
            let mut banco = ya_puesto("demo-app");
            sale(&mut banco, codigo);
            assert_eq!(sacar(&banco), fallo.map_or(Ok(Retirada::Rechazada), Err));
            assert_eq!(registrado(&banco), como_deb("v1.0.0", "demo-app"));
        }
    }

    #[test]
    fn cancelar_vale_hasta_pkexec_y_ya_no_despues() {
        // Cancela en la segunda simulación o en pkexec.
        let cancela = |banco: &mut Banco, en: &'static str| {
            let (cancelar, van) = (Arc::clone(&banco.cancelar), AtomicUsize::new(0));
            sustituir(banco, move |programa, _| {
                let toca =
                    programa == en && (en == PKEXEC || van.fetch_add(1, Ordering::SeqCst) == 1);
                if toca {
                    cancelar.store(true, Ordering::SeqCst);
                }
                None
            });
        };
        let mut antes = banco();
        cancela(&mut antes, APT_GET);
        assert_eq!(poner(&antes), Ok(Instalacion::Cancelada));
        assert!(!con_pkexec(&antes));
        let mut antes = ya_puesto("demo-app");
        cancela(&mut antes, APT_GET);
        assert_eq!(sacar(&antes), Ok(Retirada::Cancelada));
        assert!(!con_pkexec(&antes));

        let mut durante = banco();
        cancela(&mut durante, PKEXEC);
        assert_eq!(poner(&durante), hecha());
        assert_eq!(registrado(&durante), como_deb("v2.0.0", "demo-app"));
        let mut durante = ya_puesto("demo-app");
        cancela(&mut durante, PKEXEC);
        assert_eq!(sacar(&durante), SACADA);
        assert!(registrado(&durante).is_empty());
    }

    #[test]
    fn instalado_sin_poder_registrarlo_lo_dice() {
        let mut roto = banco();
        let registro = roto.rutas.registro.clone();
        en_pkexec(&mut roto, move || fs::write(&registro, "{").unwrap());
        let mut pisado = banco();
        let rutas = pisado.rutas.clone();
        en_pkexec(&mut pisado, move || {
            apuntar(&rutas, entrada(TipoRegistro::Deb, Some("otro-app")));
        });
        for (banco, motivo) in [(&roto, "installed.json"), (&pisado, "otro-app")] {
            let mensaje = poner(banco).unwrap_err().mensaje;
            assert_eq!(mensaje.clave, Clave::DebNotRegistered);
            assert_eq!(mensaje.valores[0], ("package", "demo-app".into()));
            assert!(mensaje.valores[1].1.contains(motivo), "{mensaje:?}");
        }
        assert_eq!(registrado(&pisado), como_deb("v9", "otro-app"));
    }

    #[test]
    fn quita_con_pkexec_y_borra_la_entrada() {
        let mut banco = ya_puesto("demo-app");
        let lock = format!("{}.lock", banco.rutas.registro);
        en_pkexec(&mut banco, move || {
            assert!(!Path::new(&lock).exists(), "pkexec con el lock tomado");
        });
        assert_eq!(sacar(&banco), SACADA);
        assert_eq!(
            llamadas(&banco),
            [
                CONSULTA,
                "/usr/bin/apt-get -s remove -y demo-app",
                "/usr/bin/apt-get -s remove -y demo-app",
                "/usr/bin/pkexec /usr/bin/apt-get remove -y demo-app",
            ]
        );
        assert_eq!(
            *banco.interfaz.preguntas.borrow(),
            [Pregunta::QuitarDeb {
                id: "demo".into(),
                paquete: "demo-app".into(),
                se_instalan: vec![],
                se_quitan: vec!["plugin".into()],
            }]
        );
        assert!(registrado(&banco).is_empty());
    }

    #[test]
    fn un_no_o_un_sistema_sin_apt_conservan_la_entrada() {
        let mut banco = ya_puesto("demo-app");
        banco.interfaz = InterfazDoble::con(|_| false);
        assert_eq!(sacar(&banco), Ok(Retirada::Rechazada));
        assert!(!con_pkexec(&banco));
        assert_eq!(registrado(&banco), como_deb("v1.0.0", "demo-app"));

        let mut banco = ya_puesto("demo-app");
        banco.ejecutor = EjecutorDoble::con(&[APT_GET, DPKG_DEB], sistema);
        let valores = [("id", "demo")];
        assert_eq!(sacar(&banco), Err(falla(Clave::CannotRemoveDeb, &valores)));
        assert_eq!(preguntas(&banco), 0);
        assert_eq!(llamadas(&banco), [CONSULTA]);
        assert_eq!(registrado(&banco), como_deb("v1.0.0", "demo-app"));
    }

    #[test]
    fn quitar_no_pasa_a_apt_un_nombre_malo() {
        let banco = banco();
        for (paquete, visto) in [(Some("--purge"), "--purge"), (None, "")] {
            let entrada = entrada(TipoRegistro::Deb, paquete);
            let valores = [("name", "demo"), ("package", visto)];
            assert_eq!(
                quitar(&banco.contexto(), &banco.rutas, &entrada),
                Err(falla(Clave::BadPackage, &valores).into())
            );
        }
        assert!(llamadas(&banco).is_empty());
    }

    const CONSULTA: &str = "/usr/bin/dpkg-query -W -f ${db:Status-Status} demo-app";

    /// Un sistema que contesta `consulta` a dpkg-query, y donde apt ya no conoce el paquete.
    fn con_consulta(banco: &mut Banco, en_path: &[&'static str], consulta: Salida) {
        banco.ejecutor = EjecutorDoble::con(en_path, move |programa, args| match programa {
            DPKG_QUERY => consulta.clone(),
            APT_GET => Ok((100, String::new())),
            _ => sistema(programa, args),
        });
    }

    #[test]
    fn un_paquete_que_dpkg_no_tiene_se_olvida_sin_apt_ni_pkexec() {
        let certezas = [(1, ""), (0, "not-installed")];
        // Tampoco hace falta `pkexec`: no hay nada que elevar.
        for en_path in [&APT[..], &[APT_GET, DPKG_DEB]] {
            for (codigo, estado) in certezas {
                let mut banco = ya_puesto("demo-app");
                con_consulta(&mut banco, en_path, Ok((codigo, estado.into())));
                assert_eq!(sacar(&banco), SACADA, "{codigo} {estado:?} {en_path:?}");
                assert_eq!(llamadas(&banco), [CONSULTA]);
                assert_eq!(preguntas(&banco), 0);
                assert!(registrado(&banco).is_empty());
            }
        }
    }

    #[test]
    fn en_la_duda_no_se_olvida_el_paquete() {
        let dudas = [
            Ok((0, "config-files")),
            Ok((0, "installed")),
            Ok((0, "half-installed")),
            Ok((0, "unpacked")),
            Ok((0, "")),
            Ok((0, "not-installedinstalled")),
            Ok((1, "installed")),
            Ok((2, "")),
            Ok((2, "not-installed")),
            Ok((137, "")),
            Err("no arranca"),
        ];
        for duda in dudas {
            let mut banco = ya_puesto("demo-app");
            let consulta = duda
                .map(|(codigo, estado)| (codigo, estado.to_owned()))
                .map_err(|motivo| FalloArranque {
                    pide_elevacion: false,
                    motivo: motivo.into(),
                });
            con_consulta(&mut banco, &APT, consulta);
            let valores = [("code", "100")];
            assert_eq!(
                sacar(&banco),
                Err(falla(Clave::RemoveFailed, &valores)),
                "{duda:?}"
            );
            assert_eq!((simuladas(&banco), preguntas(&banco)), (1, 0));
            assert_eq!(registrado(&banco), como_deb("v1.0.0", "demo-app"));
        }
    }

    #[test]
    fn sin_apt_get_no_se_cree_a_un_dpkg_suelto() {
        let mut banco = ya_puesto("demo-app");
        con_consulta(&mut banco, &[DPKG_DEB, PKEXEC], Ok((1, String::new())));
        let valores = [("id", "demo")];
        assert_eq!(sacar(&banco), Err(falla(Clave::CannotRemoveDeb, &valores)));
        assert!(llamadas(&banco).is_empty());
        assert_eq!(registrado(&banco), como_deb("v1.0.0", "demo-app"));
    }

    #[test]
    fn fuera_de_linux_no_se_pregunta_a_dpkg() {
        let mut banco = ya_puesto("demo-app");
        con_consulta(&mut banco, &APT, Ok((1, String::new())));
        banco.plataforma = Plataforma::WindowsX64;
        let entrada = banco.registro().productos.remove(0);
        // Sin pasar por `ordenes`, que calcula las rutas de Windows, y aquí no existen.
        assert_eq!(
            quitar(&banco.contexto(), &banco.rutas, &entrada),
            Err(falla(Clave::CannotRemoveDeb, &[("id", "demo")]).into())
        );
        assert!(llamadas(&banco).is_empty());
        assert_eq!(registrado(&banco), como_deb("v1.0.0", "demo-app"));
    }

    #[test]
    fn olvidar_no_borra_la_entrada_que_cambio_entretanto() {
        // El último es el mismo paquete, reinstalado.
        for (tipo, paquete) in [
            (TipoRegistro::Deb, Some("otro-app")),
            (TipoRegistro::AppImage, None),
            (TipoRegistro::Deb, Some("demo-app")),
        ] {
            let mut banco = ya_puesto("demo-app");
            let rutas = banco.rutas.clone();
            sustituir(&mut banco, move |programa, _| {
                (programa == DPKG_QUERY).then(|| {
                    apuntar(&rutas, entrada(tipo, paquete));
                    Ok((1, String::new()))
                })
            });
            assert_eq!(sacar(&banco), SACADA);
            assert_eq!(llamadas(&banco), [CONSULTA]);
            let queda = (tipo, "v9".to_owned(), paquete.map(String::from));
            assert_eq!(registrado(&banco), [queda]);
        }
    }

    #[test]
    fn cancelar_durante_la_consulta_no_olvida_nada() {
        let mut banco = ya_puesto("demo-app");
        let cancelar = Arc::clone(&banco.cancelar);
        sustituir(&mut banco, move |programa, _| {
            (programa == DPKG_QUERY).then(|| {
                cancelar.store(true, Ordering::SeqCst);
                Ok((1, String::new()))
            })
        });
        assert_eq!(sacar(&banco), Ok(Retirada::Cancelada));
        assert_eq!(registrado(&banco), como_deb("v1.0.0", "demo-app"));
    }

    #[test]
    fn un_paquete_que_ya_no_esta_se_quita_del_registro_si_apt_sale_en_0() {
        let mut banco = ya_puesto("demo-app");
        simulaciones(&mut banco, (0, ""), (0, ""));
        assert_eq!(sacar(&banco), SACADA);
        assert!(con_pkexec(&banco));
        assert!(registrado(&banco).is_empty());
    }

    #[test]
    fn quitar_no_borra_la_entrada_que_puso_otro_proceso() {
        for (tipo, paquete) in [
            (TipoRegistro::Deb, Some("otro-app")),
            (TipoRegistro::AppImage, None),
        ] {
            let mut banco = ya_puesto("demo-app");
            let rutas = banco.rutas.clone();
            en_pkexec(&mut banco, move || apuntar(&rutas, entrada(tipo, paquete)));
            assert_eq!(sacar(&banco), SACADA);
            let queda = (tipo, "v9".to_owned(), paquete.map(String::from));
            assert_eq!(registrado(&banco), [queda]);
        }
    }

    #[test]
    fn quitado_sin_poder_borrar_la_entrada_lo_dice() {
        let mut banco = ya_puesto("demo-app");
        let registro = banco.rutas.registro.clone();
        en_pkexec(&mut banco, move || fs::write(&registro, "{").unwrap());
        let mensaje = sacar(&banco).unwrap_err().mensaje;
        assert_eq!(mensaje.clave, Clave::RemovedNotUnregistered);
        assert_eq!(mensaje.valores[0], ("id", "demo".into()));
        assert!(
            mensaje.valores[1].1.contains("installed.json"),
            "{mensaje:?}"
        );
    }
}
