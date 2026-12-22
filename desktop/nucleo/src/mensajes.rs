//! Mensajes en es, gl y en: port de `src/client/messages.ts`. `{nombre}` marca un valor que rellena `mensaje`.
//! Los textos se comparan enteros con los de TS en `fixtures/client/messages.json`.

use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Idioma {
    Es,
    Gl,
    En,
}

/// Cada mensaje con su clave de TS y sus tres textos: a ninguno le puede faltar un idioma.
macro_rules! mensajes {
    ($($nombre:ident = $clave:literal { es: $es:literal, gl: $gl:literal, en: $en:literal, })*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Clave {
            $($nombre,)*
        }

        impl Clave {
            pub const TODAS: &[Clave] = &[$(Clave::$nombre,)*];

            /// El nombre de la clave en TS.
            pub fn como_texto(self) -> &'static str {
                match self {
                    $(Clave::$nombre => $clave,)*
                }
            }

            /// El texto sin rellenar.
            pub fn plantilla(self, idioma: Idioma) -> &'static str {
                match self {
                    $(Clave::$nombre => match idioma {
                        Idioma::Es => $es,
                        Idioma::Gl => $gl,
                        Idioma::En => $en,
                    },)*
                }
            }
        }
    };
}

/// `pickLanguage`: decide la primera de LC_ALL, LC_MESSAGES y LANG que no esté vacía; lo que no sea es ni gl, en.
pub fn elegir_idioma(entorno: &HashMap<String, String>) -> Idioma {
    let valor = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|nombre| entorno.get(*nombre))
        .find(|valor| !valor.is_empty());
    let Some(valor) = valor else {
        return Idioma::En;
    };
    let minusculas = valor.to_lowercase();
    match minusculas.split(|c: char| !c.is_ascii_lowercase()).next() {
        Some("es") => Idioma::Es,
        Some("gl") => Idioma::Gl,
        _ => Idioma::En,
    }
}

/// Cambia cada `{nombre}` por su valor (vacío si falta), de una pasada: un valor no se vuelve a mirar.
fn rellenar(plantilla: &str, valores: &[(&str, &str)]) -> String {
    let mut sale = String::new();
    let mut resto = plantilla;
    while let Some(abre) = resto.find('{') {
        sale.push_str(&resto[..abre]);
        let dentro = &resto[abre + 1..];
        let fin = dentro
            .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .unwrap_or(dentro.len());
        if fin > 0 && dentro[fin..].starts_with('}') {
            let nombre = &dentro[..fin];
            if let Some((_, valor)) = valores.iter().find(|(n, _)| *n == nombre) {
                sale.push_str(valor);
            }
            resto = &dentro[fin + 1..];
        } else {
            sale.push('{');
            resto = dentro;
        }
    }
    sale.push_str(resto);
    sale
}

/// `message`
pub fn mensaje(idioma: Idioma, clave: Clave, valores: &[(&str, &str)]) -> String {
    rellenar(clave.plantilla(idioma), valores)
}

mensajes! {
    Usage = "usage" {
        es: "Uso:\n  gvmarket list\n  gvmarket install <id>\n  gvmarket update [<id>]\n  gvmarket remove <id>\nOpción: --catalog <archivo o URL https>",
        gl: "Uso:\n  gvmarket list\n  gvmarket install <id>\n  gvmarket update [<id>]\n  gvmarket remove <id>\nOpción: --catalog <ficheiro ou URL https>",
        en: "Usage:\n  gvmarket list\n  gvmarket install <id>\n  gvmarket update [<id>]\n  gvmarket remove <id>\nOption: --catalog <file or https URL>",
    }
    Error = "error" {
        es: "Error: {reason}",
        gl: "Erro: {reason}",
        en: "Error: {reason}",
    }
    NoProducts = "noProducts" {
        es: "El catálogo no tiene productos.",
        gl: "O catálogo non ten produtos.",
        en: "The catalog has no products.",
    }
    ListLine = "listLine" {
        es: "{id}  {version}  {name} [{state}]",
        gl: "{id}  {version}  {name} [{state}]",
        en: "{id}  {version}  {name} [{state}]",
    }
    StateNone = "stateNone" {
        es: "sin instalar",
        gl: "sen instalar",
        en: "not installed",
    }
    StateInstalled = "stateInstalled" {
        es: "instalado",
        gl: "instalado",
        en: "installed",
    }
    StateUpdate = "stateUpdate" {
        es: "instalado {installed}, hay actualización",
        gl: "instalado {installed}, hai actualización",
        en: "installed {installed}, update available",
    }
    UnknownProduct = "unknownProduct" {
        es: "'{id}' no está en el catálogo.",
        gl: "'{id}' non está no catálogo.",
        en: "'{id}' is not in the catalog.",
    }
    NotInstalled = "notInstalled" {
        es: "'{id}' no está instalado.",
        gl: "'{id}' non está instalado.",
        en: "'{id}' is not installed.",
    }
    Unsupported = "unsupported" {
        es: "gvmarket no puede instalar '{id}' en este sistema. Sigue las instrucciones o mira la release: {url}",
        gl: "gvmarket non pode instalar '{id}' neste sistema. Segue as instrucións ou mira a release: {url}",
        en: "'{id}' cannot be installed by gvmarket on this system. Follow the instructions, or see the release: {url}",
    }
    NoSha = "noSha" {
        es: "Aviso: el catálogo no trae sha256 de {name}; solo se comprobará su tamaño.",
        gl: "Aviso: o catálogo non trae sha256 de {name}; só se comprobará o seu tamaño.",
        en: "Warning: the catalog has no sha256 for {name}; only its size will be checked.",
    }
    ConfirmNoSha = "confirmNoSha" {
        es: "¿Instalar sin comprobar la sha256?",
        gl: "Instalar sen comprobar a sha256?",
        en: "Install without checking the sha256?",
    }
    NoTerminal = "noTerminal" {
        es: "No hay terminal para pedir confirmación: se toma como no.",
        gl: "Non hai terminal para pedir confirmación: tómase como non.",
        en: "No terminal to ask for confirmation: taking the answer as no.",
    }
    Cancelled = "cancelled" {
        es: "Cancelado.",
        gl: "Cancelado.",
        en: "Cancelled.",
    }
    Downloading = "downloading" {
        es: "Descargando {name}...",
        gl: "Descargando {name}...",
        en: "Downloading {name}...",
    }
    Installed = "installed" {
        es: "Instalado '{id}' {version} en {path}.",
        gl: "Instalado '{id}' {version} en {path}.",
        en: "Installed '{id}' {version} in {path}.",
    }
    Moved = "moved" {
        es: "Se movió '{id}' de {from} a {path}.",
        gl: "Moveuse '{id}' de {from} a {path}.",
        en: "Moved '{id}' from {from} to {path}.",
    }
    Ambiguous = "ambiguous" {
        es: "'{id}': no hay acceso de menú que diga cuál de estos dos archivos instaló gvmarket, así que no se tocó ninguno: {current} y {old}. Aparta el que no sea de gvmarket y repite la orden.",
        gl: "'{id}': non hai acceso de menú que diga cal destes dous ficheiros instalou gvmarket, así que non se tocou ningún: {current} e {old}. Aparta o que non sexa de gvmarket e repite a orde.",
        en: "'{id}': there is no menu entry to say which of these two files gvmarket installed, so neither was touched: {current} and {old}. Move away the one that is not from gvmarket and run the command again.",
    }
    KeptBoth = "keptBoth" {
        es: "Se conservaron los dos archivos, porque no se puede saber cuál instaló gvmarket: {current} y {old}.",
        gl: "Conserváronse os dous ficheiros, porque non se pode saber cal instalou gvmarket: {current} e {old}.",
        en: "Both files were kept, because there is no telling which one gvmarket installed: {current} and {old}.",
    }
    ScriptSaved = "scriptSaved" {
        es: "El script está en {path}",
        gl: "O script está en {path}",
        en: "The script is at {path}",
    }
    ScriptInstructions = "scriptInstructions" {
        es: "No hay asset que descargar. Instrucciones:",
        gl: "Non hai asset que descargar. Instrucións:",
        en: "No asset to download. Instructions:",
    }
    ConfirmRun = "confirmRun" {
        es: "¿Ejecutar el script ahora? (sha256: {sha256}, {size} bytes)",
        gl: "Executar o script agora? (sha256: {sha256}, {size} bytes)",
        en: "Run the script now? (sha256: {sha256}, {size} bytes)",
    }
    ScriptNotRun = "scriptNotRun" {
        es: "No se ejecutó el script. Ejecútalo tú cuando quieras.",
        gl: "Non se executou o script. Execútao ti cando queiras.",
        en: "The script was not run. Run it yourself when you want.",
    }
    ScriptFailed = "scriptFailed" {
        es: "El script terminó con código {code}; no se registra como instalado.",
        gl: "O script rematou co código {code}; non se rexistra como instalado.",
        en: "The script ended with code {code}; not registered as installed.",
    }
    ScriptDone = "scriptDone" {
        es: "Script de '{id}' {version} terminado y registrado.",
        gl: "Script de '{id}' {version} rematado e rexistrado.",
        en: "Script of '{id}' {version} done and registered.",
    }
    UpToDate = "upToDate" {
        es: "'{id}' está al día ({version}).",
        gl: "'{id}' está ao día ({version}).",
        en: "'{id}' is up to date ({version}).",
    }
    Updating = "updating" {
        es: "Actualizando '{id}' de {from} a {to}.",
        gl: "Actualizando '{id}' de {from} a {to}.",
        en: "Updating '{id}' from {from} to {to}.",
    }
    NothingToUpdate = "nothingToUpdate" {
        es: "Nada que actualizar.",
        gl: "Nada que actualizar.",
        en: "Nothing to update.",
    }
    Removed = "removed" {
        es: "Quitado '{id}'.",
        gl: "Quitado '{id}'.",
        en: "Removed '{id}'.",
    }
    CannotRemoveScript = "cannotRemoveScript" {
        es: "'{id}' se instaló con un script; gvmarket no puede quitarlo. Usa sus propias instrucciones.",
        gl: "'{id}' instalouse cun script; gvmarket non pode quitalo. Usa as súas propias instrucións.",
        en: "'{id}' was installed by a script; gvmarket cannot remove it. Use its own instructions.",
    }
    TypeChanged = "typeChanged" {
        es: "'{id}' cambió de tipo de instalación (AppImage, deb, NSIS o script) en el catálogo; gvmarket no actualiza entre tipos. Quítalo antes, con la app del marketplace o con 'gvmarket remove {id}' (si lo instaló un script, con sus propias instrucciones), e instálalo de nuevo.",
        gl: "'{id}' cambiou de tipo de instalación (AppImage, deb, NSIS ou script) no catálogo; gvmarket non actualiza entre tipos. Quítao antes, coa app do marketplace ou con 'gvmarket remove {id}' (se o instalou un script, coas súas propias instrucións), e instálao de novo.",
        en: "'{id}' changed its kind of install (AppImage, deb, NSIS or script) in the catalog; gvmarket does not update across kinds. Remove it first, with the marketplace app or with 'gvmarket remove {id}' (if a script installed it, with its own instructions), and install it again.",
    }
    DebPackage = "debPackage" {
        es: "El archivo {name} instala el paquete Debian {package}.",
        gl: "O ficheiro {name} instala o paquete Debian {package}.",
        en: "The file {name} installs the Debian package {package}.",
    }
    ConfirmDeb = "confirmDeb" {
        es: "¿Instalar el paquete {package} con apt como administrador? (sha256: {sha256}, {size} bytes)",
        gl: "Instalar o paquete {package} con apt como administrador? (sha256: {sha256}, {size} bytes)",
        en: "Install the package {package} with apt as administrator? (sha256: {sha256}, {size} bytes)",
    }
    DebNotInstalled = "debNotInstalled" {
        es: "No se instaló el paquete.",
        gl: "Non se instalou o paquete.",
        en: "The package was not installed.",
    }
    DebFailed = "debFailed" {
        es: "apt terminó con código {code}; no se registra como instalado.",
        gl: "apt rematou co código {code}; non se rexistra como instalado.",
        en: "apt ended with code {code}; not registered as installed.",
    }
    DebPackageChanged = "debPackageChanged" {
        es: "'{id}' se instaló como el paquete {registered} pero este deb es el paquete {package}; no se instaló nada. Quítalo antes, con la app del marketplace o con 'gvmarket remove {id}', e instálalo de nuevo.",
        gl: "'{id}' instalouse como o paquete {registered} pero este deb é o paquete {package}; non se instalou nada. Quítao antes, coa app do marketplace ou con 'gvmarket remove {id}', e instálao de novo.",
        en: "'{id}' was installed as the package {registered} but this deb is the package {package}; nothing was installed. Remove it first, with the marketplace app or with 'gvmarket remove {id}', and install it again.",
    }
    DebUpdateToolsMissing = "debUpdateToolsMissing" {
        es: "'{id}' está instalado como deb y este sistema no tiene apt y dpkg-deb (o no tiene pkexec ni sudo); gvmarket no puede actualizarlo aquí. Actualízalo a mano.",
        gl: "'{id}' está instalado como deb e este sistema non ten apt e dpkg-deb (ou non ten pkexec nin sudo); gvmarket non pode actualizalo aquí. Actualízao a man.",
        en: "'{id}' is installed as a deb and this system has no apt and dpkg-deb (or no pkexec or sudo); gvmarket cannot update it here. Update it by hand.",
    }
    DebChanged = "debChanged" {
        es: "El archivo descargado de {package} cambió mientras se esperaba; no se instaló nada.",
        gl: "O ficheiro descargado de {package} cambiou mentres se agardaba; non se instalou nada.",
        en: "The downloaded file for {package} changed while waiting; nothing was installed.",
    }
    DebNotRegistered = "debNotRegistered" {
        es: "apt instaló el paquete {package} pero no se pudo registrar ({reason}); quítalo con apt si no lo quieres.",
        gl: "apt instalou o paquete {package} pero non se puido rexistrar ({reason}); quítao con apt se non o queres.",
        en: "apt installed the package {package} but it could not be registered ({reason}); remove it with apt if you do not want it.",
    }
    DebDone = "debDone" {
        es: "Instalado '{id}' {version} como el paquete {package}.",
        gl: "Instalado '{id}' {version} como o paquete {package}.",
        en: "Installed '{id}' {version} as the package {package}.",
    }
    BadPackage = "badPackage" {
        es: "{name}: el nombre de paquete '{package}' no es un nombre Debian válido; no se instala.",
        gl: "{name}: o nome de paquete '{package}' non é un nome Debian válido; non se instala.",
        en: "{name}: the package name '{package}' is not a valid Debian name; not installing it.",
    }
    DebToolsMissing = "debToolsMissing" {
        es: "Este sistema no tiene apt y dpkg-deb (o no tiene pkexec ni sudo); gvmarket no instala el deb. Instrucciones:",
        gl: "Este sistema non ten apt e dpkg-deb (ou non ten pkexec nin sudo); gvmarket non instala o deb. Instrucións:",
        en: "This system has no apt and dpkg-deb (or no pkexec or sudo); gvmarket does not install the deb. Instructions:",
    }
    DebInstructionsOnly = "debInstructionsOnly" {
        es: "Mira la release: {url}",
        gl: "Mira a release: {url}",
        en: "See the release: {url}",
    }
    PluginInstructions = "pluginInstructions" {
        es: "'{id}' es un plugin; gvmarket no lo instala. Instrucciones y release: {url}",
        gl: "'{id}' é un plugin; gvmarket non o instala. Instrucións e release: {url}",
        en: "'{id}' is a plugin; gvmarket does not install it. Instructions and release: {url}",
    }
    ConfirmRemoveDeb = "confirmRemoveDeb" {
        es: "¿Quitar el paquete {package} con apt como administrador?",
        gl: "Quitar o paquete {package} con apt como administrador?",
        en: "Remove the package {package} with apt as administrator?",
    }
    RemoveFailed = "removeFailed" {
        es: "La desinstalación terminó con código {code} (apt o el desinstalador); el producto sigue registrado.",
        gl: "A desinstalación rematou co código {code} (apt ou o desinstalador); o produto segue rexistrado.",
        en: "The removal ended with code {code} (apt or the uninstaller); the product stays registered.",
    }
    CannotRemoveDeb = "cannotRemoveDeb" {
        es: "'{id}' es un paquete deb y este sistema no tiene apt (o no tiene pkexec ni sudo); quítalo a mano.",
        gl: "'{id}' é un paquete deb e este sistema non ten apt (ou non ten pkexec nin sudo); quítao a man.",
        en: "'{id}' is a deb package and this system has no apt (or no pkexec or sudo); remove it by hand.",
    }
    ConfirmNsis = "confirmNsis" {
        es: "¿Ejecutar el instalador {name} tal cual, en silencio? Windows puede pedir permisos de administrador. (sha256: {sha256}, {size} bytes)",
        gl: "Executar o instalador {name} tal cal, en silencio? Windows pode pedir permisos de administrador. (sha256: {sha256}, {size} bytes)",
        en: "Run the installer {name} as it is, silently? Windows may ask for administrator rights. (sha256: {sha256}, {size} bytes)",
    }
    NsisNotInstalled = "nsisNotInstalled" {
        es: "No se ejecutó el instalador.",
        gl: "Non se executou o instalador.",
        en: "The installer was not run.",
    }
    NsisFailed = "nsisFailed" {
        es: "El instalador terminó con código {code}; no se registra como instalado. Instrucciones:",
        gl: "O instalador rematou co código {code}; non se rexistra como instalado. Instrucións:",
        en: "The installer ended with code {code}; not registered as installed. Instructions:",
    }
    NsisChanged = "nsisChanged" {
        es: "El instalador descargado de {id} cambió mientras se esperaba; no se ejecutó nada.",
        gl: "O instalador descargado de {id} cambiou mentres se agardaba; non se executou nada.",
        en: "The downloaded installer of {id} changed while waiting; nothing was run.",
    }
    NsisNotRegistered = "nsisNotRegistered" {
        es: "El instalador de '{id}' se ejecutó pero no se pudo registrar ({reason}); quítalo desde los ajustes de Windows si no lo quieres.",
        gl: "O instalador de '{id}' executouse pero non se puido rexistrar ({reason}); quítao desde os axustes de Windows se non o queres.",
        en: "The installer of '{id}' ran but it could not be registered ({reason}); remove it from Windows settings if you do not want it.",
    }
    NsisDone = "nsisDone" {
        es: "Instalado '{id}' {version}.",
        gl: "Instalado '{id}' {version}.",
        en: "Installed '{id}' {version}.",
    }
    ConfirmRemoveNsis = "confirmRemoveNsis" {
        es: "¿Ejecutar el desinstalador de '{id}' en silencio? Windows puede pedir permisos de administrador.",
        gl: "Executar o desinstalador de '{id}' en silencio? Windows pode pedir permisos de administrador.",
        en: "Run the uninstaller of '{id}' silently? Windows may ask for administrator rights.",
    }
    ConfirmForgetNsis = "confirmForgetNsis" {
        es: "Windows no tiene ninguna clave de desinstalación '{id}': parece que ya se desinstaló. ¿Olvidar que está instalado? No se ejecuta nada; si sigue ahí, quítalo desde los ajustes de Windows.",
        gl: "Windows non ten ningunha clave de desinstalación '{id}': parece que xa se desinstalou. Esquecer que está instalado? Non se executa nada; se segue aí, quítao desde os axustes de Windows.",
        en: "Windows has no uninstall key '{id}': it looks already uninstalled. Forget that it is installed? Nothing is run; if it is still there, remove it from Windows settings.",
    }
    CannotRemoveNsis = "cannotRemoveNsis" {
        es: "'{id}' no tiene un desinstalador que gvmarket pueda ejecutar (la clave '{id}' del registro de Windows no se pudo leer o su orden no vale); quítalo desde los ajustes de Windows.",
        gl: "'{id}' non ten un desinstalador que gvmarket poida executar (a clave '{id}' do rexistro de Windows non se puido ler ou a súa orde non vale); quítao desde os axustes de Windows.",
        en: "'{id}' has no uninstaller that gvmarket can run (the key '{id}' of the Windows registry could not be read or its command is not valid); remove it from Windows settings.",
    }
    RegistryChanged = "registryChanged" {
        es: "El registro de '{id}' cambió mientras tanto; no se instaló ni se quitó nada.",
        gl: "O rexistro de '{id}' cambiou mentres tanto; non se instalou nin se quitou nada.",
        en: "The registry entry of '{id}' changed meanwhile; nothing was installed or removed.",
    }
    RemovedNotUnregistered = "removedNotUnregistered" {
        es: "'{id}' se desinstaló, pero no se pudo quitar su entrada del registro: {reason}",
        gl: "'{id}' desinstalouse, pero non se puido quitar a súa entrada do rexistro: {reason}",
        en: "'{id}' was uninstalled, but its entry could not be removed from the registry: {reason}",
    }
    Leftovers = "leftovers" {
        es: "'{id}' quedó instalado, pero no se pudo borrar lo que sobra de la versión anterior: {reason}",
        gl: "'{id}' quedou instalado, pero non se puido borrar o que sobra da versión anterior: {reason}",
        en: "'{id}' is installed, but what is left of the previous version could not be deleted: {reason}",
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, Value};

    use super::*;
    use crate::registro::casos::{correr, listas, texto};

    const CASOS: &str = include_str!("../../../fixtures/client/messages.json");
    const IDIOMAS: [(&str, Idioma); 3] =
        [("es", Idioma::Es), ("gl", Idioma::Gl), ("en", Idioma::En)];

    fn codigo(idioma: Idioma) -> &'static str {
        IDIOMAS
            .iter()
            .find(|(_, i)| *i == idioma)
            .expect("idioma")
            .0
    }

    #[test]
    fn los_tres_diccionarios_son_los_de_ts() {
        let todo: Value = serde_json::from_str(CASOS).unwrap();
        for (nombre, idioma) in IDIOMAS {
            let nuestro: Map<String, Value> = Clave::TODAS
                .iter()
                .map(|c| (c.como_texto().into(), c.plantilla(idioma).into()))
                .collect();
            assert_eq!(
                todo["dictionaries"][nombre],
                Value::Object(nuestro),
                "{nombre}"
            );
        }
    }

    #[test]
    fn casos_compartidos() {
        listas(CASOS, &["dictionaries", "pickLanguage", "message"]);
        correr(CASOS, "pickLanguage", |v| {
            let entorno = serde_json::from_value(v.clone()).expect("fixtures: env");
            Ok(codigo(elegir_idioma(&entorno)).into())
        });
        correr(CASOS, "message", |v| {
            let idioma = IDIOMAS
                .iter()
                .find(|(n, _)| *n == texto(&v["language"]))
                .expect("idioma")
                .1;
            let clave = Clave::TODAS
                .iter()
                .find(|c| c.como_texto() == texto(&v["key"]))
                .expect("fixtures: clave");
            let valores: Vec<(&str, String)> = v["values"]
                .as_object()
                .expect("fixtures: values")
                .iter()
                .map(|(n, v)| {
                    let v = v
                        .as_str()
                        .map(String::from)
                        .unwrap_or_else(|| v.to_string());
                    (n.as_str(), v)
                })
                .collect();
            let valores: Vec<(&str, &str)> =
                valores.iter().map(|(n, v)| (*n, v.as_str())).collect();
            Ok(mensaje(idioma, *clave, &valores).into())
        });
    }

    #[test]
    fn una_llave_suelta_se_queda() {
        assert_eq!(rellenar("{ {} {a b} {x", &[("a", "1")]), "{ {} {a b} {x");
    }
}
