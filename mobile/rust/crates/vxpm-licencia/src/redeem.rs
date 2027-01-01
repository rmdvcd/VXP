// LIC-10, ARQ-05, RUST-05
//! Contrato opcional de canje en línea (`RedeemContract` / `RedeemClient`).
//!
//! `VXPM` es *offline-first* (`ARQ-05`): si no hay conexión, el cliente devuelve
//! [`ResultadoCanje::SinConexion`] y la activación por código pegado / QR / enlace funciona
//! completamente sin red (`LIC-10`, `LIC-15`).

use serde::{Deserialize, Serialize};
use vxpm_core::AppResult;

use crate::dispositivo::DeviceId;

/// Solicitud de canje en línea opcional (`LIC-10`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeticionCanje {
    /// Código corto de cupón o referencia de pago.
    pub referencia: String,
    /// Dispositivo solicitante.
    pub device_id: DeviceId,
    /// Versión del cliente.
    pub version_app: String,
}

/// Respuesta del contrato de canje (`LIC-10`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResultadoCanje {
    /// El servidor devolvió un código firmado (`GL1....` o `GLS1-...`) que igual debe
    /// verificarse localmente en Rust con `TrustDirectory` (`SEC-03`).
    CodigoEmitido {
        /// Código de licencia firmado por el emisor externo.
        codigo_gl: String,
    },
    /// Solicitud recibida pero pendiente de aprobación manual del dueño.
    PendienteAprobacion {
        /// Mensaje legible en español (Cuba).
        mensaje: String,
    },
    /// No hay red disponible; el usuario puede pegar su código *offline*.
    SinConexion,
    /// Referencia inválida o ya canjeada.
    Rechazado {
        /// Motivo legible en español (Cuba).
        motivo: String,
    },
}

/// Contrato estable de canje opcional (`LIC-10`).
pub trait RedeemContract: Send + Sync {
    /// Intenta canjear una referencia cuando hay red disponible.
    fn canjear(&self, peticion: &PeticionCanje) -> AppResult<ResultadoCanje>;
}

/// Cliente por defecto *offline-first* (no realiza llamadas de red).
#[derive(Debug, Default, Clone, Copy)]
pub struct RedeemClientOffline;

impl RedeemContract for RedeemClientOffline {
    fn canjear(&self, _peticion: &PeticionCanje) -> AppResult<ResultadoCanje> {
        Ok(ResultadoCanje::SinConexion)
    }
}

/// Wrapper ergonómico para inyectar cualquier implementación de [`RedeemContract`].
pub struct RedeemClient<C: RedeemContract> {
    contrato: C,
}

impl<C: RedeemContract> RedeemClient<C> {
    /// Crea un cliente respaldado por `contrato`.
    #[must_use]
    pub const fn nuevo(contrato: C) -> Self {
        Self { contrato }
    }

    /// Ejecuta un canje opcional.
    pub fn canjear(&self, peticion: &PeticionCanje) -> AppResult<ResultadoCanje> {
        self.contrato.canjear(peticion)
    }
}
