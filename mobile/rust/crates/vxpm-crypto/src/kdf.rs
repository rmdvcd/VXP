// RUST-04, BKP-03, SEC-02, SEC-07
//! Derivación de claves con `Argon2id` (v0x13) imponiendo parámetros mínimos seguros.

use std::fmt;

use argon2::{Algorithm, Argon2, Params, Version};
use vxpm_core::{AppResult, VXPMError};
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::aead::{ClaveAead, LONGITUD_CLAVE_AEAD};
use crate::llenar_aleatorio;

/// Memoria mínima aceptada en KiB (19 MiB, umbral mínimo OWASP para Argon2id t=2).
pub const MEMORIA_KIB_MIN: u32 = 19_456;

/// Memoria por defecto para nuevos respaldos en KiB (64 MiB).
pub const MEMORIA_KIB_POR_DEFECTO: u32 = 65_536;

/// Iteraciones mínimas aceptadas.
pub const ITERACIONES_MIN: u32 = 2;

/// Iteraciones por defecto.
pub const ITERACIONES_POR_DEFECTO: u32 = 3;

/// Paralelismo mínimo aceptado.
pub const PARALELISMO_MIN: u32 = 1;

/// Paralelismo máximo aceptado para evitar agotamiento de recursos al importar respaldos ajenos.
pub const PARALELISMO_MAX: u32 = 8;

/// Memoria máxima aceptada en KiB (512 MiB) contra ataques `DoS` por cabecera manipulada.
pub const MEMORIA_KIB_MAX: u32 = 524_288;

/// Longitud mínima de la sal en bytes (128 bits).
pub const LONGITUD_SAL_MIN: usize = 16;

/// Longitud recomendada de la sal en bytes (128 bits).
pub const LONGITUD_SAL_POR_DEFECTO: usize = 16;

/// Parámetros validados de `Argon2id` (`BKP-03`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParametrosKdf {
    /// Coste de memoria en KiB.
    pub memoria_kib: u32,
    /// Número de iteraciones (`t_cost`).
    pub iteraciones: u32,
    /// Grado de paralelismo (`p_cost`).
    pub paralelismo: u32,
    /// Longitud de clave derivada en bytes.
    pub longitud_salida: usize,
}

impl ParametrosKdf {
    /// Parámetros recomendados para producción (64 MiB, 3 iteraciones, p=1, 32 B).
    #[must_use]
    pub const fn por_defecto() -> Self {
        Self {
            memoria_kib: MEMORIA_KIB_POR_DEFECTO,
            iteraciones: ITERACIONES_POR_DEFECTO,
            paralelismo: PARALELISMO_MIN,
            longitud_salida: LONGITUD_CLAVE_AEAD,
        }
    }

    /// Parámetros mínimos aceptados al importar un respaldo (19 MiB, 2 iteraciones, p=1, 32 B).
    #[must_use]
    pub const fn minimo_seguro() -> Self {
        Self {
            memoria_kib: MEMORIA_KIB_MIN,
            iteraciones: ITERACIONES_MIN,
            paralelismo: PARALELISMO_MIN,
            longitud_salida: LONGITUD_CLAVE_AEAD,
        }
    }

    /// Construye y valida parámetros rechazando configuraciones débiles o abusivas.
    pub fn nuevo(
        memoria_kib: u32,
        iteraciones: u32,
        paralelismo: u32,
        longitud_salida: usize,
    ) -> AppResult<Self> {
        if memoria_kib < MEMORIA_KIB_MIN {
            return Err(VXPMError::CriptoKdfDebil {
                detalle: format!("memoria {memoria_kib} KiB < mínimo {MEMORIA_KIB_MIN} KiB"),
            });
        }
        if memoria_kib > MEMORIA_KIB_MAX {
            return Err(VXPMError::CriptoKdfDebil {
                detalle: format!("memoria {memoria_kib} KiB excede límite {MEMORIA_KIB_MAX} KiB"),
            });
        }
        if iteraciones < ITERACIONES_MIN {
            return Err(VXPMError::CriptoKdfDebil {
                detalle: format!("iteraciones {iteraciones} < mínimo {ITERACIONES_MIN}"),
            });
        }
        if !(PARALELISMO_MIN..=PARALELISMO_MAX).contains(&paralelismo) {
            return Err(VXPMError::CriptoKdfDebil {
                detalle: format!("paralelismo {paralelismo} fuera de rango"),
            });
        }
        if longitud_salida < LONGITUD_CLAVE_AEAD {
            return Err(VXPMError::CriptoKdfDebil {
                detalle: format!("salida {longitud_salida} B < mínimo {LONGITUD_CLAVE_AEAD} B"),
            });
        }
        Ok(Self {
            memoria_kib,
            iteraciones,
            paralelismo,
            longitud_salida,
        })
    }
}

impl Default for ParametrosKdf {
    fn default() -> Self {
        Self::por_defecto()
    }
}

/// Sal criptográfica validada (mínimo 16 bytes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SalKdf(Vec<u8>);

impl SalKdf {
    /// Genera una sal aleatoria de 16 bytes.
    pub fn generar() -> AppResult<Self> {
        let mut bytes = vec![0u8; LONGITUD_SAL_POR_DEFECTO];
        llenar_aleatorio(&mut bytes)?;
        Ok(Self(bytes))
    }

    /// Construye una sal validando longitud mínima de 16 bytes.
    pub fn desde_slice(bytes: &[u8]) -> AppResult<Self> {
        if bytes.len() < LONGITUD_SAL_MIN {
            return Err(VXPMError::CriptoLongitudInvalida {
                elemento: "sal KDF".to_owned(),
            });
        }
        Ok(Self(bytes.to_vec()))
    }

    /// Devuelve los bytes de la sal.
    #[must_use]
    pub fn como_bytes(&self) -> &[u8] {
        &self.0
    }
}

/// Material de clave derivado por `Argon2id`, borrado de memoria al destruirse.
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct ClaveDerivada(Vec<u8>);

impl ClaveDerivada {
    /// Convierte una clave derivada de 32 bytes en [`ClaveAead`].
    pub fn a_clave_aead(&self) -> AppResult<ClaveAead> {
        ClaveAead::desde_slice(&self.0)
    }

    /// Longitud en bytes.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Devuelve `true` si la clave está vacía.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Compara dos claves derivadas en tiempo constante.
    #[must_use]
    pub fn igual_tiempo_constante(&self, otra: &Self) -> bool {
        bool::from(self.0.ct_eq(&otra.0))
    }

    /// Compara contra bytes esperados en tiempo constante (vectores golden).
    #[must_use]
    pub fn coincide_con(&self, esperado: &[u8]) -> bool {
        bool::from(self.0.ct_eq(esperado))
    }
}

impl fmt::Debug for ClaveDerivada {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ClaveDerivada([REDACTADO])")
    }
}

/// Fachada de derivación de claves (`RUST-04`: `Kdf::derive`).
pub struct Kdf;

impl Kdf {
    /// Deriva una clave con `Argon2id` v0x13 validando que `parametros` cumplan mínimos OWASP.
    pub fn derive(
        contrasena: &[u8],
        sal: &SalKdf,
        parametros: ParametrosKdf,
    ) -> AppResult<ClaveDerivada> {
        // Revalida por si la estructura provino de deserialización externa.
        let validados = ParametrosKdf::nuevo(
            parametros.memoria_kib,
            parametros.iteraciones,
            parametros.paralelismo,
            parametros.longitud_salida,
        )?;
        let params = Params::new(
            validados.memoria_kib,
            validados.iteraciones,
            validados.paralelismo,
            Some(validados.longitud_salida),
        )
        .map_err(|_| VXPMError::CriptoKdfDebil {
            detalle: "parámetros Argon2id rechazados".to_owned(),
        })?;
        let motor = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
        let mut salida = vec![0u8; validados.longitud_salida];
        motor
            .hash_password_into(contrasena, sal.como_bytes(), &mut salida)
            .map_err(|_| VXPMError::CriptoCifrado)?;
        Ok(ClaveDerivada(salida))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn rechaza_parametros_debiles_y_sal_corta() {
        assert!(matches!(
            ParametrosKdf::nuevo(1024, 3, 1, 32),
            Err(VXPMError::CriptoKdfDebil { .. })
        ));
        assert!(matches!(
            ParametrosKdf::nuevo(MEMORIA_KIB_MIN, 1, 1, 32),
            Err(VXPMError::CriptoKdfDebil { .. })
        ));
        assert!(matches!(
            ParametrosKdf::nuevo(MEMORIA_KIB_MIN, 2, 0, 32),
            Err(VXPMError::CriptoKdfDebil { .. })
        ));
        assert!(matches!(
            ParametrosKdf::nuevo(MEMORIA_KIB_MIN, 2, 1, 16),
            Err(VXPMError::CriptoKdfDebil { .. })
        ));
        assert!(matches!(
            SalKdf::desde_slice(b"sal-corta"),
            Err(VXPMError::CriptoLongitudInvalida { .. })
        ));
    }

    #[test]
    fn derivacion_determinista_con_minimo_seguro() {
        let sal = SalKdf::desde_slice(b"0123456789abcdef").unwrap();
        let params = ParametrosKdf::minimo_seguro();
        let k1 = Kdf::derive(b"mi-clave-de-respaldo", &sal, params).unwrap();
        let k2 = Kdf::derive(b"mi-clave-de-respaldo", &sal, params).unwrap();
        let k3 = Kdf::derive(b"otra-clave", &sal, params).unwrap();

        assert_eq!(k1.len(), 32);
        assert!(k1.igual_tiempo_constante(&k2));
        assert!(!k1.igual_tiempo_constante(&k3));
        assert!(k1.a_clave_aead().is_ok());
        assert_eq!(format!("{k1:?}"), "ClaveDerivada([REDACTADO])");
    }
}
