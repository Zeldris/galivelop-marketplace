//! El acceso de menú (`.desktop`) y la regla del cambio de tipo: port de `src/client/install.ts` y de `typeChanged`
//! de `src/client/commands.ts`.

use crate::registro::TipoRegistro;

/// La línea que dice que un `.desktop` es de gvmarket.
pub const MARCA: &str = "X-Gvmarket-Id";

/// `execArgument`: la ruta como un argumento de `Exec`, entre comillas, con los escapes de la especificación y
/// después el de texto de las barras invertidas.
pub fn argumento_exec(ruta: &str) -> String {
    let mut entre = String::from('"');
    for c in ruta.chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            entre.push('\\');
        }
        entre.push(c);
    }
    entre.push('"');
    entre.replace('%', "%%").replace('\\', "\\\\")
}

/// Un valor de texto: la barra invertida y los saltos, escapados.
fn como_texto(valor: &str) -> String {
    valor
        .replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t")
}

/// `desktopEntry`: un icono vacío no se escribe, como en TS.
pub fn entrada_desktop(id: &str, nombre: &str, appimage: &str, icono: Option<&str>) -> String {
    let icono = icono
        .filter(|icono| !icono.is_empty())
        .map(|icono| format!("Icon={}\n", como_texto(icono)))
        .unwrap_or_default();
    format!(
        "[Desktop Entry]\nType=Application\nName={}\nExec={}\n{icono}Categories=Utility;\n{MARCA}={id}\n",
        como_texto(nombre),
        argumento_exec(appimage),
    )
}

/// `typeChanged`: lo instalado es de un tipo y el catálogo ofrece ahora otro instalable (`clase` es la de
/// `chooseDownload`). Un deb sin herramientas cae en sus instrucciones o en un script; ninguno reemplaza al deb.
pub fn tipo_cambiado(clase: &str, instalado: TipoRegistro) -> bool {
    (instalado == TipoRegistro::Deb && clase == "script")
        || TipoRegistro::de_texto(clase).is_some_and(|nuevo| nuevo != instalado)
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;
    use crate::registro::casos::{correr, listas, texto};

    const CASOS: &str = include_str!("../../../fixtures/client/desktop.json");

    #[test]
    fn casos_compartidos() {
        listas(
            CASOS,
            &["marker", "execArgument", "desktopEntry", "typeChanged"],
        );
        correr(CASOS, "marker", |_| Ok(MARCA.into()));
        correr(CASOS, "execArgument", |v| {
            Ok(argumento_exec(texto(v)).into())
        });
        correr(CASOS, "desktopEntry", |v| {
            Ok(Value::from(entrada_desktop(
                texto(&v["id"]),
                texto(&v["name"]),
                texto(&v["appImage"]),
                v.get("icon").map(texto),
            )))
        });
        correr(CASOS, "typeChanged", |v| {
            let instalado = TipoRegistro::de_texto(texto(&v["installed"])).expect("fixtures: tipo");
            Ok(tipo_cambiado(texto(&v["kind"]), instalado).into())
        });
    }
}
