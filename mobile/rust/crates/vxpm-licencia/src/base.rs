// LIC-06, RUST-05
//! Codificadores estrictos `Base64url` y `Base32` (RFC 4648 sin relleno) en Rust puro.
//!
//! Sin dependencias externas ni `unsafe`; rechazan bits sobrantes no nulos para impedir
//! representaciones maleables de códigos de licencia.

use vxpm_core::{AppResult, VXPMError};

const ALFABETO_B64U: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
const ALFABETO_B32: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// Codifica `datos` en `Base64url` sin relleno (`=`).
#[must_use]
pub fn codificar_b64u(datos: &[u8]) -> String {
    let mut salida = String::with_capacity((datos.len() * 4).div_ceil(3));
    let (bloques, resto) = datos.as_chunks::<3>();
    for &[b0, b1, b2] in bloques {
        let n = (u32::from(b0) << 16) | (u32::from(b1) << 8) | u32::from(b2);
        salida.push(char::from(ALFABETO_B64U[((n >> 18) & 0x3F) as usize]));
        salida.push(char::from(ALFABETO_B64U[((n >> 12) & 0x3F) as usize]));
        salida.push(char::from(ALFABETO_B64U[((n >> 6) & 0x3F) as usize]));
        salida.push(char::from(ALFABETO_B64U[(n & 0x3F) as usize]));
    }
    match resto {
        [b0] => {
            let n = u32::from(*b0) << 16;
            salida.push(char::from(ALFABETO_B64U[((n >> 18) & 0x3F) as usize]));
            salida.push(char::from(ALFABETO_B64U[((n >> 12) & 0x3F) as usize]));
        }
        [b0, b1] => {
            let n = (u32::from(*b0) << 16) | (u32::from(*b1) << 8);
            salida.push(char::from(ALFABETO_B64U[((n >> 18) & 0x3F) as usize]));
            salida.push(char::from(ALFABETO_B64U[((n >> 12) & 0x3F) as usize]));
            salida.push(char::from(ALFABETO_B64U[((n >> 6) & 0x3F) as usize]));
        }
        _ => {}
    }
    salida
}

/// Decodifica `Base64url` estricto sin relleno ni espacios.
pub fn decodificar_b64u(texto: &str) -> AppResult<Vec<u8>> {
    let bytes = texto.as_bytes();
    if bytes.len() % 4 == 1 {
        return Err(VXPMError::LicenciaFormatoInvalido);
    }
    let mut salida = Vec::with_capacity((bytes.len() * 3) / 4);
    let (bloques, resto) = bytes.as_chunks::<4>();
    for &[c0, c1, c2, c3] in bloques {
        let v0 = valor_b64u(c0)?;
        let v1 = valor_b64u(c1)?;
        let v2 = valor_b64u(c2)?;
        let v3 = valor_b64u(c3)?;
        let n =
            (u32::from(v0) << 18) | (u32::from(v1) << 12) | (u32::from(v2) << 6) | u32::from(v3);
        salida.push(((n >> 16) & 0xFF) as u8);
        salida.push(((n >> 8) & 0xFF) as u8);
        salida.push((n & 0xFF) as u8);
    }
    match resto {
        [] => {}
        [c0, c1] => {
            let v0 = valor_b64u(*c0)?;
            let v1 = valor_b64u(*c1)?;
            if (v1 & 0x0F) != 0 {
                return Err(VXPMError::LicenciaFormatoInvalido);
            }
            salida.push((v0 << 2) | (v1 >> 4));
        }
        [c0, c1, c2] => {
            let v0 = valor_b64u(*c0)?;
            let v1 = valor_b64u(*c1)?;
            let v2 = valor_b64u(*c2)?;
            if (v2 & 0x03) != 0 {
                return Err(VXPMError::LicenciaFormatoInvalido);
            }
            let n = (u32::from(v0) << 10) | (u32::from(v1) << 4) | (u32::from(v2) >> 2);
            salida.push(((n >> 8) & 0xFF) as u8);
            salida.push((n & 0xFF) as u8);
        }
        _ => return Err(VXPMError::LicenciaFormatoInvalido),
    }
    Ok(salida)
}

const fn valor_b64u(c: u8) -> AppResult<u8> {
    match c {
        b'A'..=b'Z' => Ok(c - b'A'),
        b'a'..=b'z' => Ok(c - b'a' + 26),
        b'0'..=b'9' => Ok(c - b'0' + 52),
        b'-' => Ok(62),
        b'_' => Ok(63),
        _ => Err(VXPMError::LicenciaFormatoInvalido),
    }
}

/// Codifica `datos` en `Base32` RFC 4648 en mayúsculas sin relleno.
#[must_use]
pub fn codificar_b32(datos: &[u8]) -> String {
    let mut salida = String::with_capacity((datos.len() * 8).div_ceil(5));
    let mut acumulador: u32 = 0;
    let mut bits: u32 = 0;
    for &byte in datos {
        acumulador = (acumulador << 8) | u32::from(byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            let idx = ((acumulador >> bits) & 0x1F) as usize;
            salida.push(char::from(ALFABETO_B32[idx]));
        }
    }
    if bits > 0 {
        let idx = ((acumulador << (5 - bits)) & 0x1F) as usize;
        salida.push(char::from(ALFABETO_B32[idx]));
    }
    salida
}

/// Decodifica `Base32` RFC 4648 (insensible a mayúsculas, ignora guiones `-`).
pub fn decodificar_b32(texto: &str) -> AppResult<Vec<u8>> {
    let mut salida = Vec::with_capacity((texto.len() * 5) / 8);
    let mut acumulador: u32 = 0;
    let mut bits: u32 = 0;
    let mut digitos: usize = 0;
    for byte in texto.bytes() {
        if byte == b'-' {
            continue;
        }
        let val = match byte.to_ascii_uppercase() {
            b'A'..=b'Z' => byte.to_ascii_uppercase() - b'A',
            b'2'..=b'7' => byte - b'2' + 26,
            _ => return Err(VXPMError::LicenciaFormatoInvalido),
        };
        acumulador = (acumulador << 5) | u32::from(val);
        bits += 5;
        digitos += 1;
        if bits >= 8 {
            bits -= 8;
            salida.push(((acumulador >> bits) & 0xFF) as u8);
            acumulador &= (1u32 << bits) - 1;
        }
    }
    if matches!(digitos % 8, 1 | 3 | 6) {
        return Err(VXPMError::LicenciaFormatoInvalido);
    }
    if bits > 0 && acumulador != 0 {
        return Err(VXPMError::LicenciaFormatoInvalido);
    }
    Ok(salida)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_b64u_y_rechazo_no_canonico() {
        for caso in [
            b"".as_slice(),
            b"f",
            b"fo",
            b"foo",
            b"foob",
            b"fooba",
            b"foobar",
            &[0xFF, 0xFE, 0x00, 0x01, 0xAB],
        ] {
            let enc = codificar_b64u(caso);
            assert_eq!(decodificar_b64u(&enc).unwrap(), caso);
        }
        // Longitud inválida mod 4 == 1 y bit sobrante no nulo.
        assert!(decodificar_b64u("A").is_err());
        assert!(decodificar_b64u("AB").is_err());
        assert!(decodificar_b64u("AA=").is_err());
    }

    #[test]
    fn round_trip_b32_con_guiones() {
        let datos = b"VXPM-Cuba-2026";
        let enc = codificar_b32(datos);
        assert_eq!(decodificar_b32(&enc).unwrap(), datos);
        let con_guiones = format!("{}-{}", &enc[..4], &enc[4..]);
        assert_eq!(
            decodificar_b32(&con_guiones.to_ascii_lowercase()).unwrap(),
            datos
        );
        assert!(decodificar_b32("A").is_err());
        assert!(decodificar_b32("0189").is_err());
    }
}
