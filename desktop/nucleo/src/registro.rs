//! `installed.json`: lo que instalaron `gvmarket` y la app. Port de las reglas puras de `src/client/registry.ts`:
//! leer y validar el valor, buscar, añadir, quitar y serializar. El archivo y su lock no van aquí.

use serde_json::{Map, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoRegistro {
    AppImage,
    Deb,
    Nsis,
    Script,
}

impl TipoRegistro {
    /// El texto que va en el campo `type`.
    pub fn como_texto(self) -> &'static str {
        match self {
            Self::AppImage => "appimage",
            Self::Deb => "deb",
            Self::Nsis => "nsis",
            Self::Script => "script",
        }
    }

    pub fn de_texto(texto: &str) -> Option<Self> {
        [Self::AppImage, Self::Deb, Self::Nsis, Self::Script]
            .into_iter()
            .find(|tipo| tipo.como_texto() == texto)
    }
}

/// Orden de los campos de una entrada nueva, el de `commands.ts`.
const CAMPOS_ENTRADA: [&str; 6] = ["id", "type", "version", "tag", "installedAt", "package"];

#[derive(Debug, Clone, PartialEq)]
pub struct Entrada {
    pub id: String,
    pub tipo: TipoRegistro,
    /// Versión y tag del catálogo que se instalaron; una actualización es un tag distinto.
    pub version: String,
    pub tag: String,
    /// Fecha ISO.
    pub instalado_el: String,
    /// Solo en `deb`: el nombre del paquete leído del archivo.
    pub paquete: Option<String>,
    /// Los campos en el orden en que se leyeron y los que no se conocen: se reescriben tal cual, como en TS.
    orden: Vec<String>,
    otros: Map<String, Value>,
}

impl Entrada {
    pub fn nueva(
        id: impl Into<String>,
        tipo: TipoRegistro,
        version: impl Into<String>,
        tag: impl Into<String>,
        instalado_el: impl Into<String>,
        paquete: Option<String>,
    ) -> Self {
        Self {
            id: id.into(),
            tipo,
            version: version.into(),
            tag: tag.into(),
            instalado_el: instalado_el.into(),
            paquete,
            orden: CAMPOS_ENTRADA.map(String::from).to_vec(),
            otros: Map::new(),
        }
    }

    fn a_valor(&self) -> Value {
        let mut mapa = Map::new();
        for campo in &self.orden {
            let valor = match campo.as_str() {
                "id" => Some(Value::from(self.id.as_str())),
                "type" => Some(Value::from(self.tipo.como_texto())),
                "version" => Some(Value::from(self.version.as_str())),
                "tag" => Some(Value::from(self.tag.as_str())),
                "installedAt" => Some(Value::from(self.instalado_el.as_str())),
                "package" => self.paquete.as_deref().map(Value::from),
                otro => self.otros.get(otro).cloned(),
            };
            if let Some(valor) = valor {
                mapa.insert(campo.clone(), valor);
            }
        }
        if let Some(paquete) = &self.paquete
            && !mapa.contains_key("package")
        {
            mapa.insert("package".into(), paquete.as_str().into());
        }
        Value::Object(mapa)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Registro {
    pub productos: Vec<Entrada>,
    orden: Vec<String>,
    otros: Map<String, Value>,
}

impl Default for Registro {
    /// El registro vacío (`emptyRegistry`).
    fn default() -> Self {
        Self::con(Vec::new())
    }
}

impl Registro {
    fn con(productos: Vec<Entrada>) -> Self {
        Self {
            productos,
            orden: vec!["schemaVersion".into(), "products".into()],
            otros: Map::new(),
        }
    }

    fn a_valor(&self) -> Value {
        let mut mapa = Map::new();
        for campo in &self.orden {
            let valor = match campo.as_str() {
                "schemaVersion" => Value::from(1),
                "products" => self.productos.iter().map(Entrada::a_valor).collect(),
                otro => self.otros[otro].clone(),
            };
            mapa.insert(campo.clone(), valor);
        }
        Value::Object(mapa)
    }
}

/// El patrón de id del esquema y sus reservados.
// Se sustituye por la validación de `catalogo` después de la fusión.
pub(crate) fn es_id_valido(id: &str) -> bool {
    !["gl", "en", "assets", "brand"].contains(&id)
        && id.split('-').all(|grupo| {
            !grupo.is_empty()
                && grupo
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

/// Regla de nombre de paquete Debian (Policy 5.6.1); además impide que un nombre se lea como una opción.
pub fn es_nombre_paquete(nombre: &str) -> bool {
    let inicial = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit();
    nombre.len() >= 2
        && nombre.bytes().next().is_some_and(inicial)
        && nombre.bytes().all(|b| inicial(b) || b"+.-".contains(&b))
}

/// Un texto con algo que no es espacio y sin los caracteres de control que rechaza el catálogo (`CONTROL`).
fn es_texto(valor: &str) -> bool {
    let control = |c| {
        matches!(c, '\u{0}'..='\u{1f}' | '\u{7f}'..='\u{9f}' | '\u{61c}' | '\u{200b}' | '\u{200e}' | '\u{200f}'
            | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
    };
    valor.chars().any(|c| !c.is_whitespace()) && !valor.chars().any(control)
}

fn analizar_entrada(valor: &Value, indice: usize) -> Result<Entrada, String> {
    let donde = format!("products[{indice}]");
    let Some(mapa) = valor.as_object() else {
        return Err(format!("{donde}: not an object"));
    };
    let campo = |nombre: &str| mapa.get(nombre).and_then(Value::as_str);
    let id = campo("id")
        .filter(|id| es_id_valido(id))
        .ok_or_else(|| format!("{donde}.id: not a valid product id"))?;
    let tipo = campo("type")
        .and_then(TipoRegistro::de_texto)
        .ok_or_else(|| format!("{donde}.type: not appimage, deb, nsis or script"))?;
    let paquete = if tipo == TipoRegistro::Deb {
        let paquete = campo("package")
            .filter(|p| es_nombre_paquete(p))
            .ok_or_else(|| format!("{donde}.package: not a Debian package name"))?;
        Some(paquete.to_string())
    } else if mapa.contains_key("package") {
        // Un `null` también cuenta como presente, como en TS.
        return Err(format!("{donde}.package: only a deb has one"));
    } else {
        None
    };
    let texto = |nombre: &str| {
        campo(nombre)
            .filter(|t| es_texto(t))
            .map(String::from)
            .ok_or_else(|| format!("{donde}.{nombre}: not a text"))
    };
    let (version, tag, instalado_el) = (texto("version")?, texto("tag")?, texto("installedAt")?);
    let otros = mapa
        .iter()
        .filter(|(clave, _)| !CAMPOS_ENTRADA.contains(&clave.as_str()))
        .map(|(clave, valor)| (clave.clone(), valor.clone()))
        .collect();
    Ok(Entrada {
        id: id.into(),
        tipo,
        version,
        tag,
        instalado_el,
        paquete,
        orden: mapa.keys().cloned().collect(),
        otros,
    })
}

/// `parseRegistry`: valida un JSON ya leído; el error es el mismo texto que en TS.
pub fn analizar_registro(valor: &Value) -> Result<Registro, String> {
    const NO_ES: &str = "not a registry of schema version 1";
    let mapa = valor.as_object().ok_or(NO_ES)?;
    // `as_f64`: en JavaScript `1.0` es `1`.
    let esquema = mapa.get("schemaVersion").and_then(Value::as_f64);
    let lista = mapa.get("products").and_then(Value::as_array);
    let (Some(1.0), Some(lista)) = (esquema, lista) else {
        return Err(NO_ES.into());
    };
    let mut productos: Vec<Entrada> = Vec::with_capacity(lista.len());
    for (indice, valor) in lista.iter().enumerate() {
        let entrada = analizar_entrada(valor, indice)?;
        if buscar(&productos, &entrada.id).is_some() {
            return Err(format!(
                "products[{indice}].id: '{}' is repeated",
                entrada.id
            ));
        }
        productos.push(entrada);
    }
    Ok(Registro {
        productos,
        orden: mapa.keys().cloned().collect(),
        otros: mapa
            .iter()
            .filter(|(clave, _)| !["schemaVersion", "products"].contains(&clave.as_str()))
            .map(|(clave, valor)| (clave.clone(), valor.clone()))
            .collect(),
    })
}

fn buscar<'a>(productos: &'a [Entrada], id: &str) -> Option<&'a Entrada> {
    productos.iter().find(|entrada| entrada.id == id)
}

/// `findEntry`
pub fn buscar_entrada<'a>(registro: &'a Registro, id: &str) -> Option<&'a Entrada> {
    buscar(&registro.productos, id)
}

/// `withEntry`: un registro nuevo con `entrada` añadida al final, en lugar de la del mismo id.
pub fn con_entrada(registro: &Registro, entrada: Entrada) -> Registro {
    let mut nuevo = sin_entrada(registro, &entrada.id);
    nuevo.productos.push(entrada);
    nuevo
}

/// `withoutEntry`: un registro nuevo sin `id`.
pub fn sin_entrada(registro: &Registro, id: &str) -> Registro {
    Registro::con(
        registro
            .productos
            .iter()
            .filter(|entrada| entrada.id != id)
            .cloned()
            .collect(),
    )
}

/// JavaScript escribe `2.0` como `2`.
fn como_en_javascript(valor: &mut Value) {
    match valor {
        Value::Number(numero) if numero.is_f64() => {
            if let Some(real) = numero.as_f64()
                && real.fract() == 0.0
                && real.abs() < 9e15
            {
                *valor = Value::from(real as i64);
            }
        }
        Value::Array(lista) => lista.iter_mut().for_each(como_en_javascript),
        Value::Object(mapa) => mapa.values_mut().for_each(como_en_javascript),
        _ => {}
    }
}

/// El texto exacto que escribe `writeRegistry`: valida antes, sangra con dos espacios y acaba en salto de línea.
pub fn serializar_registro(registro: &Registro) -> Result<String, String> {
    let mut valor = registro.a_valor();
    analizar_registro(&valor)?;
    como_en_javascript(&mut valor);
    Ok(format!("{valor:#}\n"))
}

/// Lo común de los tests que corren los casos compartidos de `fixtures/client/`.
#[cfg(test)]
pub(crate) mod casos {
    use serde_json::{Value, json};

    /// Corre cada caso de `funcion`; `hacer` devuelve lo que la función dio con `input`. Sin casos, falla.
    pub fn correr(fixtures: &str, funcion: &str, hacer: impl Fn(&Value) -> Result<Value, String>) {
        let todo: Value = serde_json::from_str(fixtures).expect("fixtures: JSON no válido");
        let casos = todo[funcion].as_array().expect("fixtures: falta la lista");
        assert!(!casos.is_empty(), "{funcion}: no hay casos");
        for caso in casos {
            let sale = match hacer(&caso["input"]) {
                Ok(valor) => json!({ "ok": valor }),
                Err(error) => json!({ "error": error }),
            };
            assert_eq!(sale, caso["expected"], "{funcion}: {}", caso["name"]);
        }
    }

    /// Las listas del archivo son justo las que prueba el módulo.
    pub fn listas(fixtures: &str, esperadas: &[&str]) {
        let todo: Value = serde_json::from_str(fixtures).expect("fixtures: JSON no válido");
        let mut hay: Vec<_> = todo.as_object().expect("un objeto").keys().collect();
        let mut esperadas = esperadas.to_vec();
        hay.sort();
        esperadas.sort();
        assert_eq!(hay, esperadas);
    }

    pub fn texto(valor: &Value) -> &str {
        valor.as_str().expect("fixtures: se esperaba un texto")
    }
}

#[cfg(test)]
mod tests {
    use super::casos::{correr, listas, texto};
    use super::*;

    const CASOS: &str = include_str!("../../../fixtures/client/registry.json");

    fn registro(valor: &Value) -> Registro {
        analizar_registro(valor).expect("fixtures: registro no válido")
    }

    #[test]
    fn casos_compartidos() {
        listas(
            CASOS,
            &[
                "parseRegistry",
                "findEntry",
                "withEntry",
                "withoutEntry",
                "serializeRegistry",
                "packageName",
            ],
        );
        correr(CASOS, "parseRegistry", |v| {
            analizar_registro(v).map(|r| r.a_valor())
        });
        correr(CASOS, "findEntry", |v| {
            let leido = registro(&v["registry"]);
            let hallada = buscar_entrada(&leido, texto(&v["id"]));
            Ok(hallada.map(Entrada::a_valor).unwrap_or(Value::Null))
        });
        correr(CASOS, "withEntry", |v| {
            let suelta = serde_json::json!({ "schemaVersion": 1, "products": [v["entry"]] });
            let entrada = registro(&suelta).productos.remove(0);
            serializar_registro(&con_entrada(&registro(&v["registry"]), entrada)).map(Value::from)
        });
        correr(CASOS, "withoutEntry", |v| {
            let nuevo = sin_entrada(&registro(&v["registry"]), texto(&v["id"]));
            serializar_registro(&nuevo).map(Value::from)
        });
        correr(CASOS, "serializeRegistry", |v| {
            analizar_registro(v)
                .and_then(|r| serializar_registro(&r))
                .map(Value::from)
        });
        correr(CASOS, "packageName", |v| {
            Ok(es_nombre_paquete(texto(v)).into())
        });
    }

    #[test]
    fn una_entrada_nueva_se_escribe_en_el_orden_de_ts_y_se_valida() {
        let entrada = Entrada::nueva(
            "demo",
            TipoRegistro::Deb,
            "1",
            "v1",
            "hoy",
            Some("demo-app".into()),
        );
        let texto =
            serializar_registro(&con_entrada(&Registro::default(), entrada.clone())).unwrap();
        let campos: Vec<_> = CAMPOS_ENTRADA
            .iter()
            .map(|campo| texto.find(&format!("\"{campo}\"")).unwrap())
            .collect();
        assert!(campos.is_sorted());
        let mala = Entrada {
            id: "../x".into(),
            ..entrada
        };
        assert_eq!(
            serializar_registro(&con_entrada(&Registro::default(), mala)),
            Err("products[0].id: not a valid product id".into())
        );
    }
}
