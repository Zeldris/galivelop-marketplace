//! Instalar y quitar un paquete deb con `pkexec apt-get`.

use super::{Contexto, Corte, Instalado, Pedido};
use crate::registro::Entrada;
use crate::rutas::Rutas;

/// Instala el deb de `pedido.archivo` y lo registra. Lo llama `ordenes` con la descarga ya comprobada y sin el lock.
pub(super) fn instalar(
    _ctx: &Contexto,
    _rutas: &Rutas,
    pedido: &Pedido,
) -> Result<Instalado, Corte> {
    Err(format!(
        "{}: installing a deb is not available yet",
        pedido.activo.name
    )
    .into())
}

/// Quita el paquete de `entrada` y la borra del registro. Se llama sin el lock.
pub(super) fn quitar(_ctx: &Contexto, _rutas: &Rutas, entrada: &Entrada) -> Result<(), Corte> {
    Err(format!("'{}': removing a deb is not available yet", entrada.id).into())
}
