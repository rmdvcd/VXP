// RUST-02, MOD-01, LOC-04
//! Modelos de estadísticas, período, Top 3 y consolidado multi-local.

use vxpm_core::{AppResult, Cantidad, Cup, EntidadId, Instante, LocalId, VXPMError};
use serde::{Deserialize, Serialize};

/// Intervalo cerrado `[desde, hasta]` para reportes y gráficos (`MOD-01`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Periodo {
    desde: Instante,
    hasta: Instante,
}

impl Periodo {
    /// Crea un período validando `desde <= hasta`.
    pub const fn nuevo(desde: Instante, hasta: Instante) -> AppResult<Self> {
        if desde.epoch_ms() > hasta.epoch_ms() {
            return Err(VXPMError::RangoFechasInvalido);
        }
        Ok(Self { desde, hasta })
    }

    /// Inicio del período (inclusive).
    #[must_use]
    pub const fn desde(self) -> Instante {
        self.desde
    }

    /// Fin del período (inclusive).
    #[must_use]
    pub const fn hasta(self) -> Instante {
        self.hasta
    }

    /// Comprueba si `instante` pertenece al período.
    #[must_use]
    pub const fn contiene(self, instante: Instante) -> bool {
        instante.epoch_ms() >= self.desde.epoch_ms() && instante.epoch_ms() <= self.hasta.epoch_ms()
    }
}

/// Punto de serie temporal para gráficos del tablero Inicio (`MOD-01`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PuntoSerie {
    /// Etiqueta de fecha civil en `America/Havana` (`YYYY-MM-DD`).
    pub etiqueta_fecha: String,
    /// Total vendido en CUP.
    pub total_ventas: Cup,
    /// Ganancia bruta en CUP.
    pub ganancia_bruta: Cup,
    /// Número de ventas.
    pub cantidad_ventas: u64,
}

/// Elemento del ranking Top 3 productos/servicios (`MOD-01`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TopProducto {
    /// Identificador del producto.
    pub producto_id: EntidadId,
    /// Nombre del producto.
    pub nombre: String,
    /// Cantidad total vendida.
    pub cantidad_vendida: Cantidad,
    /// Importe total generado.
    pub importe_total: Cup,
}

/// Resumen financiero de un local o consolidado (`local_id = None` significa "Todos los locales").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResumenGeneral {
    /// `Some(id)` para un local específico; `None` para consolidado (`LOC-04`).
    pub local_id: Option<LocalId>,
    /// Período cubierto.
    pub periodo: Periodo,
    /// Total en efectivo.
    pub total_efectivo: Cup,
    /// Total por transferencia.
    pub total_transferencia: Cup,
    /// Ganancia bruta estimada.
    pub ganancia_bruta: Cup,
    /// Número de ventas registradas.
    pub cantidad_ventas: u64,
    /// Cantidad de turnos cerrados en el período.
    pub turnos_cerrados: u64,
}

impl ResumenGeneral {
    /// Total vendido (`efectivo + transferencia`).
    pub fn total_ventas(&self) -> AppResult<Cup> {
        self.total_efectivo.sumar(self.total_transferencia)
    }

    /// Ticket promedio (`total_ventas / cantidad_ventas`, redondeo *half-up*, `0.00 CUP` si no hay ventas).
    pub fn ticket_promedio(&self) -> AppResult<Cup> {
        if self.cantidad_ventas == 0 {
            return Ok(Cup::CERO);
        }
        let divisor = i64::try_from(self.cantidad_ventas)
            .map_err(|_| VXPMError::DesbordamientoMonetario)?;
        self.total_ventas()?.dividir_entero(divisor)
    }
}

/// Suma exacta de resúmenes individuales en una vista consolidada (`LOC-04`).
pub fn consolidar_resumenes<'a, I>(periodo: Periodo, resumenes: I) -> AppResult<ResumenGeneral>
where
    I: IntoIterator<Item = &'a ResumenGeneral>,
{
    let mut total_efectivo = Cup::CERO;
    let mut total_transferencia = Cup::CERO;
    let mut ganancia_bruta = Cup::CERO;
    let mut cantidad_ventas = 0u64;
    let mut turnos_cerrados = 0u64;

    for r in resumenes {
        total_efectivo = total_efectivo.sumar(r.total_efectivo)?;
        total_transferencia = total_transferencia.sumar(r.total_transferencia)?;
        ganancia_bruta = ganancia_bruta.sumar(r.ganancia_bruta)?;
        cantidad_ventas = cantidad_ventas
            .checked_add(r.cantidad_ventas)
            .ok_or(VXPMError::DesbordamientoMonetario)?;
        turnos_cerrados = turnos_cerrados
            .checked_add(r.turnos_cerrados)
            .ok_or(VXPMError::DesbordamientoMonetario)?;
    }

    Ok(ResumenGeneral {
        local_id: None,
        periodo,
        total_efectivo,
        total_transferencia,
        ganancia_bruta,
        cantidad_ventas,
        turnos_cerrados,
    })
}
