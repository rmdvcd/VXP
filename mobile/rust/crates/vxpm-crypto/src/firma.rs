// RUST-04, SEC-03, LIC-02, REG-07
//! Firma y verificación estricta `Ed25519`.
//!
//! Nota de seguridad (`LIC-01`, `LIC-02`, `REG-07`): la firma de licencias vive en un
//! repositorio separado fuera de la app. En `VXPM` esta primitiva se usa para
//! **verificar** licencias (solo clave pública) y para identidad efímera/emparejamiento de sync.

use std::fmt;

use ed25519_dalek::{Signature, Signer as _, SigningKey, VerifyingKey};
use vxpm_core::{AppResult, VXPMError};
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::llenar_aleatorio;

/// Longitud en bytes de las claves pública y semilla secreta `Ed25519`.
pub const LONGITUD_CLAVE_ED25519: usize = 32;

/// Longitud en bytes de una firma `Ed25519`.
pub const LONGITUD_FIRMA_ED25519: usize = 64;

/// Clave pública `Ed25519` de 32 bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClavePublicaEd25519([u8; LONGITUD_CLAVE_ED25519]);

impl ClavePublicaEd25519 {
    /// Construye y valida que los 32 bytes representen un punto válido de Curve25519.
    pub fn desde_bytes(bytes: [u8; LONGITUD_CLAVE_ED25519]) -> AppResult<Self> {
        let _ =
            VerifyingKey::from_bytes(&bytes).map_err(|_| VXPMError::CriptoFirmaInvalida)?;
        Ok(Self(bytes))
    }

    /// Construye y valida una clave pública desde una porción.
    pub fn desde_slice(bytes: &[u8]) -> AppResult<Self> {
        let arreglo: [u8; LONGITUD_CLAVE_ED25519] =
            bytes
                .try_into()
                .map_err(|_| VXPMError::CriptoLongitudInvalida {
                    elemento: "clave pública Ed25519".to_owned(),
                })?;
        Self::desde_bytes(arreglo)
    }

    /// Devuelve los 32 bytes canónicos de la clave pública.
    #[must_use]
    pub const fn como_bytes(&self) -> &[u8; LONGITUD_CLAVE_ED25519] {
        &self.0
    }
}

/// Semilla secreta `Ed25519` de 32 bytes (limpiada al destruirse y redactada en `Debug`).
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct ClaveSecretaEd25519([u8; LONGITUD_CLAVE_ED25519]);

impl ClaveSecretaEd25519 {
    /// Genera un par efímero/de dispositivo con el CSPRNG del sistema.
    pub fn generar() -> AppResult<Self> {
        let mut semilla = [0u8; LONGITUD_CLAVE_ED25519];
        llenar_aleatorio(&mut semilla)?;
        Ok(Self(semilla))
    }

    /// Construye desde 32 bytes exactos (p. ej. almacén seguro del dispositivo o vectores RFC 8032).
    #[must_use]
    pub const fn desde_bytes(bytes: [u8; LONGITUD_CLAVE_ED25519]) -> Self {
        Self(bytes)
    }

    /// Obtiene la clave pública correspondiente.
    #[must_use]
    pub fn clave_publica(&self) -> ClavePublicaEd25519 {
        let sk = SigningKey::from_bytes(&self.0);
        ClavePublicaEd25519(sk.verifying_key().to_bytes())
    }
}

impl fmt::Debug for ClaveSecretaEd25519 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ClaveSecretaEd25519([REDACTADO])")
    }
}

/// Firma `Ed25519` de 64 bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FirmaEd25519([u8; LONGITUD_FIRMA_ED25519]);

impl FirmaEd25519 {
    /// Construye una firma desde 64 bytes exactos.
    #[must_use]
    pub const fn desde_bytes(bytes: [u8; LONGITUD_FIRMA_ED25519]) -> Self {
        Self(bytes)
    }

    /// Construye una firma desde una porción validando longitud de 64 bytes.
    pub fn desde_slice(bytes: &[u8]) -> AppResult<Self> {
        let arreglo: [u8; LONGITUD_FIRMA_ED25519] =
            bytes
                .try_into()
                .map_err(|_| VXPMError::CriptoLongitudInvalida {
                    elemento: "firma Ed25519".to_owned(),
                })?;
        Ok(Self(arreglo))
    }

    /// Devuelve los 64 bytes de la firma.
    #[must_use]
    pub const fn como_bytes(&self) -> &[u8; LONGITUD_FIRMA_ED25519] {
        &self.0
    }
}

/// Fachada de firma y verificación (`RUST-04`: `Signer::sign` / `Signer::verify`).
pub struct Signer;

impl Signer {
    /// Firma `mensaje` con `Ed25519` determinista (RFC 8032).
    #[must_use]
    pub fn sign(clave_secreta: &ClaveSecretaEd25519, mensaje: &[u8]) -> FirmaEd25519 {
        let sk = SigningKey::from_bytes(&clave_secreta.0);
        let firma = sk.sign(mensaje);
        FirmaEd25519(firma.to_bytes())
    }

    /// Verifica `firma` sobre `mensaje` usando verificación **estricta** (`verify_strict`)
    /// para prevenir maleabilidad y puntos de subgrupo pequeño.
    pub fn verify(
        clave_publica: &ClavePublicaEd25519,
        mensaje: &[u8],
        firma: &FirmaEd25519,
    ) -> AppResult<()> {
        let vk = VerifyingKey::from_bytes(clave_publica.como_bytes())
            .map_err(|_| VXPMError::CriptoFirmaInvalida)?;
        let sig = Signature::from_bytes(firma.como_bytes());
        vk.verify_strict(mensaje, &sig)
            .map_err(|_| VXPMError::CriptoFirmaInvalida)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn firma_y_deteccion_de_alteracion() {
        let sk = ClaveSecretaEd25519::generar().unwrap();
        let pk = sk.clave_publica();
        let msg = b"emparejamiento-local-1";

        let firma = Signer::sign(&sk, msg);
        assert!(Signer::verify(&pk, msg, &firma).is_ok());

        // Mensaje alterado.
        assert_eq!(
            Signer::verify(&pk, b"emparejamiento-local-2", &firma),
            Err(VXPMError::CriptoFirmaInvalida)
        );
        // Firma alterada.
        let mut fb = *firma.como_bytes();
        fb[63] ^= 0x01;
        assert_eq!(
            Signer::verify(&pk, msg, &FirmaEd25519::desde_bytes(fb)),
            Err(VXPMError::CriptoFirmaInvalida)
        );
        // Debug redactado.
        assert_eq!(format!("{sk:?}"), "ClaveSecretaEd25519([REDACTADO])");
    }
}
