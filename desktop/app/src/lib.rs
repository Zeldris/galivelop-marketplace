//! La interfaz de la app de escritorio de Galivelop Marketplace en Freya, sobre el núcleo (`gvmk-nucleo`).

use freya::prelude::*;
use gvmk_nucleo::{APP_ID, PRODUCTO};

/// La pantalla provisional: el nombre del producto centrado.
pub fn app() -> Element {
    rect()
        .expanded()
        .center()
        .child(label().text(PRODUCTO).font_size(24.0))
        .into()
}

/// La ventana principal, con el icono de la aplicación.
pub fn ventana() -> WindowConfig {
    WindowConfig::new(app)
        .with_title(PRODUCTO)
        .with_size(960.0, 640.0)
        .with_app_id(APP_ID)
        // El de X11; Wayland no deja ponerlo.
        .with_icon(LaunchConfig::window_icon(include_bytes!(
            "../iconos/icon.png"
        )))
}

/// El arranque: la ventana principal.
pub fn lanzamiento() -> LaunchConfig {
    LaunchConfig::new().with_window(ventana())
}

#[cfg(test)]
mod tests {
    use freya_testing::prelude::*;

    #[test]
    fn la_pantalla_se_monta() {
        let mut runner = launch_test(super::app);
        runner.sync_and_update();
    }

    #[test]
    fn la_ventana_lleva_el_icono_y_el_nombre_de_su_entrada_de_menu() {
        // `WindowConfig` no deja leer sus campos: solo su `Debug`.
        let ventana = format!("{:?}", super::ventana());
        assert!(
            ventana.contains(r#"app_id: Some("galivelop-marketplace")"#),
            "{ventana}"
        );
        assert!(ventana.contains("icon: Some("), "sin icono de ventana");
    }
}
