//! Los procesos que lanza el núcleo (`apt-get`, `pkexec`, `dpkg-deb`, PowerShell, los instaladores NSIS), detrás de un
//! trait con un doble en los tests: ninguna otra parte del núcleo arranca un proceso.

/// Por qué no arrancó un programa. Un programa que arranca y sale con un código distinto de cero no es un fallo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FalloArranque {
    /// Windows no lo arranca sin derechos de administrador (`ERROR_ELEVATION_REQUIRED`, 740).
    pub pide_elevacion: bool,
    pub motivo: String,
}

/// Siempre sin shell: `args` llega tal cual al programa.
pub trait Ejecutor: Send + Sync {
    /// Corre `programa` hasta que acaba y da su código de salida; uno terminado por una señal da 128 más su número, como
    /// en un shell: un 1 es siempre una respuesta del programa.
    fn ejecutar(&self, programa: &str, args: &[String]) -> Result<i32, FalloArranque>;
    /// Como `ejecutar`, y además da la salida estándar (UTF-8; lo que no lo es pasa a U+FFFD).
    fn capturar(&self, programa: &str, args: &[String]) -> Result<(i32, String), FalloArranque>;
    /// Si `programa`, un nombre que se busca en el `PATH` o una ruta absoluta, es un ejecutable.
    fn existe(&self, programa: &str) -> bool;
}

#[cfg(test)]
pub(crate) mod doble {
    use std::sync::Mutex;

    use super::*;

    type Responde = dyn Fn(&str, &[String]) -> Result<(i32, String), FalloArranque> + Send + Sync;

    /// Contesta con una función y apunta cada llamada (`[programa, args…]`), sin arrancar nada.
    pub struct EjecutorDoble {
        responde: Box<Responde>,
        en_path: Vec<&'static str>,
        pub llamadas: Mutex<Vec<Vec<String>>>,
    }

    impl EjecutorDoble {
        pub fn con(
            en_path: &[&'static str],
            responde: impl Fn(&str, &[String]) -> Result<(i32, String), FalloArranque>
            + Send
            + Sync
            + 'static,
        ) -> Self {
            Self {
                responde: Box::new(responde),
                en_path: en_path.to_vec(),
                llamadas: Mutex::default(),
            }
        }
    }

    impl Ejecutor for EjecutorDoble {
        fn ejecutar(&self, programa: &str, args: &[String]) -> Result<i32, FalloArranque> {
            self.capturar(programa, args).map(|(codigo, _)| codigo)
        }

        fn capturar(
            &self,
            programa: &str,
            args: &[String],
        ) -> Result<(i32, String), FalloArranque> {
            let mut llamada = vec![programa.to_owned()];
            llamada.extend_from_slice(args);
            self.llamadas.lock().unwrap().push(llamada);
            (self.responde)(programa, args)
        }

        fn existe(&self, nombre: &str) -> bool {
            self.en_path.contains(&nombre)
        }
    }

    #[test]
    fn el_doble_apunta_las_llamadas_y_contesta() {
        let doble = EjecutorDoble::con(&["apt-get"], |_, _| Ok((3, "sale".into())));
        assert_eq!(doble.ejecutar("a", &["b".into()]), Ok(3));
        assert_eq!(doble.capturar("c", &[]), Ok((3, "sale".into())));
        assert!(doble.existe("apt-get") && !doble.existe("pkexec"));
        assert_eq!(
            *doble.llamadas.lock().unwrap(),
            [vec!["a".to_owned(), "b".into()], vec!["c".into()]]
        );
    }
}
