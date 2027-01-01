// DB-14, MOD-04, ipv-pos.md §8.3
//! Libro mayor de inventario *append-only* (`MovimientoStock`) y eventos `GestionInventario`.
//!
//! Siguiendo `ipv-pos.md` §8.1/§8.3, el stock se traza como suma de movimientos inmutables
//! e idempotentes (`operacion_id` único). Los ajustes exigen motivo obligatorio.

use serde::{Deserialize, Serialize};
use vxpm_core::{
    AppResult, Cantidad, DispositivoId, EntidadId, Instante, LocalId, OperacionId, VXPMError,
};

use crate::validacion::{texto_opcional, texto_requerido};

const MAX_MOTIVO: usize = 160;
const MAX_JSON: usize = 32_768;

/// Clasificación de un movimiento de stock en el libro mayor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TipoMovimientoStock {
    /// Salida por venta (`delta < 0`).
    Venta,
    /// Entrada por recepción/compra (`delta > 0`).
    Recepcion,
    /// Ajuste manual por merma, rotura o conteo físico (`motivo` obligatorio).
    Ajuste,
    /// Transferencia entre locales (`delta` negativo en origen, positivo en destino).
    Transferencia,
    /// Consumo de insumos o producción de elaborados.
    Elaboracion,
}

/// Asiento inmutable de inventario (`ipv-pos.md` §8.3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MovimientoStock {
    id: EntidadId,
    operacion_id: OperacionId,
    local_id: LocalId,
    item_id: EntidadId,
    delta: Cantidad,
    tipo: TipoMovimientoStock,
    motivo: Option<String>,
    dispositivo_id: DispositivoId,
    creado_en: Instante,
    sincronizado_en: Option<Instante>,
}

impl MovimientoStock {
    /// Construye un movimiento validando signo según `tipo` y motivo obligatorio en ajustes.
    #[allow(clippy::too_many_arguments)]
    pub fn nuevo(
        id: EntidadId,
        operacion_id: OperacionId,
        local_id: LocalId,
        item_id: EntidadId,
        delta: Cantidad,
        tipo: TipoMovimientoStock,
        motivo: Option<&str>,
        dispositivo_id: DispositivoId,
        creado_en: Instante,
        sincronizado_en: Option<Instante>,
    ) -> AppResult<Self> {
        if delta.es_cero() {
            return Err(VXPMError::CantidadNoPositiva);
        }
        match tipo {
            TipoMovimientoStock::Venta if delta.es_positiva() => {
                return Err(VXPMError::CantidadInvalida {
                    entrada: delta.formatear(),
                });
            }
            TipoMovimientoStock::Recepcion if delta.es_negativa() => {
                return Err(VXPMError::CantidadNoPositiva);
            }
            _ => {}
        }

        let motivo_validado = if tipo == TipoMovimientoStock::Ajuste {
            Some(texto_requerido(
                motivo.unwrap_or(""),
                "motivo del ajuste",
                MAX_MOTIVO,
            )?)
        } else {
            texto_opcional(motivo, "motivo", MAX_MOTIVO)?
        };

        Ok(Self {
            id,
            operacion_id,
            local_id,
            item_id,
            delta,
            tipo,
            motivo: motivo_validado,
            dispositivo_id,
            creado_en,
            sincronizado_en,
        })
    }

    /// Identificador del asiento.
    #[must_use]
    pub const fn id(&self) -> &EntidadId {
        &self.id
    }

    /// Clave de idempotencia única (`UNIQUE(operacion_id)`).
    #[must_use]
    pub const fn operacion_id(&self) -> &OperacionId {
        &self.operacion_id
    }

    /// Local propietario.
    #[must_use]
    pub const fn local_id(&self) -> &LocalId {
        &self.local_id
    }

    /// Producto o insumo afectado.
    #[must_use]
    pub const fn item_id(&self) -> &EntidadId {
        &self.item_id
    }

    /// Variación de stock en milésimas.
    #[must_use]
    pub const fn delta(&self) -> Cantidad {
        self.delta
    }

    /// Tipo de movimiento.
    #[must_use]
    pub const fn tipo(&self) -> TipoMovimientoStock {
        self.tipo
    }

    /// Motivo registrado.
    #[must_use]
    pub fn motivo(&self) -> Option<&str> {
        self.motivo.as_deref()
    }

    /// Dispositivo de origen.
    #[must_use]
    pub const fn dispositivo_id(&self) -> &DispositivoId {
        &self.dispositivo_id
    }

    /// Fecha UTC de creación.
    #[must_use]
    pub const fn creado_en(&self) -> Instante {
        self.creado_en
    }

    /// Fecha UTC de sincronización, si aplica.
    #[must_use]
    pub const fn sincronizado_en(&self) -> Option<Instante> {
        self.sincronizado_en
    }
}

/// Calcula la existencia actual agregando los movimientos de un mismo `(local_id, item_id)`.
pub fn calcular_stock<'a, I>(
    local_id: &LocalId,
    item_id: &EntidadId,
    movimientos: I,
) -> AppResult<Cantidad>
where
    I: IntoIterator<Item = &'a MovimientoStock>,
{
    let mut total = Cantidad::CERO;
    for mov in movimientos {
        if mov.local_id() == local_id && mov.item_id() == item_id {
            total = total.sumar(mov.delta())?;
        }
    }
    Ok(total)
}

/// Tipo de registro agregado en `gestion_inventario` (`DB-14`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TipoGestionInventario {
    /// Entrada de mercancía.
    Entrada,
    /// Salida de mercancía.
    Salida,
    /// Ajuste de inventario.
    Ajuste,
    /// Conteo cíclico o de cierre.
    Conteo,
}

/// Evento *append-only* de gestión de inventario (`DB-14`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GestionInventario {
    id: EntidadId,
    local_id: LocalId,
    fecha: Instante,
    tipo: TipoGestionInventario,
    datos_json: String,
}

impl GestionInventario {
    /// Crea un registro de gestión de inventario validando contenido JSON no vacío.
    pub fn nuevo(
        id: EntidadId,
        local_id: LocalId,
        fecha: Instante,
        tipo: TipoGestionInventario,
        datos_json: &str,
    ) -> AppResult<Self> {
        Ok(Self {
            id,
            local_id,
            fecha,
            tipo,
            datos_json: texto_requerido(datos_json, "datos de inventario", MAX_JSON)?,
        })
    }

    /// Identificador del registro.
    #[must_use]
    pub const fn id(&self) -> &EntidadId {
        &self.id
    }

    /// Local propietario.
    #[must_use]
    pub const fn local_id(&self) -> &LocalId {
        &self.local_id
    }

    /// Instante UTC.
    #[must_use]
    pub const fn fecha(&self) -> Instante {
        self.fecha
    }

    /// Tipo de evento.
    #[must_use]
    pub const fn tipo(&self) -> TipoGestionInventario {
        self.tipo
    }

    /// Carga útil JSON serializada.
    #[must_use]
    pub fn datos_json(&self) -> &str {
        &self.datos_json
    }
}
