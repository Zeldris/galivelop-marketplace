//! La ventana de verdad se abre y se pinta. Abre una ventana: solo corre con `GVMK_VENTANA=1`, mejor sobre un
//! compositor sin pantalla (el CI no tiene).

use std::thread;
use std::time::Duration;

fn main() {
    if std::env::var_os("GVMK_VENTANA").is_none() {
        println!("omitido: la ventana de verdad solo se abre con GVMK_VENTANA=1");
        return;
    }
    // Sin marca de «pintada» todavía (llega con la UI): basta con que la ventana viva unos segundos.
    thread::spawn(|| {
        thread::sleep(Duration::from_secs(5));
        println!("ok: la ventana sigue abierta tras 5 s");
        std::process::exit(0);
    });
    freya::prelude::launch(gvmk::lanzamiento());
    eprintln!("FALLO: la ventana se cerró sola");
    std::process::exit(1);
}
