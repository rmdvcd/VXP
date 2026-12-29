// RUST-04, SEC-02, SEC-06, SEC-07
//! Cifrado autenticado `XChaCha20-Poly1305` con AAD obligatorio.

use std::fmt;

use chacha20poly1305::aead::{Aead as _, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use vxpm_core::{AppResult, VXPMError};
use subtle::ConstantTimeEq;
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::llenar_aleatorio;

/// Longitud en bytes de una clave `XChaCha20-Poly1305` (256 bits).
pub const LONGITUD_CLAVE_AEAD: usize = 32;

/// Longitud en bytes de un *nonce* extendido `XChaCha20` (192 bits).
pub const LONGITUD_NONCE_AEAD: usize = 24;

/// Longitud en bytes de la etiqueta de autenticación `Poly1305` (128 bits).
pub const LONGITUD_TAG_AEAD: usize = 16;

/// Clave simétrica de 32 bytes limpiada de memoria al destruirse y redactada en `Debug`.
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct ClaveAead([u8; LONGITUD_CLAVE_AEAD]);

impl ClaveAead {
    /// Construye una clave desde un arreglo exacto de 32 bytes.
    #[must_use]
    pub const fn desde_bytes(bytes: [u8; LONGITUD_CLAVE_AEAD]) -> Self {
        Self(bytes)
    }

    /// Construye una clave validando que la porción tenga exactamente 32 bytes.
    pub fn desde_slice(bytes: &[u8]) -> AppResult<Self> {
        let arreglo: [u8; LONGITUD_CLAVE_AEAD] =
            bytes
                .try_into()
                .map_err(|_| VXPMError::CriptoLongitudInvalida {
                    elemento: "clave AEAD".to_owned(),
                })?;
        Ok(Self(arreglo))
    }

    /// Genera una clave aleatoria con la fuente CSPRNG del sistema.
    pub fn generar() -> AppResult<Self> {
        let mut bytes = [0u8; LONGITUD_CLAVE_AEAD];
        llenar_aleatorio(&mut bytes)?;
        Ok(Self(bytes))
    }

    /// Comparación en tiempo constante para tests y verificación sin canal lateral.
    #[must_use]
    pub fn igual_tiempo_constante(&self, otra: &Self) -> bool {
        bool::from(self.0.ct_eq(&otra.0))
    }

    pub(crate) const fn como_bytes(&self) -> &[u8; LONGITUD_CLAVE_AEAD] {
        &self.0
    }
}

impl fmt::Debug for ClaveAead {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ClaveAead([REDACTADO])")
    }
}

/// *Nonce* único de 24 bytes para `XChaCha20-Poly1305`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NonceAead([u8; LONGITUD_NONCE_AEAD]);

impl NonceAead {
    /// Construye un *nonce* desde un arreglo exacto de 24 bytes.
    #[must_use]
    pub const fn desde_bytes(bytes: [u8; LONGITUD_NONCE_AEAD]) -> Self {
        Self(bytes)
    }

    /// Construye un *nonce* desde una porción validando longitud de 24 bytes.
    pub fn desde_slice(bytes: &[u8]) -> AppResult<Self> {
        let arreglo: [u8; LONGITUD_NONCE_AEAD] =
            bytes
                .try_into()
                .map_err(|_| VXPMError::CriptoLongitudInvalida {
                    elemento: "nonce AEAD".to_owned(),
                })?;
        Ok(Self(arreglo))
    }

    /// Genera un *nonce* aleatorio de 192 bits (seguro frente a colisiones por cumpleaños).
    pub fn generar() -> AppResult<Self> {
        let mut bytes = [0u8; LONGITUD_NONCE_AEAD];
        llenar_aleatorio(&mut bytes)?;
        Ok(Self(bytes))
    }

    /// Devuelve los 24 bytes del *nonce*.
    #[must_use]
    pub const fn como_bytes(&self) -> &[u8; LONGITUD_NONCE_AEAD] {
        &self.0
    }
}

/// Fachada AEAD (`RUST-04`: `Aead::seal` / `Aead::open`).
pub struct Aead;

impl Aead {
    /// Cifra `texto_plano` y autentica `aad` con `XChaCha20-Poly1305`.
    /// Devuelve `ciphertext || tag` (16 bytes de etiqueta al final).
    pub fn seal(
        clave: &ClaveAead,
        nonce: &NonceAead,
        texto_plano: &[u8],
        aad: &[u8],
    ) -> AppResult<Vec<u8>> {
        let cifrador = XChaCha20Poly1305::new(Key::from_slice(clave.como_bytes()));
        let xnonce = XNonce::from_slice(nonce.como_bytes());
        cifrador
            .encrypt(
                xnonce,
                Payload {
                    msg: texto_plano,
                    aad,
                },
            )
            .map_err(|_| VXPMError::CriptoCifrado)
    }

    /// Verifica `aad` y la etiqueta `Poly1305`, y descifra `texto_cifrado`.
    pub fn open(
        clave: &ClaveAead,
        nonce: &NonceAead,
        texto_cifrado: &[u8],
        aad: &[u8],
    ) -> AppResult<Vec<u8>> {
        if texto_cifrado.len() < LONGITUD_TAG_AEAD {
            return Err(VXPMError::CriptoDescifrado);
        }
        let cifrador = XChaCha20Poly1305::new(Key::from_slice(clave.como_bytes()));
        let xnonce = XNonce::from_slice(nonce.como_bytes());
        cifrador
            .decrypt(
                xnonce,
                Payload {
                    msg: texto_cifrado,
                    aad,
                },
            )
            .map_err(|_| VXPMError::CriptoDescifrado)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn seal_open_y_deteccion_de_alteracion() {
        let clave = ClaveAead::generar().unwrap();
        let otra_clave = ClaveAead::generar().unwrap();
        let nonce = NonceAead::generar().unwrap();
        let aad = b"cabecera-v1";
        let plano = b"venta 1250.50 CUP";

        let mut cifrado = Aead::seal(&clave, &nonce, plano, aad).unwrap();
        assert_eq!(Aead::open(&clave, &nonce, &cifrado, aad).unwrap(), plano);

        // Clave incorrecta.
        assert_eq!(
            Aead::open(&otra_clave, &nonce, &cifrado, aad),
            Err(VXPMError::CriptoDescifrado)
        );
        // AAD alterado.
        assert_eq!(
            Aead::open(&clave, &nonce, &cifrado, b"cabecera-v2"),
            Err(VXPMError::CriptoDescifrado)
        );
        // Nonce alterado.
        let mut nb = *nonce.como_bytes();
        nb[0] ^= 0x01;
        assert_eq!(
            Aead::open(&clave, &NonceAead::desde_bytes(nb), &cifrado, aad),
            Err(VXPMError::CriptoDescifrado)
        );
        // Ciphertext alterado (1 bit).
        cifrado[0] ^= 0x80;
        assert_eq!(
            Aead::open(&clave, &nonce, &cifrado, aad),
            Err(VXPMError::CriptoDescifrado)
        );
        // Debug redactado (SEC-07).
        assert_eq!(format!("{clave:?}"), "ClaveAead([REDACTADO])");
    }
}
