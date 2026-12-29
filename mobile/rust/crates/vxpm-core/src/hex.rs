// RUST-01
//! Codificación y decodificación hexadecimal estricta sin dependencias externas.

use crate::error::{AppResult, VXPMError};

const ALFABETO_HEX: &[u8; 16] = b"0123456789abcdef";

/// Utilidad de conversión hexadecimal en minúsculas.
pub struct Hex;

impl Hex {
    /// Codifica bytes en hexadecimal en minúsculas (`0-9a-f`).
    #[must_use]
    pub fn codificar(bytes: &[u8]) -> String {
        let mut salida = String::with_capacity(bytes.len() * 2);
        for &byte in bytes {
            salida.push(char::from(ALFABETO_HEX[usize::from(byte >> 4)]));
            salida.push(char::from(ALFABETO_HEX[usize::from(byte & 0x0f)]));
        }
        salida
    }

    /// Decodifica una cadena hexadecimal (acepta mayúsculas y minúsculas).
    ///
    /// # Errores
    /// Devuelve [`VXPMError::HexInvalido`] si la longitud es impar o contiene
    /// caracteres fuera de `[0-9a-fA-F]`.
    pub fn decodificar(texto: &str) -> AppResult<Vec<u8>> {
        let bytes = texto.as_bytes();
        if !bytes.len().is_multiple_of(2) {
            return Err(VXPMError::HexInvalido);
        }
        let mut salida = Vec::with_capacity(bytes.len() / 2);
        for &[hi, lo] in bytes.as_chunks::<2>().0 {
            let alto = valor_nibble(hi)?;
            let bajo = valor_nibble(lo)?;
            salida.push((alto << 4) | bajo);
        }
        Ok(salida)
    }

    /// Decodifica exactamente `N` bytes desde hexadecimal.
    pub fn decodificar_fijo<const N: usize>(texto: &str) -> AppResult<[u8; N]> {
        let vec = Self::decodificar(texto)?;
        vec.try_into().map_err(|_| VXPMError::HexInvalido)
    }
}

const fn valor_nibble(byte: u8) -> AppResult<u8> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(VXPMError::HexInvalido),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_y_errores() {
        let orig = [0x00u8, 0x0f, 0xa5, 0xff];
        let hex = Hex::codificar(&orig);
        assert_eq!(hex, "000fa5ff");
        assert_eq!(Hex::decodificar("000FA5FF"), Ok(orig.to_vec()));
        assert_eq!(Hex::decodificar_fijo::<4>(&hex), Ok(orig));
        assert_eq!(Hex::decodificar("abc"), Err(VXPMError::HexInvalido));
        assert_eq!(Hex::decodificar("zz"), Err(VXPMError::HexInvalido));
        assert_eq!(
            Hex::decodificar_fijo::<2>("000fa5ff"),
            Err(VXPMError::HexInvalido)
        );
    }
}
