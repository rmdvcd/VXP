// DB-20, SEC-01, SEC-07, REG-04
//! Gestión en memoria de la clave simétrica `AES-256` (32 bytes) para `SQLCipher`.
//!
//! La clave se limpia de memoria al destruirse (`ZeroizeOnDrop`) y se redacta en `Debug`.
//! Nunca se registra en logs ni se escribe en texto plano; las plataformas la suministran
//! desde Keystore (Android), Keychain (iOS) o DPAPI/Keyring (Desktop) mediante
//! [`ProveedorClaveBd`].

use std::fmt;

use vxpm_core::{AppResult, Hex, VXPMError};
use vxpm_crypto::llenar_aleatorio;
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

/// Longitud obligatoria de la clave `SQLCipher` en bytes (`256 bits`, `DB-20`).
pub const LONGITUD_CLAVE_BD: usize = 32;

/// Clave cruda de 32 bytes para abrir la base `SQLCipher` (`AES-256`).
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct ClaveBaseDatos([u8; LONGITUD_CLAVE_BD]);

impl ClaveBaseDatos {
    /// Genera una nueva clave aleatoria de 32 bytes con el CSPRNG del sistema operativo.
    pub fn generar() -> AppResult<Self> {
        let mut bytes = [0u8; LONGITUD_CLAVE_BD];
        llenar_aleatorio(&mut bytes)?;
        Ok(Self(bytes))
    }

    /// Construye la clave desde 32 bytes exactos (p. ej. recuperados de Keystore/Keychain).
    #[must_use]
    pub const fn desde_bytes(bytes: [u8; LONGITUD_CLAVE_BD]) -> Self {
        Self(bytes)
    }

    /// Devuelve los 32 bytes crudos para derivar claves de cifrado del volcado local.
    #[must_use]
    pub(crate) const fn como_bytes(&self) -> &[u8; LONGITUD_CLAVE_BD] {
        &self.0
    }

    /// Construye la clave desde una porción exigiendo exactamente 32 bytes.
    pub fn desde_slice(bytes: &[u8]) -> AppResult<Self> {
        let arreglo: [u8; LONGITUD_CLAVE_BD] =
            bytes
                .try_into()
                .map_err(|_| VXPMError::CriptoLongitudInvalida {
                    elemento: "clave SQLCipher".to_owned(),
                })?;
        Ok(Self(arreglo))
    }

    /// Devuelve la clave como literal hexadecimal crudo `x'<64-hex>'` dentro de [`Zeroizing`].
    ///
    /// El formato `x'...'` instruye a `SQLCipher` a usar los 32 bytes directamente como clave
    /// `AES-256` sin derivación PBKDF2 débil ni riesgo de inyección SQL (solo dígitos hex).
    pub(crate) fn literal_pragma(&self) -> Zeroizing<String> {
        let hex = Zeroizing::new(Hex::codificar(&self.0));
        Zeroizing::new(format!("x'{}'", hex.as_str()))
    }
}

impl fmt::Debug for ClaveBaseDatos {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ClaveBaseDatos([REDACTADO])")
    }
}

/// Contrato de plataforma para obtener o crear la clave de BD (`DB-20`, `SEC-01`).
///
/// Las implementaciones nativas (Android Keystore e iOS Keychain) viven en los
/// adaptadores de plataforma (`FAS-07..09`).
pub trait ProveedorClaveBd: Send + Sync {
    /// Recupera la clave existente o genera y resguarda una nueva de 32 bytes.
    fn obtener_o_crear_clave(&self) -> AppResult<ClaveBaseDatos>;
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn clave_redactada_y_longitud_verificada() {
        let clave = ClaveBaseDatos::generar().unwrap();
        assert_eq!(format!("{clave:?}"), "ClaveBaseDatos([REDACTADO])");
        let literal = clave.literal_pragma();
        assert!(literal.starts_with("x'"));
        assert!(literal.ends_with('\''));
        assert_eq!(literal.len(), 67);

        assert!(ClaveBaseDatos::desde_slice(&[1u8; 16]).is_err());
        assert!(ClaveBaseDatos::desde_slice(&[7u8; 32]).is_ok());
    }
}
