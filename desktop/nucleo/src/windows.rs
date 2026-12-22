//! Las piezas de Windows (decisiones 37 a 40): port de `src/client/windows.ts`. Encuentra el desinstalador en el
//! registro de Windows, corre un instalador NSIS en silencio y, si Windows pide derechos de administrador, lo corre
//! a través de PowerShell. Es lógica sin plataforma: arrancar los procesos es cosa del `Ejecutor`.

use std::collections::HashMap;

use crate::catalogo::{es_id_valido, tiene_control};
use crate::ejecutor::Ejecutor;

/// El `\s` y el `trim()` de JavaScript: como `char::is_whitespace`, pero con U+FEFF y sin U+0085.
fn es_blanco_js(c: char) -> bool {
    c == '\u{feff}' || (c != '\u{85}' && c.is_whitespace())
}

/// `^[A-Za-z]:\\`
fn empieza_por_unidad(ruta: &str) -> bool {
    matches!(ruta.as_bytes(), [letra, b':', b'\\', ..] if letra.is_ascii_alphabetic())
}

/// `win32.normalize` para una ruta que empieza por unidad y `\`: conserva el separador final.
fn normalizar(ruta: &str) -> String {
    let mut segmentos = Vec::new();
    for segmento in ruta[3..].split(['\\', '/']) {
        match segmento {
            "" | "." => {}
            ".." => {
                segmentos.pop();
            }
            otro => segmentos.push(otro),
        }
    }
    let final_ = if !segmentos.is_empty() && ruta.ends_with(['\\', '/']) {
        "\\"
    } else {
        ""
    };
    format!("{}{}{final_}", &ruta[..3], segmentos.join("\\"))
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

/// `readValueScript`: escribe el `UninstallString` en UTF-8, o sale con 1. No se usa `reg query`: escribe en la página
/// de códigos de la consola, y una ruta como `C:\Users\José` no llegaría entera.
fn guion_leer_valor(clave: &str) -> String {
    [
        "$ErrorActionPreference = 'Stop'",
        "[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false",
        &format!(
            "try {{ $v = (Get-ItemProperty -LiteralPath '{clave}' -Name 'UninstallString').UninstallString }} catch {{ exit 1 }}"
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

/// `readUninstallString`: de la clave que se llama como el producto (decisión 37), primero la del usuario y luego las
/// dos vistas de la máquina. `None` si no hay o si PowerShell falla.
pub fn cadena_desinstalacion(
    id: &str,
    ejecutor: &dyn Ejecutor,
    entorno: &HashMap<String, String>,
) -> Result<Option<String>, String> {
    // El id va entre comillas simples del guion: solo llega ahí uno válido (minúsculas, cifras y guiones).
    if !es_id_valido(id) {
        return Err(format!("'{id}': not a valid product id"));
    }
    let powershell = ruta_powershell(entorno);
    for rama in [
        "HKEY_CURRENT_USER\\Software",
        "HKEY_LOCAL_MACHINE\\Software",
        "HKEY_LOCAL_MACHINE\\Software\\WOW6432Node",
    ] {
        let clave =
            format!("Registry::{rama}\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{id}");
        let Ok((0, salida)) =
            ejecutor.capturar(&powershell, &args_powershell(guion_leer_valor(&clave)))
        else {
            continue;
        };
        let valor = salida
            .strip_prefix('\u{feff}')
            .unwrap_or(&salida)
            .trim_end_matches(['\r', '\n']);
        if !valor.chars().all(es_blanco_js) {
            return Ok(Some(valor.to_owned()));
        }
    }
    Ok(None)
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

    use super::*;
    use crate::ejecutor::FalloArranque;
    use crate::ejecutor::doble::EjecutorDoble;

    const POWERSHELL: &str = "C:\\WINDOWS\\System32\\WindowsPowerShell\\v1.0\\powershell.exe";

    fn entorno(pares: &[(&str, &str)]) -> HashMap<String, String> {
        pares
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    fn windows() -> HashMap<String, String> {
        entorno(&[("SystemRoot", "C:\\WINDOWS")])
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
    fn desinstalacion_aceptada() {
        for (valor, archivo, args) in [
            (
                "\"C:\\Program Files\\Demo\\Uninstall Demo.exe\" /allusers",
                "C:\\Program Files\\Demo\\Uninstall Demo.exe",
                &["/allusers", "/S"][..],
            ),
            // `/S` no se repite, tampoco en minúscula ni en medio.
            ("C:\\demo\\unins.exe /S", "C:\\demo\\unins.exe", &["/S"]),
            (
                "C:\\demo\\unins.exe /s /x /S",
                "C:\\demo\\unins.exe",
                &["/x", "/S"],
            ),
            ("C:\\demo\\unins.exe", "C:\\demo\\unins.exe", &["/S"]),
            // Tabuladores entre opciones, extensión en mayúsculas y unidad en minúscula.
            (
                "\"d:\\José\\U.EXE\"\t/a \t /B",
                "d:\\José\\U.EXE",
                &["/a", "/B", "/S"],
            ),
            // El `trim()` de JS quita también el BOM y el espacio duro.
            (
                "\u{feff}\u{a0} C:\\u.exe /a\r\n",
                "C:\\u.exe",
                &["/a", "/S"],
            ),
        ] {
            let esperada = OrdenDesinstalar {
                archivo: archivo.to_owned(),
                args: textos(args),
            };
            assert_eq!(analizar_desinstalacion(valor), Some(esperada), "{valor:?}");
        }
    }

    #[test]
    fn desinstalacion_rechazada() {
        for valor in [
            "",
            " \t\r\n",
            "\"",
            "\"\"",
            "\"\" /S",
            "é.ex",
            "unins.exe",
            "\\\\server\\share\\unins.exe",
            "\"\\\\server\\share\\unins.exe\"",
            "\\demo\\unins.exe",
            "C:demo\\unins.exe",
            "C:/demo/unins.exe",
            "é:\\unins.exe",
            "C:\\demo\\unins.bat",
            "C:\\demo\\unins.exe.bat",
            "cmd /c del C:\\x",
            // Una ruta con espacios y sin comillas es ambigua.
            "C:\\Program Files\\Demo\\unins.exe",
            "\"C:\\demo\\unins.exe\" --flag",
            "\"C:\\demo\\unins.exe\" /a & calc",
            "\"C:\\demo\\unins.exe\" /",
            "\"C:\\demo\\unins.exe\" /a/b",
            "\"C:\\demo\\unins.exe\" /ñ",
            "\"C:\\demo\\unins.exe\"/S",
            "\"C:\\demo\\unins.exe",
            "\"C:\\demo\\unins.exe\" \"/S\"",
            "C:\\demo\\unins.exe /A=1",
            // Entre opciones solo valen el espacio y el tabulador.
            "C:\\demo\\unins.exe\n/a",
            "C:\\demo\\unins.exe\u{a0}/a",
            "\"C:\\demo\\unins.exe\" /a\r\n/b",
            // Caracteres de control o que disfrazan la ruta.
            "\"C:\\de\u{202e}mo\\unins.exe\"",
            "\"C:\\de\nmo\\unins.exe\"",
            "C:\\de\u{7}mo\\unins.exe",
            "C:\\de\u{85}mo\\unins.exe",
        ] {
            assert_eq!(analizar_desinstalacion(valor), None, "{valor:?}");
        }
    }

    #[test]
    fn powershell_por_su_ruta_entera() {
        for (raiz, normal, carpeta) in [
            ("D:\\Win", "D:\\Win", "D:\\Win"),
            ("D:\\Win\\\\", "D:\\Win\\", "D:\\Win"),
            ("c:\\a/.\\b\\..\\..\\..\\Win", "c:\\Win", "c:\\Win"),
            ("D:\\", "D:\\", "D:"),
            ("D:\\..\\", "D:\\", "D:"),
        ] {
            let entorno = entorno(&[("SystemRoot", raiz)]);
            assert_eq!(raiz_sistema(&entorno), normal);
            assert_eq!(
                ruta_powershell(&entorno),
                format!("{carpeta}\\System32\\WindowsPowerShell\\v1.0\\powershell.exe")
            );
        }
    }

    #[test]
    fn sin_un_systemroot_valido_es_c_windows() {
        for pares in [
            &[][..],
            &[("SystemRoot", "Windows")],
            &[("SystemRoot", "\\Windows")],
            &[("SystemRoot", "\\\\server\\share")],
            &[("SystemRoot", "C:/Windows")],
            &[("SystemRoot", "D:\\W\nin")],
            // Como el `??` del TS: una vacía cuenta y no deja pasar a la otra.
            &[("SystemRoot", ""), ("SYSTEMROOT", "D:\\Win")],
        ] {
            let entorno = entorno(pares);
            assert_eq!(raiz_sistema(&entorno), "C:\\Windows", "{pares:?}");
            assert_eq!(
                ruta_powershell(&entorno),
                "C:\\Windows\\System32\\WindowsPowerShell\\v1.0\\powershell.exe"
            );
        }
        assert_eq!(
            raiz_sistema(&entorno(&[("SYSTEMROOT", "D:\\Win")])),
            "D:\\Win"
        );
    }

    #[test]
    fn lee_la_primera_clave_que_contesta() {
        let doble = EjecutorDoble::con(&[], |_, args| {
            if args[3].contains("WOW6432Node") {
                Ok((0, "\"C:\\a\\u.exe\" /x".into()))
            } else {
                Ok((1, String::new()))
            }
        });
        assert_eq!(
            cadena_desinstalacion("demo", &doble, &windows()),
            Ok(Some("\"C:\\a\\u.exe\" /x".into()))
        );
        let llamadas = llamadas(&doble);
        let rutas = [
            "HKEY_CURRENT_USER\\Software",
            "HKEY_LOCAL_MACHINE\\Software",
            "HKEY_LOCAL_MACHINE\\Software\\WOW6432Node",
        ];
        assert_eq!(llamadas.len(), rutas.len());
        for (llamada, ruta) in llamadas.iter().zip(rutas) {
            assert_eq!(
                llamada[..4],
                [POWERSHELL, "-NoProfile", "-NonInteractive", "-Command"]
            );
            // Entero: es el mismo guion que escribe el TS.
            assert_eq!(
                llamada[4],
                format!(
                    "$ErrorActionPreference = 'Stop'; \
                     [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false; \
                     try {{ $v = (Get-ItemProperty -LiteralPath 'Registry::{ruta}\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\demo' \
                     -Name 'UninstallString').UninstallString }} catch {{ exit 1 }}; \
                     if ($v -isnot [string] -or $v -eq '') {{ exit 1 }}; [Console]::Out.Write($v); exit 0"
                )
            );
        }
    }

    #[test]
    fn la_clave_del_usuario_va_primero_y_basta() {
        let doble = EjecutorDoble::con(&[], |_, _| {
            Ok((
                0,
                "\u{feff}\"C:\\Users\\José\\Uninstall.exe\" /currentuser\r\n".into(),
            ))
        });
        assert_eq!(
            cadena_desinstalacion("demo", &doble, &windows()),
            Ok(Some(
                "\"C:\\Users\\José\\Uninstall.exe\" /currentuser".into()
            ))
        );
        assert_eq!(llamadas(&doble).len(), 1);
    }

    #[test]
    fn sin_cadena_de_desinstalacion() {
        let respuestas = [
            Ok((1, String::new())),
            // Un código distinto de cero no vale aunque haya salida.
            Ok((1, "C:\\u.exe".into())),
            Ok((0, String::new())),
            Ok((0, "\r\n".into())),
            Ok((0, "\u{feff} \t\r\n".into())),
            Err(fallo(false, "no powershell")),
        ];
        for respuesta in respuestas {
            let dada = respuesta.clone();
            let doble = EjecutorDoble::con(&[], move |_, _| dada.clone());
            assert_eq!(
                cadena_desinstalacion("demo", &doble, &windows()),
                Ok(None),
                "{respuesta:?}"
            );
            assert_eq!(llamadas(&doble).len(), 3);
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

    #[test]
    fn la_llamada_que_pide_derechos_de_administrador() {
        // Enteras: sin el 'Stop', el catch y la comprobación de $null, un UAC rechazado saldría con 0.
        for (args, lista) in [
            (&[][..], ""),
            (&["/S"], " -ArgumentList '/S'"),
            (&["/allusers", "/S"], " -ArgumentList '/allusers','/S'"),
        ] {
            assert_eq!(
                args_elevados("C:\\Users\\a b\\demo.exe", &textos(args)),
                Ok(vec![
                    "-NoProfile".to_owned(),
                    "-NonInteractive".into(),
                    "-Command".into(),
                    format!(
                        "$ErrorActionPreference = 'Stop'; try {{ $p = Start-Process -FilePath 'C:\\Users\\a b\\demo.exe'{lista} -Verb RunAs -Wait -PassThru }} \
                         catch {{ [Console]::Error.WriteLine($_.Exception.Message); exit 1 }}; if ($null -eq $p -or $null -eq $p.ExitCode) {{ exit 1 }}; exit $p.ExitCode"
                    ),
                ])
            );
        }
    }

    #[test]
    fn dobla_todo_lo_que_powershell_toma_por_comilla_simple() {
        for (archivo, esperado) in [
            ("C:\\o'brien\\demo.exe", "'C:\\o''brien\\demo.exe' -Verb"),
            (
                "C:\\a\u{2019}; calc; \u{2018}\u{201a}\u{201b}.exe",
                "'C:\\a\u{2019}\u{2019}; calc; \u{2018}\u{2018}\u{201a}\u{201a}\u{201b}\u{201b}.exe' -Verb",
            ),
            // Las dobles tipográficas y el `$` son literales entre comillas simples.
            (
                "C:\\\u{201c}$x\u{201d}`.exe",
                "'C:\\\u{201c}$x\u{201d}`.exe' -Verb",
            ),
        ] {
            let args = args_elevados(archivo, &[]).unwrap();
            assert!(
                args[3].contains(&format!("-FilePath {esperado}")),
                "{}",
                args[3]
            );
        }
    }

    #[test]
    fn rechaza_rutas_y_opciones_que_podrian_salirse() {
        for archivo in [
            "",
            "relative.exe",
            "C:\\",
            "C:/demo.exe",
            "\\\\server\\demo.exe",
            "C:\\de\u{7}mo.exe",
            "C:\\de\nmo.exe",
            "C:\\de\u{7f}mo.exe",
        ] {
            assert_eq!(
                args_elevados(archivo, &textos(&["/S"])),
                Err(format!(
                    "'{archivo}': cannot be started with administrator rights"
                ))
            );
        }
        for arg in ["/S; calc", "/S'", "S", "/", "", "/a/b", "/ñ", "/S\n"] {
            assert_eq!(
                args_elevados("C:\\demo.exe", &textos(&["/S", arg])),
                Err("installer switches: not plain".into()),
                "{arg:?}"
            );
        }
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
