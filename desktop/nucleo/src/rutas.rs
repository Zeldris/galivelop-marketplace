//! Dónde se guarda cada cosa: port de `src/client/paths.ts`. Las rutas son textos porque cada plataforma tiene su
//! separador y aquí se calculan las dos en cualquier máquina, como `node:path` en `posix` y en `win32`.

use std::collections::HashMap;

use crate::catalogo::{Plataforma, es_id_valido};

impl Plataforma {
    fn es_separador(self, c: char) -> bool {
        c == '/' || (self == Self::WindowsX64 && c == '\\')
    }

    /// `isAbsolute` de Node.
    fn es_absoluta(self, ruta: &str) -> bool {
        let b = ruta.as_bytes();
        ruta.starts_with(|c| self.es_separador(c))
            || (self == Self::WindowsX64
                && b.len() > 2
                && b[0].is_ascii_alphabetic()
                && b[1] == b':'
                && self.es_separador(b[2] as char))
    }

    /// Los segmentos sin vacíos, `.` ni `..`, unidos con el separador.
    pub(crate) fn limpiar(self, resto: &str, separador: &str) -> String {
        let mut segmentos = Vec::new();
        for segmento in resto.split(|c| self.es_separador(c)) {
            match segmento {
                "" | "." => {}
                ".." => {
                    segmentos.pop();
                }
                otro => segmentos.push(otro),
            }
        }
        segmentos.join(separador)
    }

    /// `join` de Node para una primera parte absoluta y un último segmento que es un nombre.
    fn unir(self, partes: &[&str]) -> String {
        if self == Self::LinuxX64 {
            return format!("/{}", self.limpiar(&partes.join("/"), "/"));
        }
        let sep = |c| self.es_separador(c);
        let mut unida = partes.join("\\");
        // Solo una primera parte que empieza por dos separadores y un nombre es una ruta de red.
        let inicio: Vec<char> = partes[0].chars().take(3).collect();
        let de_red = matches!(inicio[..], [a, b, c] if sep(a) && sep(b) && !sep(c));
        if !de_red {
            let sin_barras = unida.trim_start_matches(sep);
            if unida.len() - sin_barras.len() >= 2 {
                unida = format!("\\{sin_barras}");
            }
        }
        // La raíz: `\\servidor\recurso`, `\\.` o `\\?`, `C:` o nada.
        if let Some(red) = unida.strip_prefix(sep).and_then(|r| r.strip_prefix(sep))
            && let Some((servidor, resto)) = red.split_once(sep)
            && !servidor.is_empty()
        {
            let resto = resto.trim_start_matches(sep);
            let (recurso, cola) = resto.split_once(sep).unwrap_or((resto, ""));
            if !recurso.is_empty() {
                if servidor == "." || servidor == "?" {
                    return format!("\\\\{servidor}\\{}", self.limpiar(resto, "\\"));
                }
                return format!("\\\\{servidor}\\{recurso}\\{}", self.limpiar(cola, "\\"));
            }
        }
        let b = unida.as_bytes();
        if b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
            return format!("{}\\{}", &unida[..2], self.limpiar(&unida[2..], "\\"));
        }
        format!("\\{}", self.limpiar(&unida, "\\"))
    }
}

/// `ClientPaths`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rutas {
    pub plataforma: Plataforma,
    /// Linux: `$XDG_DATA_HOME/gvmarket` o `~/.local/share/gvmarket`. Windows: `%LOCALAPPDATA%\gvmarket`.
    pub datos: String,
    /// `<datos>/installed.json`
    pub registro: String,
    /// `<datos>/icons`
    pub iconos: String,
    /// `~/Desktop/galivelop-apps`
    pub aplicaciones: String,
    /// `~/Applications`, donde iban antes las AppImage.
    pub aplicaciones_antiguas: String,
    /// `<XDG_DATA_HOME>/applications`
    pub accesos: String,
}

/// `clientPaths`: una `XDG_DATA_HOME` (o `LOCALAPPDATA`) relativa o vacía no cuenta.
pub fn rutas_cliente(
    entorno: &HashMap<String, String>,
    casa: &str,
    plataforma: Plataforma,
) -> Result<Rutas, String> {
    if !plataforma.es_absoluta(casa) {
        return Err(format!("home folder '{casa}': not an absolute path"));
    }
    let (variable, resto): (_, &[&str]) = match plataforma {
        Plataforma::WindowsX64 => ("LOCALAPPDATA", &["AppData", "Local"]),
        Plataforma::LinuxX64 => ("XDG_DATA_HOME", &[".local", "share"]),
    };
    let base = entorno
        .get(variable)
        .filter(|valor| plataforma.es_absoluta(valor))
        .cloned()
        .unwrap_or_else(|| plataforma.unir(&[&[casa], resto].concat()));
    let unir = |partes: &[&str]| plataforma.unir(partes);
    let datos = unir(&[&base, "gvmarket"]);
    Ok(Rutas {
        plataforma,
        registro: unir(&[&datos, "installed.json"]),
        iconos: unir(&[&datos, "icons"]),
        aplicaciones: unir(&[casa, "Desktop", "galivelop-apps"]),
        aplicaciones_antiguas: unir(&[casa, "Applications"]),
        accesos: unir(&[&base, "applications"]),
        datos,
    })
}

fn comprobado(id: &str) -> Result<&str, String> {
    if es_id_valido(id) {
        Ok(id)
    } else {
        Err(format!("'{id}': not a valid product id"))
    }
}

/// `appImagePath`
pub fn ruta_appimage(rutas: &Rutas, id: &str) -> Result<String, String> {
    let nombre = format!("{}.AppImage", comprobado(id)?);
    Ok(rutas.plataforma.unir(&[&rutas.aplicaciones, &nombre]))
}

/// `oldAppImagePath`
pub fn ruta_appimage_antigua(rutas: &Rutas, id: &str) -> Result<String, String> {
    let nombre = format!("{}.AppImage", comprobado(id)?);
    Ok(rutas
        .plataforma
        .unir(&[&rutas.aplicaciones_antiguas, &nombre]))
}

/// `desktopPath`
pub fn ruta_acceso(rutas: &Rutas, id: &str) -> Result<String, String> {
    let nombre = format!("gvmarket-{}.desktop", comprobado(id)?);
    Ok(rutas.plataforma.unir(&[&rutas.accesos, &nombre]))
}

/// La extensión de un icono es una palabra corta en minúsculas.
pub(crate) fn es_extension_icono(extension: &str) -> bool {
    (1..=5).contains(&extension.len())
        && extension
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

/// `iconPath`: la extensión se comprueba antes que el id.
pub fn ruta_icono(rutas: &Rutas, id: &str, extension: &str) -> Result<String, String> {
    if !es_extension_icono(extension) {
        return Err(format!("icon extension '{extension}': not allowed"));
    }
    let nombre = format!("{}.{extension}", comprobado(id)?);
    Ok(rutas.plataforma.unir(&[&rutas.iconos, &nombre]))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::registro::casos::{correr, listas, texto};

    const CASOS: &str = include_str!("../../../fixtures/client/paths.json");

    fn rutas(v: &Value) -> Result<Rutas, String> {
        let entorno = serde_json::from_value(v["env"].clone()).expect("fixtures: env");
        let plataforma = match texto(&v["platform"]) {
            "linux-x64" => Plataforma::LinuxX64,
            "windows-x64" => Plataforma::WindowsX64,
            otra => panic!("fixtures: plataforma {otra}"),
        };
        rutas_cliente(&entorno, texto(&v["home"]), plataforma)
    }

    #[test]
    fn casos_compartidos() {
        listas(
            CASOS,
            &[
                "clientPaths",
                "appImagePath",
                "oldAppImagePath",
                "desktopPath",
                "iconPath",
            ],
        );
        correr(CASOS, "clientPaths", |v| {
            rutas(v).map(|r| {
                json!({
                    "dataDir": r.datos,
                    "registry": r.registro,
                    "iconsDir": r.iconos,
                    "applicationsDir": r.aplicaciones,
                    "oldApplicationsDir": r.aplicaciones_antiguas,
                    "desktopDir": r.accesos,
                })
            })
        });
        type DeId = fn(&Rutas, &str) -> Result<String, String>;
        let de_id: [(&str, DeId); 3] = [
            ("appImagePath", ruta_appimage),
            ("oldAppImagePath", ruta_appimage_antigua),
            ("desktopPath", ruta_acceso),
        ];
        for (funcion, hacer) in de_id {
            correr(CASOS, funcion, |v| {
                hacer(&rutas(v)?, texto(&v["id"])).map(Value::from)
            });
        }
        correr(CASOS, "iconPath", |v| {
            ruta_icono(&rutas(v)?, texto(&v["id"]), texto(&v["extension"])).map(Value::from)
        });
    }
}
