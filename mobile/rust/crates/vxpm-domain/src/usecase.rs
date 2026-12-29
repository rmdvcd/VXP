// RUST-02, DB-02
//! Contratos base de casos de uso y advertencias no bloqueantes de dominio.

use vxpm_core::{AppResult, Cup};
use serde::{Deserialize, Serialize};

/// Contrato genérico de caso de uso puro del dominio (`RUST-02`).
pub trait UseCase<Entrada, Salida> {
    /// Ejecuta la operación validando invariantes y reglas de negocio.
    fn ejecutar(&self, entrada: Entrada) -> AppResult<Salida>;
}

/// Advertencias de negocio que la UI informa al usuario **sin bloquear** la operación.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AdvertenciaDominio {
    /// `DB-02`: el precio de venta es menor que el precio de costo.
    PrecioVentaMenorQueCosto {
        /// Precio de costo registrado.
        costo: Cup,
        /// Precio de venta registrado.
        venta: Cup,
    },
}

/// Resultado exitoso acompañado de cero o más advertencias no bloqueantes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResultadoConAvisos<T> {
    /// Valor válido creado o calculado.
    pub valor: T,
    /// Advertencias informativas asociadas.
    pub advertencias: Vec<AdvertenciaDominio>,
}

impl<T> ResultadoConAvisos<T> {
    /// Construye un resultado sin advertencias.
    #[must_use]
    pub const fn limpio(valor: T) -> Self {
        Self {
            valor,
            advertencias: Vec::new(),
        }
    }

    /// Construye un resultado con lista de advertencias.
    #[must_use]
    pub const fn con_advertencias(valor: T, advertencias: Vec<AdvertenciaDominio>) -> Self {
        Self {
            valor,
            advertencias,
        }
    }
}
