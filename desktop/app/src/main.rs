//! Binario `galivelop-marketplace`: abre la ventana de la biblioteca.
// Sin consola extra en Windows en release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use freya::prelude::launch;

fn main() {
    launch(gvmk::lanzamiento());
}
