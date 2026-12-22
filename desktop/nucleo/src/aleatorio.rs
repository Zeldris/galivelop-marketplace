//! Texto aleatorio para nombres de temporales y el token del lock.

/// `bytes` bytes del generador del sistema, en hexadecimal (`randomBytes(n).toString('hex')`).
#[allow(
    dead_code,
    reason = "lo usan archivo_registro y descarga, que llegan en el paso 3"
)]
pub(crate) fn hex_aleatorio(bytes: usize) -> Result<String, String> {
    let mut datos = vec![0u8; bytes];
    getrandom::fill(&mut datos).map_err(|e| format!("random: {e}"))?;
    Ok(datos.iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn da_dos_digitos_por_byte_y_no_se_repite() {
        let uno = hex_aleatorio(8).unwrap();
        assert_eq!(uno.len(), 16);
        assert!(uno.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_ne!(uno, hex_aleatorio(8).unwrap());
    }
}
