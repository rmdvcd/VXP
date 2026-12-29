// DB-13, DB-15, LOC-06, MOD-08
//! Histórico de precios por local (`PrecioHistorico`) y fichas de costo (`FichaCosto`).

use vxpm_core::{AppResult, Cup, EntidadId, Instante, LocalId, VXPMError};
use serde::{Deserialize, Serialize};

/// Registro histórico de precio por producto y local (`DB-13`, `LOC-06`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrecioHistorico {
    id: EntidadId,
    local_id: LocalId,
    producto_id: EntidadId,
    precio: Cup,
    vigente_desde: Instante,
}

impl PrecioHistorico {
    /// Crea un precio histórico exigiendo `precio >= 0`.
    pub fn nuevo(
        id: EntidadId,
        local_id: LocalId,
        producto_id: EntidadId,
        precio: Cup,
        vigente_desde: Instante,
    ) -> AppResult<Self> {
        if precio.es_negativo() {
            return Err(VXPMError::ImporteNegativo);
        }
        Ok(Self {
            id,
            local_id,
            producto_id,
            precio,
            vigente_desde,
        })
    }

    /// Identificador del registro.
    #[must_use]
    pub const fn id(&self) -> &EntidadId {
        &self.id
    }

    /// Local donde aplica el precio (`LOC-06`).
    #[must_use]
    pub const fn local_id(&self) -> &LocalId {
        &self.local_id
    }

    /// Producto referenciado.
    #[must_use]
    pub const fn producto_id(&self) -> &EntidadId {
        &self.producto_id
    }

    /// Precio unitario en CUP.
    #[must_use]
    pub const fn precio(&self) -> Cup {
        self.precio
    }

    /// Instante UTC a partir del cual rige este precio.
    #[must_use]
    pub const fn vigente_desde(&self) -> Instante {
        self.vigente_desde
    }
}

/// Instantánea *append-only* del costo calculado de un producto elaborado (`DB-15`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FichaCosto {
    id: EntidadId,
    local_id: LocalId,
    producto_id: EntidadId,
    costo_calculado: Cup,
    fecha: Instante,
}

impl FichaCosto {
    /// Crea una ficha de costo validando importe no negativo.
    pub fn nuevo(
        id: EntidadId,
        local_id: LocalId,
        producto_id: EntidadId,
        costo_calculado: Cup,
        fecha: Instante,
    ) -> AppResult<Self> {
        if costo_calculado.es_negativo() {
            return Err(VXPMError::ImporteNegativo);
        }
        Ok(Self {
            id,
            local_id,
            producto_id,
            costo_calculado,
            fecha,
        })
    }

    /// Identificador de la ficha.
    #[must_use]
    pub const fn id(&self) -> &EntidadId {
        &self.id
    }

    /// Local propietario.
    #[must_use]
    pub const fn local_id(&self) -> &LocalId {
        &self.local_id
    }

    /// Producto elaborado.
    #[must_use]
    pub const fn producto_id(&self) -> &EntidadId {
        &self.producto_id
    }

    /// Costo calculado en CUP.
    #[must_use]
    pub const fn costo_calculado(&self) -> Cup {
        self.costo_calculado
    }

    /// Instante UTC de cálculo.
    #[must_use]
    pub const fn fecha(&self) -> Instante {
        self.fecha
    }
}
