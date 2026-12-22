//! Las piezas de Windows (decisiones 37 a 40): port de `src/client/windows.ts`. Encuentra el desinstalador en el
//! registro de Windows, corre un instalador NSIS en silencio y, si Windows pide derechos de administrador, lo corre
//! a través de PowerShell. Es lógica sin plataforma: arrancar los procesos es cosa del `Ejecutor`.

use std::collections::HashMap;

use crate::catalogo::{Plataforma, es_blanco_js, es_id_valido, tiene_control};
use crate::ejecutor::Ejecutor;

/// `^[A-Za-z]:\\`
fn empieza_por_unidad(ruta: &str) -> bool {
    matches!(ruta.as_bytes(), [letra, b':', b'\\', ..] if letra.is_ascii_alphabetic())
}

/// `win32.normalize` para una ruta que empieza por unidad y `\`: conserva el separador final.
fn normalizar(ruta: &str) -> String {
    let (unidad, resto) = ruta.split_at(3);
    let mut limpia = Plataforma::WindowsX64.limpiar(resto, "\\");
    if !limpia.is_empty() && resto.ends_with(['\\', '/']) {
        limpia.push('\\');
    }
    format!("{unidad}{limpia}")
}

/// `systemRoot`: `SystemRoot` si es una ruta absoluta con unidad; si no, `C:\Windows`. Las herramientas de Windows se
/// arrancan por su ruta entera: por el nombre se buscarían antes en la carpeta actual.
pub fn raiz_sistema(entorno: &HashMap<String, String>) -> String {
    entorno
        .get("SystemRoot")
        .or_else(|| entorno.get("SYSTEMROOT"))
        .filter(|raiz| empieza_por_unidad(raiz) && !tiene_control(raiz))
        .map_or_else(|| "C:\\Windows".to_owned(), |raiz| normalizar(raiz))
}

/// `powershellPath`
pub fn ruta_powershell(entorno: &HashMap<String, String>) -> String {
    let raiz = raiz_sistema(entorno);
    format!(
        "{}\\System32\\WindowsPowerShell\\v1.0\\powershell.exe",
        raiz.trim_end_matches('\\')
    )
}

/// Dónde puede estar la clave (su colmena en .NET, su nombre y `Software`): la de la persona y luego las dos vistas de la
/// máquina.
const RAMAS: [(&str, &str, &str); 3] = [
    ("CurrentUser", "HKEY_CURRENT_USER", "Software"),
    ("LocalMachine", "HKEY_LOCAL_MACHINE", "Software"),
    (
        "LocalMachine",
        "HKEY_LOCAL_MACHINE",
        "Software\\WOW6432Node",
    ),
];

/// Lo que contesta el guion si la clave no existe. PowerShell también sale con 1 por motivos suyos: por eso un código y
/// un texto.
const SIN_CLAVE: (i32, &str) = (3, "no key");

/// `readValueScript`: escribe el `UninstallString` en UTF-8 y sale con 0; si es seguro que la clave no existe, contesta
/// `SIN_CLAVE`; con lo demás (sin valor, sin permiso, cualquier error) sale con 1. Seguro es listar su carpeta y no
/// verla: abrir una clave que falta y otros fallos se ven igual. No se usa `reg query`: escribe en la página de códigos
/// de la consola, y una ruta como `C:\Users\José` no llegaría entera.
fn guion_leer_valor((colmena, nombre, software): (&str, &str, &str), id: &str) -> String {
    let carpeta = format!("{software}\\Microsoft\\Windows\\CurrentVersion");
    let (codigo, texto) = SIN_CLAVE;
    [
        "$ErrorActionPreference = 'Stop'",
        "[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false",
        &format!(
            "try {{ $c = [Microsoft.Win32.Registry]::{colmena}.OpenSubKey('{carpeta}'); \
             if ($null -eq $c) {{ throw 'unreadable' }}; \
             $missing = $c.GetSubKeyNames() -notcontains 'Uninstall'; \
             if (-not $missing) {{ $u = $c.OpenSubKey('Uninstall'); \
             if ($null -eq $u) {{ throw 'unreadable' }}; \
             $missing = $u.GetSubKeyNames() -notcontains '{id}' }} }} catch {{ exit 1 }}"
        ),
        &format!("if ($missing) {{ [Console]::Out.Write('{texto}'); exit {codigo} }}"),
        &format!(
            "try {{ $v = (Get-ItemProperty -LiteralPath 'Registry::{nombre}\\{carpeta}\\Uninstall\\{id}' -Name 'UninstallString').UninstallString }} catch {{ exit 1 }}"
        ),
        "if ($v -isnot [string] -or $v -eq '') { exit 1 }",
        "[Console]::Out.Write($v)",
        "exit 0",
    ]
    .join("; ")
}

fn args_powershell(guion: String) -> Vec<String> {
    vec![
        "-NoProfile".into(),
        "-NonInteractive".into(),
        "-Command".into(),
        guion,
    ]
}

/// `UninstallLookup`
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Busqueda {
    /// El `UninstallString`, tal cual.
    Hallada(String),
    /// Se leyeron los tres sitios y la clave no está en ninguno.
    SinClave,
    /// Algún sitio no se pudo leer, o su clave no tiene valor.
    Desconocida,
}

/// `readUninstallString`: de la clave que se llama como el producto (decisión 37), primero la de la persona y luego las
/// dos vistas de la máquina.
pub fn cadena_desinstalacion(
    id: &str,
    ejecutor: &dyn Ejecutor,
    entorno: &HashMap<String, String>,
) -> Result<Busqueda, String> {
    // El id va entre comillas simples del guion: solo llega ahí uno válido (minúsculas, cifras y guiones).
    if !es_id_valido(id) {
        return Err(format!("'{id}': not a valid product id"));
    }
    let powershell = ruta_powershell(entorno);
    let mut faltan = 0;
    for rama in RAMAS {
        let args = args_powershell(guion_leer_valor(rama, id));
        let Ok((codigo, salida)) = ejecutor.capturar(&powershell, &args) else {
            continue;
        };
        let valor = salida
            .strip_prefix('\u{feff}')
            .unwrap_or(&salida)
            .trim_end_matches(['\r', '\n']);
        if codigo == 0 && !valor.chars().all(es_blanco_js) {
            return Ok(Busqueda::Hallada(valor.to_owned()));
        }
        if (codigo, valor) == SIN_CLAVE {
            faltan += 1;
        }
    }
    Ok(if faltan == RAMAS.len() {
        Busqueda::SinClave
    } else {
        Busqueda::Desconocida
    })
}

/// Un desinstalador que se puede correr sin shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrdenDesinstalar {
    pub archivo: String,
    pub args: Vec<String>,
}

/// `^\/[A-Za-z]+$`
fn es_opcion_simple(arg: &str) -> bool {
    arg.strip_prefix('/')
        .is_some_and(|letras| !letras.is_empty() && letras.bytes().all(|b| b.is_ascii_alphabetic()))
}

/// `(?:[ \t]+\/[A-Za-z]+)*$`
fn opciones(mut resto: &str) -> Option<Vec<&str>> {
    let mut halladas = Vec::new();
    while !resto.is_empty() {
        let opcion = resto.trim_start_matches([' ', '\t']);
        if opcion.len() == resto.len() {
            return None;
        }
        let fin = opcion.find([' ', '\t']).unwrap_or(opcion.len());
        let (opcion, cola) = opcion.split_at(fin);
        if !es_opcion_simple(opcion) {
            return None;
        }
        halladas.push(opcion);
        resto = cola;
    }
    Some(halladas)
}

/// `parseUninstallCommand`: un `.exe` local y absoluto, con comillas o sin ellas, las opciones simples que lleve
/// (`/currentuser`) y `/S` para que no pregunte. Lo demás se rechaza.
pub fn analizar_desinstalacion(valor: &str) -> Option<OrdenDesinstalar> {
    let texto = valor.trim_matches(es_blanco_js);
    let (archivo, resto) = match texto.strip_prefix('"') {
        Some(dentro) => dentro.split_once('"')?,
        None => texto.split_at(texto.find(es_blanco_js).unwrap_or(texto.len())),
    };
    let es_exe = archivo
        .len()
        .checked_sub(4)
        .and_then(|corte| archivo.get(corte..))
        .is_some_and(|extension| extension.eq_ignore_ascii_case(".exe"));
    if !es_exe || !empieza_por_unidad(archivo) || tiene_control(archivo) {
        return None;
    }
    let args = opciones(resto)?
        .into_iter()
        .filter(|arg| !arg.eq_ignore_ascii_case("/s"))
        .chain(["/S"])
        .map(str::to_owned)
        .collect();
    Some(OrdenDesinstalar {
        archivo: archivo.to_owned(),
        args,
    })
}

/// `elevatedArgs`: los argumentos con los que PowerShell arranca `archivo` pidiendo derechos de administrador (UAC) y
/// lo espera. Si no arranca (la persona dice que no) o falta su código de salida, sale con 1, nunca con 0.
pub fn args_elevados(archivo: &str, args: &[String]) -> Result<Vec<String>, String> {
    // Entre comillas simples PowerShell no expande nada: solo podrían salir una comilla y los caracteres de control.
    let seguro = empieza_por_unidad(archivo)
        && archivo.len() > 3
        && !archivo.contains(|c: char| c.is_ascii_control());
    if !seguro {
        return Err(format!(
            "'{archivo}': cannot be started with administrator rights"
        ));
    }
    if !args.iter().all(|arg| es_opcion_simple(arg)) {
        return Err("installer switches: not plain".into());
    }
    let mut entre_comillas = String::with_capacity(archivo.len());
    for c in archivo.chars() {
        // PowerShell también toma U+2018 a U+201B por comillas simples: doblada, cada una queda como un carácter más.
        if matches!(c, '\'' | '\u{2018}'..='\u{201b}') {
            entre_comillas.push(c);
        }
        entre_comillas.push(c);
    }
    let lista = if args.is_empty() {
        String::new()
    } else {
        format!(" -ArgumentList '{}'", args.join("','"))
    };
    // Sin 'Stop', un UAC rechazado solo acaba esa sentencia: $p queda en $null y `exit $p.ExitCode` sale con 0.
    Ok(args_powershell(format!(
        "$ErrorActionPreference = 'Stop'; try {{ $p = Start-Process -FilePath '{entre_comillas}'{lista} -Verb RunAs -Wait -PassThru }} \
         catch {{ [Console]::Error.WriteLine($_.Exception.Message); exit 1 }}; \
         if ($null -eq $p -or $null -eq $p.ExitCode) {{ exit 1 }}; exit $p.ExitCode"
    )))
}

/// `runInstaller`: corre un instalador o desinstalador y da su código de salida. Si Windows no lo arranca sin derechos
/// de administrador, se vuelve a arrancar con PowerShell, que se los pide a la persona (decisión 39): la app nunca
/// sube los suyos.
pub fn correr_instalador(
    archivo: &str,
    args: &[String],
    ejecutor: &dyn Ejecutor,
    entorno: &HashMap<String, String>,
    verificar: Option<&dyn Fn() -> Result<bool, String>>,
) -> Result<i32, String> {
    match ejecutor.ejecutar(archivo, args) {
        Ok(codigo) => return Ok(codigo),
        Err(fallo) if !fallo.pide_elevacion => return Err(fallo.motivo),
        Err(_) => {}
    }
    let elevados = args_elevados(archivo, args)?;
    // Lo último antes de correrlo como administrador: desde la primera comprobación el archivo puede haber cambiado.
    if let Some(verificar) = verificar
        && !verificar()?
    {
        return Err(format!(
            "'{archivo}': changed before running it with administrator rights; nothing was run"
        ));
    }
    ejecutor
        .ejecutar(&ruta_powershell(entorno), &elevados)
        .map_err(|fallo| fallo.motivo)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use serde_json::{Value, json};

    use super::*;
    use crate::ejecutor::FalloArranque;
    use crate::ejecutor::doble::EjecutorDoble;
    use crate::registro::casos::{correr, listas, texto};

    const CASOS: &str = include_str!("../../../fixtures/client/windows.json");

    const POWERSHELL: &str = "C:\\WINDOWS\\System32\\WindowsPowerShell\\v1.0\\powershell.exe";

    fn windows() -> HashMap<String, String> {
        HashMap::from([("SystemRoot".to_owned(), "C:\\WINDOWS".to_owned())])
    }

    fn textos(args: &[&str]) -> Vec<String> {
        args.iter().map(|arg| (*arg).to_owned()).collect()
    }

    fn fallo(pide_elevacion: bool, motivo: &str) -> FalloArranque {
        FalloArranque {
            pide_elevacion,
            motivo: motivo.to_owned(),
        }
    }

    fn llamadas(doble: &EjecutorDoble) -> Vec<Vec<String>> {
        doble.llamadas.lock().unwrap().clone()
    }

    #[test]
    fn casos_compartidos() {
        listas(
            CASOS,
            &[
                "parseUninstallCommand",
                "systemRoot",
                "powershellPath",
                "elevatedArgs",
                "readUninstallString",
                "readUninstallScripts",
            ],
        );
        correr(CASOS, "parseUninstallCommand", |v| {
            Ok(analizar_desinstalacion(texto(v)).map_or(
                Value::Null,
                |o| json!({ "file": o.archivo, "args": o.args }),
            ))
        });
        let entorno = |v: &Value| serde_json::from_value(v.clone()).expect("fixtures: entorno");
        correr(
            CASOS,
            "systemRoot",
            |v| Ok(raiz_sistema(&entorno(v)).into()),
        );
        correr(CASOS, "powershellPath", |v| {
            Ok(ruta_powershell(&entorno(v)).into())
        });
        correr(CASOS, "elevatedArgs", |v| {
            let args: Vec<String> =
                serde_json::from_value(v["args"].clone()).expect("fixtures: args");
            args_elevados(texto(&v["file"]), &args).map(Value::from)
        });
        // La entrada es lo que PowerShell contesta a cada guion; null, que no arranca.
        correr(CASOS, "readUninstallString", |v| {
            let (respuestas, van) = (v.clone(), AtomicUsize::new(0));
            let doble = EjecutorDoble::con(&[], move |_, _| {
                match &respuestas[van.fetch_add(1, Ordering::SeqCst)] {
                    Value::Null => Err(fallo(false, "no powershell")),
                    dada => {
                        let codigo = dada["code"].as_i64().expect("fixtures: code");
                        Ok((codigo as i32, texto(&dada["stdout"]).to_owned()))
                    }
                }
            });
            let hallado = match cadena_desinstalacion("demo", &doble, &windows())? {
                Busqueda::Hallada(valor) => json!({ "kind": "found", "value": valor }),
                Busqueda::SinClave => json!({ "kind": "missing" }),
                Busqueda::Desconocida => json!({ "kind": "unknown" }),
            };
            Ok(json!({ "lookup": hallado, "calls": llamadas(&doble).len() }))
        });
        correr(CASOS, "readUninstallScripts", |id| {
            let doble = EjecutorDoble::con(&[], |_, _| Ok((1, String::new())));
            cadena_desinstalacion(texto(id), &doble, &windows())?;
            let guiones: Vec<_> = llamadas(&doble).iter().map(|l| l[4].clone()).collect();
            Ok(guiones.into())
        });
    }

    #[test]
    fn consulta_con_powershell_por_su_ruta_y_sin_perfil() {
        let doble = EjecutorDoble::con(&[], |_, _| Ok((1, String::new())));
        assert_eq!(
            cadena_desinstalacion("demo", &doble, &windows()),
            Ok(Busqueda::Desconocida)
        );
        let llamadas = llamadas(&doble);
        assert_eq!(llamadas.len(), 3);
        for llamada in llamadas {
            assert_eq!(
                llamada[..4],
                [POWERSHELL, "-NoProfile", "-NonInteractive", "-Command"]
            );
        }
    }

    #[test]
    fn un_id_no_valido_no_corre_nada() {
        let doble = EjecutorDoble::con(&[], |_, _| Ok((0, "C:\\u.exe".into())));
        for id in ["x'; calc; '", "..\\x", "", "Demo", "a--b", "a\u{2019}b"] {
            assert_eq!(
                cadena_desinstalacion(id, &doble, &windows()),
                Err(format!("'{id}': not a valid product id"))
            );
        }
        assert!(llamadas(&doble).is_empty());
    }

    /// Solo arranca PowerShell, que da 7.
    fn pide_administrador() -> EjecutorDoble {
        EjecutorDoble::con(&[], |programa, _| {
            if programa == POWERSHELL {
                Ok((7, String::new()))
            } else {
                Err(fallo(true, "740"))
            }
        })
    }

    #[test]
    fn corre_el_instalador_directamente_si_windows_deja() {
        let doble = EjecutorDoble::con(&[], |_, _| Ok((3, String::new())));
        let verificar = || panic!("no hay elevación");
        assert_eq!(
            correr_instalador(
                "C:\\a.exe",
                &textos(&["/S"]),
                &doble,
                &windows(),
                Some(&verificar)
            ),
            Ok(3)
        );
        assert_eq!(llamadas(&doble), [textos(&["C:\\a.exe", "/S"])]);
    }

    #[test]
    fn verifica_justo_antes_de_elevar() {
        let doble = pide_administrador();
        let llamadas_al_verificar = Cell::new(0);
        let verificar = || {
            llamadas_al_verificar.set(llamadas(&doble).len());
            Ok(true)
        };
        let args = textos(&["/S"]);
        assert_eq!(
            correr_instalador("C:\\a.exe", &args, &doble, &windows(), Some(&verificar)),
            Ok(7)
        );
        // Después del intento directo y antes de PowerShell.
        assert_eq!(llamadas_al_verificar.get(), 1);
        let elevada = [
            textos(&[POWERSHELL]),
            args_elevados("C:\\a.exe", &args).unwrap(),
        ]
        .concat();
        assert_eq!(llamadas(&doble), [textos(&["C:\\a.exe", "/S"]), elevada]);
        // Un desinstalador no trae nada que verificar.
        assert_eq!(
            correr_instalador("C:\\a.exe", &args, &doble, &windows(), None),
            Ok(7)
        );
    }

    #[test]
    fn no_eleva_un_archivo_que_ha_cambiado_o_no_se_puede_leer() {
        for (verificado, motivo) in [
            (
                Ok(false),
                "'C:\\a.exe': changed before running it with administrator rights; nothing was run",
            ),
            (Err("unreadable".to_owned()), "unreadable"),
        ] {
            let doble = pide_administrador();
            let verificar = || verificado.clone();
            assert_eq!(
                correr_instalador("C:\\a.exe", &[], &doble, &windows(), Some(&verificar)),
                Err(motivo.into())
            );
            assert_eq!(llamadas(&doble), [textos(&["C:\\a.exe"])]);
        }
    }

    #[test]
    fn no_eleva_lo_que_podria_salirse_de_las_comillas() {
        let doble = pide_administrador();
        assert_eq!(
            correr_instalador(
                "C:\\a.exe",
                &textos(&["/S; calc"]),
                &doble,
                &windows(),
                None
            ),
            Err("installer switches: not plain".into())
        );
        assert_eq!(llamadas(&doble).len(), 1);
    }

    #[test]
    fn otro_fallo_al_arrancar_es_un_error() {
        let doble = EjecutorDoble::con(&[], |_, _| Err(fallo(false, "ENOENT")));
        assert_eq!(
            correr_instalador("C:\\a.exe", &[], &doble, &windows(), None),
            Err("ENOENT".into())
        );
        assert_eq!(llamadas(&doble).len(), 1);
        // Tampoco se reintenta si el que no arranca es PowerShell.
        let doble = EjecutorDoble::con(&[], |programa, _| Err(fallo(true, programa)));
        assert_eq!(
            correr_instalador("C:\\a.exe", &[], &doble, &windows(), None),
            Err(POWERSHELL.into())
        );
        assert_eq!(llamadas(&doble).len(), 2);
    }
}
