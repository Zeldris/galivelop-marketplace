//! Núcleo de la app de escritorio de Galivelop Marketplace: lógica sin interfaz, que se prueba sola con `cargo test`.

mod aleatorio;
pub mod archivo_registro;
pub mod carga;
pub mod catalogo;
pub mod descarga;
pub mod escritorio;
pub mod https;
mod json;
pub mod mensajes;
pub mod registro;
pub mod rutas;

/// El nombre del `.desktop` de la entrada de menú y el `app_id` de la ventana.
pub const APP_ID: &str = "galivelop-marketplace";

/// El nombre del producto, el que lleva la ventana.
pub const PRODUCTO: &str = "Galivelop Marketplace";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_app_id_es_el_nombre_del_binario() {
        assert_eq!(APP_ID, "galivelop-marketplace");
        assert_eq!(PRODUCTO, "Galivelop Marketplace");
    }
}
