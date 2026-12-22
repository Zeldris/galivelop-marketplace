//! Lectura de JSON como `JSON.parse` de JS.

use std::borrow::Cow;

use serde_json::Value;

/// El valor de un JSON ya leído como texto; si no lo es, `not valid JSON` (quien lee añade de dónde venía).
///
/// Queda una diferencia con `JSON.parse` que se decide mantener: `serde_json` rechaza 128 niveles de anidamiento o
/// más. Ni el catálogo ni `installed.json` se acercan, y sin ese tope un archivo ajeno podría agotar la pila.
pub(crate) fn leer_json(texto: &str) -> Result<Value, String> {
    serde_json::from_str(&como_js(texto)).map_err(|_| "not valid JSON".to_string())
}

/// Reescribe las dos cosas que `JSON.parse` admite y `serde_json` no: un sustituto UTF-16 suelto (pasa a U+FFFD) y
/// un número que desborda (`Infinity` en JS; aquí ±1e308, que se rechaza igual como tamaño). Lo demás no cambia.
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn un_sustituto_suelto_pasa_a_fffd_y_una_pareja_se_conserva() {
        assert_eq!(leer_json(r#""a\ud800b""#), Ok(json!("a\u{fffd}b")));
        assert_eq!(leer_json(r#""\udc00""#), Ok(json!("\u{fffd}")));
        assert_eq!(leer_json(r#""\ud83d\ude00""#), Ok(json!("\u{1f600}")));
        // Una barra escapada delante no es un sustituto.
        assert_eq!(leer_json(r#""\\ud800""#), Ok(json!("\\ud800")));
    }

    #[test]
    fn un_numero_que_desborda_se_lee() {
        assert_eq!(leer_json("[1e400, -1e400]"), Ok(json!([1e308, -1e308])));
        assert_eq!(leer_json(r#""1e400""#), Ok(json!("1e400")));
    }

    #[test]
    fn lo_que_no_es_json_da_not_valid_json() {
        for texto in ["", "{", "[1,]", "01e400", "{} {}", "\u{feff}{}"] {
            assert_eq!(leer_json(texto), Err("not valid JSON".into()), "{texto:?}");
        }
    }

    #[test]
    fn rechaza_128_niveles_de_anidamiento() {
        let anidado = |n: usize| format!("{}{}", "[".repeat(n), "]".repeat(n));
        assert!(leer_json(&anidado(127)).is_ok());
        assert_eq!(leer_json(&anidado(128)), Err("not valid JSON".into()));
    }
}
