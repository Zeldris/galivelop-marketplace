//! Instalar y quitar un programa de Windows con su instalador NSIS.

use super::{Contexto, Corte, Fallo, Instalado, Pedido};
use crate::registro::Entrada;
use crate::rutas::Rutas;

/// Corre el instalador de `pedido.archivo` y lo registra. Lo llama `ordenes` con la descarga ya comprobada y sin el
/// lock.
pub(super) fn instalar(
    _ctx: &Contexto,
    _rutas: &Rutas,
    pedido: &Pedido,
) -> Result<Instalado, Corte> {
    let motivo = format!(
        "{}: running an installer is not available yet",
        pedido.activo.name
    );
    Err(Fallo::from(motivo)
        .con_instrucciones(pedido.instrucciones)
        .into())
}

/// Corre el desinstalador de `entrada` y la borra del registro. Se llama sin el lock.
pub(super) fn quitar(_ctx: &Contexto, _rutas: &Rutas, entrada: &Entrada) -> Result<(), Corte> {
    Err(format!(
        "'{}': running an uninstaller is not available yet",
        entrada.id
    )
    .into())
}
