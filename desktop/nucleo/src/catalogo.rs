//! El catálogo tal como lo ve el cliente: dato ajeno, comprobado campo a campo antes de usarlo. Es la copia en Rust
//! de `src/client/catalog.ts` (sin red ni archivos): mismo resultado y mismo texto de error. Los casos de
//! `fixtures/client/catalog.json` los corren los dos, para que no deriven. Diferencia conocida: algún host IDN mal formado o raro (`xn--ab-`, U+FFA0) lo acepta uno
//! y lo rechaza el otro, porque `url` y `new URL` llevan versiones distintas de las reglas de IDNA.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};
use url::Url;

/// La dirección del catálogo publicado.
pub const DEFAULT_CATALOG_URL: &str =
    "https://zeldris.github.io/galivelop-marketplace/catalog.json";
/// El catálogo más grande que lee el cliente, en bytes.
pub const MAX_CATALOG_BYTES: usize = 5 * 1024 * 1024;
/// Ids que no puede llevar un producto (los de `schema/galivelop-product.schema.json`).
pub const RESERVED_IDS: [&str; 4] = ["gl", "en", "assets", "brand"];

const IDIOMAS: [&str; 3] = ["es", "gl", "en"];
/// `Number.MAX_SAFE_INTEGER`.
const ENTERO_MAXIMO: f64 = 9_007_199_254_740_991.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Plataforma {
    #[serde(rename = "linux-x64")]
    LinuxX64,
    #[serde(rename = "windows-x64")]
    WindowsX64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TipoInstalacion {
    Appimage,
    Deb,
    Nsis,
    Script,
    Plugin,
}

/// Un texto en los tres idiomas del sitio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextoLocalizado {
    pub es: String,
    pub gl: String,
    pub en: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Activo {
    pub name: String,
    pub url: String,
    /// Bytes.
    #[serde(deserialize_with = "bytes")]
    pub size: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Descarga {
    #[serde(rename = "type")]
    pub tipo: TipoInstalacion,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instructions: Option<TextoLocalizado>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asset: Option<Activo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Producto {
    /// `owner/name`
    pub repo: String,
    pub id: String,
    pub name: String,
    pub description: TextoLocalizado,
    pub icon: String,
    pub license: String,
    pub website: String,
    pub version: String,
    pub tag: String,
    pub published_at: String,
    pub release_url: String,
    pub platforms: BTreeMap<Plataforma, Vec<Descarga>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalogo {
    #[serde(deserialize_with = "bytes")]
    pub schema_version: u64,
    pub beta: bool,
    pub generated_at: String,
    pub products: Vec<Producto>,
}

/// Un entero ya validado que en el JSON puede venir como `10`, `10.0` o `1e1`.
fn bytes<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
    let n = f64::deserialize(d)?;
    Ok(n as u64)
}

/// Minúsculas y cifras en grupos separados por un solo guion, y fuera de los reservados.
pub fn es_id_valido(id: &str) -> bool {
    id.split('-').all(|p| {
        !p.is_empty()
            && p.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    }) && !RESERVED_IDS.contains(&id)
}

/// C0, DEL, C1, espacio de ancho cero (no los unificadores U+200C/U+200D), BOM, separadores de línea y párrafo y las
/// marcas bidireccionales, que podrían disfrazar lo que se enseña.
fn es_control(c: char) -> bool {
    matches!(
        c,
        '\0'..='\u{1f}'
            | '\u{7f}'..='\u{9f}'
            | '\u{61c}'
            | '\u{200b}'
            | '\u{200e}'
            | '\u{200f}'
            | '\u{2028}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}'
            | '\u{feff}'
    )
}

pub fn tiene_control(texto: &str) -> bool {
    texto.chars().any(es_control)
}

/// El `\s` de JavaScript: como `char::is_whitespace`, pero con U+FEFF y sin U+0085.
fn es_blanco_js(c: char) -> bool {
    c == '\u{feff}' || (c != '\u{85}' && c.is_whitespace())
}

fn fallo<T>(donde: &str, problema: &str) -> Result<T, String> {
    Err(format!("{donde}: {problema}"))
}

/// Un texto no vacío sin caracteres de control; los traducidos (`parrafos`) pueden llevar tabuladores y saltos.
fn texto<'a>(valor: Option<&'a Value>, donde: &str, parrafos: bool) -> Result<&'a str, String> {
    let Some(t) = valor
        .and_then(Value::as_str)
        .filter(|t| !t.chars().all(es_blanco_js))
    else {
        return fallo(donde, "not a text");
    };
    if t.chars()
        .any(|c| es_control(c) && !(parrafos && matches!(c, '\t' | '\n' | '\r')))
    {
        return fallo(donde, "has control characters");
    }
    Ok(t)
}

fn https(valor: Option<&Value>, donde: &str) -> Result<(), String> {
    let url = texto(valor, donde, false)?;
    let Ok(url) = Url::parse(url) else {
        return fallo(donde, "not a URL");
    };
    if url.scheme() != "https" {
        return fallo(donde, "not an https URL");
    }
    Ok(())
}

fn localizado(valor: Option<&Value>, donde: &str) -> Result<(), String> {
    let Some(objeto) = valor.and_then(Value::as_object) else {
        return fallo(donde, "not a text in es, gl and en");
    };
    for idioma in IDIOMAS {
        texto(objeto.get(idioma), &format!("{donde}.{idioma}"), true)?;
    }
    Ok(())
}

fn descarga(valor: &Value, donde: &str) -> Result<(), String> {
    let Some(objeto) = valor.as_object() else {
        return fallo(donde, "not an object");
    };
    let tipo = objeto.get("type").and_then(|t| {
        TipoInstalacion::deserialize(t)
            .ok()
            .filter(|_| t.is_string())
    });
    let Some(tipo) = tipo else {
        return fallo(&format!("{donde}.type"), "unknown install type");
    };
    let instrucciones = objeto.get("instructions");
    if instrucciones.is_some() {
        localizado(instrucciones, &format!("{donde}.instructions"))?;
    }
    let Some(activo) = objeto.get("asset") else {
        if matches!(
            tipo,
            TipoInstalacion::Appimage | TipoInstalacion::Deb | TipoInstalacion::Nsis
        ) {
            return fallo(donde, "a package type without asset");
        }
        if instrucciones.is_none() {
            return fallo(donde, "neither asset nor instructions");
        }
        return Ok(());
    };
    let Some(activo) = activo.as_object() else {
        return fallo(&format!("{donde}.asset"), "not an object");
    };
    let donde_nombre = format!("{donde}.asset.name");
    let nombre = texto(activo.get("name"), &donde_nombre, false)?;
    if nombre == "." || nombre == ".." || nombre.contains(['/', '\\']) || nombre.starts_with('-') {
        return fallo(&donde_nombre, "not a plain file name");
    }
    https(activo.get("url"), &format!("{donde}.asset.url"))?;
    let entero = activo
        .get("size")
        .and_then(Value::as_f64)
        .is_some_and(|n| n.fract() == 0.0 && (0.0..=ENTERO_MAXIMO).contains(&n));
    if !entero {
        return fallo(
            &format!("{donde}.asset.size"),
            "not a whole number of bytes",
        );
    }
    if let Some(sha) = activo.get("sha256") {
        let valida = sha.as_str().is_some_and(|s| {
            s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        });
        if !valida {
            return fallo(
                &format!("{donde}.asset.sha256"),
                "not 64 lowercase hexadecimal digits",
            );
        }
    }
    Ok(())
}

/// Las entradas en el orden de `Object.entries`: primero las claves que son índices de lista, de menor a mayor, y el
/// resto como vienen.
fn entradas(objeto: &Map<String, Value>) -> Vec<(&String, &Value)> {
    let indice = |clave: &str| {
        clave
            .parse::<u32>()
            .ok()
            .filter(|n| *n != u32::MAX && n.to_string() == clave)
    };
    let mut lista: Vec<_> = objeto.iter().collect();
    // Orden estable: las demás claves conservan el suyo.
    lista.sort_by_key(|(clave, _)| indice(clave).map_or((true, 0), |n| (false, n)));
    lista
}

fn comprobar_producto(valor: &Value, donde: &str) -> Result<(), String> {
    let Some(objeto) = valor.as_object() else {
        return fallo(donde, "not an object");
    };
    if !objeto
        .get("id")
        .and_then(Value::as_str)
        .is_some_and(es_id_valido)
    {
        return fallo(&format!("{donde}.id"), "not a valid product id");
    }
    let donde_repo = format!("{donde}.repo");
    let repo = texto(objeto.get("repo"), &donde_repo, false)?;
    let parte = |p: &str| {
        !p.is_empty()
            && p != "."
            && p != ".."
            && p.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
    };
    if !repo
        .split_once('/')
        .is_some_and(|(a, b)| parte(a) && parte(b))
    {
        return fallo(&donde_repo, "not owner/name");
    }
    for clave in ["name", "license", "version", "tag", "publishedAt"] {
        texto(objeto.get(clave), &format!("{donde}.{clave}"), false)?;
    }
    localizado(objeto.get("description"), &format!("{donde}.description"))?;
    for clave in ["icon", "website", "releaseUrl"] {
        https(objeto.get(clave), &format!("{donde}.{clave}"))?;
    }
    let Some(plataformas) = objeto.get("platforms").and_then(Value::as_object) else {
        return fallo(&format!("{donde}.platforms"), "not an object");
    };
    for (plataforma, descargas) in entradas(plataformas) {
        let donde = format!("{donde}.platforms.{plataforma}");
        if plataforma != "linux-x64" && plataforma != "windows-x64" {
            return fallo(&donde, "unknown platform");
        }
        let Some(descargas) = descargas.as_array() else {
            return fallo(&donde, "not a list");
        };
        for (i, item) in descargas.iter().enumerate() {
            descarga(item, &format!("{donde}[{i}]"))?;
        }
    }
    Ok(())
}

/// El primer problema de una entrada del catálogo, o la entrada ya tipada. `donde` es `entry` por defecto en el TS.
pub fn validar_producto(valor: &Value, donde: &str) -> Result<Producto, String> {
    comprobar_producto(valor, donde)?;
    Producto::deserialize(valor).map_err(|e| format!("{donde}: {e}"))
}

/// Valida un catálogo ya leído como JSON; falla con el primer problema y dónde está.
pub fn parsear_catalogo(valor: &Value) -> Result<Catalogo, String> {
    let Some(objeto) = valor
        .as_object()
        .filter(|o| o.get("schemaVersion").and_then(Value::as_f64) == Some(1.0))
    else {
        return fallo("catalog", "not a catalog of schema version 1");
    };
    if objeto.get("beta") != Some(&Value::Bool(true)) {
        return fallo("catalog.beta", "not true");
    }
    texto(objeto.get("generatedAt"), "catalog.generatedAt", false)?;
    let Some(productos) = objeto.get("products").and_then(Value::as_array) else {
        return fallo("catalog.products", "not a list");
    };
    let mut vistos = HashSet::new();
    for (i, item) in productos.iter().enumerate() {
        let donde = format!("products[{i}]");
        comprobar_producto(item, &donde)?;
        let id = item["id"].as_str().unwrap_or_default();
        if !vistos.insert(id) {
            return fallo(&format!("{donde}.id"), &format!("'{id}' is repeated"));
        }
    }
    Catalogo::deserialize(valor).map_err(|e| format!("catalog: {e}"))
}

/// Como `parsear_catalogo` desde el texto; si no es JSON, `not valid JSON` (quien lee añade de dónde venía).
pub fn parsear_catalogo_texto(texto: &str) -> Result<Catalogo, String> {
    let valor: Value =
        serde_json::from_str(&como_js(texto)).map_err(|_| "not valid JSON".to_string())?;
    parsear_catalogo(&valor)
}

/// Reescribe las dos cosas que `JSON.parse` admite y `serde_json` no: un sustituto UTF-16 suelto (pasa a U+FFFD) y
/// un número que desborda (`Infinity` en JS; aquí ±1e308, que se rechaza igual como tamaño). Lo demás no cambia.
/// Queda una diferencia: `serde_json` rechaza 128 niveles de anidamiento o más.
fn como_js(texto: &str) -> Cow<'_, str> {
    let b = texto.as_bytes();
    let hex = |i: usize| -> Option<u16> {
        let trozo = b.get(i..i + 6)?;
        if !trozo.starts_with(b"\\u") || !trozo[2..].iter().all(u8::is_ascii_hexdigit) {
            return None;
        }
        u16::from_str_radix(std::str::from_utf8(&trozo[2..]).ok()?, 16).ok()
    };
    let mut cambios: Vec<(usize, usize, &str)> = Vec::new();
    let (mut i, mut en_cadena) = (0, false);
    while i < b.len() {
        if en_cadena {
            match b[i] {
                b'"' => en_cadena = false,
                b'\\' => match hex(i) {
                    Some(0xd800..=0xdbff) if matches!(hex(i + 6), Some(0xdc00..=0xdfff)) => i += 11,
                    Some(0xd800..=0xdfff) => {
                        cambios.push((i, i + 6, "\\ufffd"));
                        i += 5;
                    }
                    _ => i += 1,
                },
                _ => {}
            }
        } else if b[i] == b'"' {
            en_cadena = true;
        } else if b[i] == b'-' || b[i].is_ascii_digit() {
            let fin = b[i..]
                .iter()
                .position(|c| !matches!(c, b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E'))
                .map_or(b.len(), |n| i + n);
            let numero = &texto[i..fin];
            if numero.parse::<f64>().is_ok_and(f64::is_infinite)
                && serde_json::from_str::<serde::de::IgnoredAny>(numero).is_ok()
            {
                let maximo = if b[i] == b'-' { "-1e308" } else { "1e308" };
                cambios.push((i, fin, maximo));
            }
            i = fin;
            continue;
        }
        i += 1;
    }
    if cambios.is_empty() {
        return Cow::Borrowed(texto);
    }
    let mut salida = String::with_capacity(texto.len());
    let mut desde = 0;
    for (inicio, fin, nuevo) in cambios {
        salida.push_str(&texto[desde..inicio]);
        salida.push_str(nuevo);
        desde = fin;
    }
    salida.push_str(&texto[desde..]);
    Cow::Owned(salida)
}

/// La descarga que usa el cliente: en linux-x64 (decisión 36), AppImage, deb si el sistema puede instalarlo, script,
/// las instrucciones de un deb (decisión 34) o de un plugin (35); en Windows (38), NSIS o las de un plugin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Eleccion<'a> {
    Appimage { download: &'a Descarga },
    Deb { download: &'a Descarga },
    Nsis { download: &'a Descarga },
    Script { download: &'a Descarga },
    DebInstructions { download: &'a Descarga },
    Plugin { download: &'a Descarga },
    Unsupported { downloads: &'a [Descarga] },
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct OpcionesEleccion {
    /// Dónde corre el cliente; `linux-x64` por defecto.
    pub platform: Option<Plataforma>,
    /// Hay apt, dpkg-deb y manera de ejecutar como root.
    pub deb_tools: bool,
}

pub fn elegir_descarga(producto: &Producto, opciones: OpcionesEleccion) -> Eleccion<'_> {
    let plataforma = opciones.platform.unwrap_or(Plataforma::LinuxX64);
    let descargas = producto
        .platforms
        .get(&plataforma)
        .map_or(&[][..], Vec::as_slice);
    let con_archivo = |tipo| {
        descargas
            .iter()
            .find(|d| d.tipo == tipo && d.asset.is_some())
    };
    let primera = |tipo| descargas.iter().find(|d| d.tipo == tipo);
    let nada = Eleccion::Unsupported {
        downloads: descargas,
    };
    if plataforma == Plataforma::WindowsX64 {
        if let Some(download) = con_archivo(TipoInstalacion::Nsis) {
            return Eleccion::Nsis { download };
        }
        // Un script no se ejecuta en Windows (necesita bash).
        return primera(TipoInstalacion::Plugin)
            .map_or(nada, |download| Eleccion::Plugin { download });
    }
    if let Some(download) = con_archivo(TipoInstalacion::Appimage) {
        return Eleccion::Appimage { download };
    }
    let deb = con_archivo(TipoInstalacion::Deb);
    if let Some(download) = deb.filter(|_| opciones.deb_tools) {
        return Eleccion::Deb { download };
    }
    // Un catálogo ajeno puede traer varios scripts: el primero con archivo y, si no, el primero.
    if let Some(download) = con_archivo(TipoInstalacion::Script) {
        return Eleccion::Script { download };
    }
    // Solo instrucciones por los dos lados: las del deb son las de este sistema, antes que las de un script.
    if let Some(download) = deb {
        return Eleccion::DebInstructions { download };
    }
    if let Some(download) = primera(TipoInstalacion::Script) {
        return Eleccion::Script { download };
    }
    primera(TipoInstalacion::Plugin).map_or(nada, |download| Eleccion::Plugin { download })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const CASOS: &str = include_str!("../../../fixtures/client/catalog.json");

    /// Corre todos los casos de una función y junta los que fallan; sin casos, falla.
    fn correr(funcion: &str, hacer: impl Fn(&Value) -> Result<Value, String>) {
        let fixture: Value = serde_json::from_str(CASOS).expect("fixture");
        let casos = fixture[funcion].as_array().expect(funcion);
        assert!(!casos.is_empty(), "{funcion}: sin casos");
        let mal: Vec<String> = casos
            .iter()
            .filter_map(|caso| {
                let sale = match hacer(&caso["input"]) {
                    Ok(v) => json!({ "ok": v }),
                    Err(e) => json!({ "error": e }),
                };
                (sale != caso["expected"]).then(|| format!("{}: {sale}", caso["name"]))
            })
            .collect();
        assert!(mal.is_empty(), "{funcion}:\n{}", mal.join("\n"));
    }

    fn ids(catalogo: Catalogo) -> Value {
        json!(
            catalogo
                .products
                .into_iter()
                .map(|p| p.id)
                .collect::<Vec<_>>()
        )
    }

    #[test]
    fn cada_funcion_del_fixture_tiene_su_test() {
        let fixture: Value = serde_json::from_str(CASOS).expect("fixture");
        let mut claves: Vec<&str> = fixture
            .as_object()
            .expect("objeto")
            .keys()
            .map(String::as_str)
            .collect();
        claves.sort_unstable();
        let corridas = [
            "chooseDownload",
            "constants",
            "control",
            "isValidId",
            "parseCatalog",
            "parseCatalogText",
            "validateProduct",
        ];
        assert_eq!(claves, corridas);
    }

    #[test]
    fn constantes() {
        correr("constants", |nombre| match nombre.as_str() {
            Some("DEFAULT_CATALOG_URL") => Ok(json!(DEFAULT_CATALOG_URL)),
            Some("MAX_CATALOG_BYTES") => Ok(json!(MAX_CATALOG_BYTES)),
            Some("RESERVED_IDS") => Ok(json!(RESERVED_IDS)),
            otro => Err(format!("constante desconocida {otro:?}")),
        });
    }

    #[test]
    fn ids_validos() {
        correr("isValidId", |v| {
            Ok(json!(v.as_str().is_some_and(es_id_valido)))
        });
    }

    #[test]
    fn caracteres_de_control() {
        correr("control", |v| {
            Ok(json!(tiene_control(v.as_str().expect("texto"))))
        });
    }

    #[test]
    fn validar_producto_casos() {
        correr("validateProduct", |v| {
            let donde = v["where"].as_str().unwrap_or("entry");
            validar_producto(&v["value"], donde).map(|p| json!(p.id))
        });
    }

    #[test]
    fn parsear_catalogo_casos() {
        correr("parseCatalog", |v| parsear_catalogo(v).map(ids));
    }

    #[test]
    fn parsear_catalogo_texto_casos() {
        correr("parseCatalogText", |v| {
            parsear_catalogo_texto(v.as_str().expect("texto")).map(ids)
        });
    }

    #[test]
    fn elegir_descarga_casos() {
        correr("chooseDownload", |v| {
            let producto = validar_producto(&v["product"], "entry")?;
            let opciones = v.get("options").map_or_else(Default::default, |o| {
                OpcionesEleccion::deserialize(o).expect("opciones")
            });
            Ok(serde_json::to_value(elegir_descarga(&producto, opciones)).expect("json"))
        });
    }

    #[test]
    fn los_tipos_conservan_todos_los_campos() {
        let fixture: Value = serde_json::from_str(CASOS).expect("fixture");
        let catalogo = &fixture["parseCatalog"][0]["input"];
        let tipado = parsear_catalogo(catalogo).expect("el primer caso es el catálogo completo");
        assert_eq!(&serde_json::to_value(tipado).expect("json"), catalogo);
    }
}
