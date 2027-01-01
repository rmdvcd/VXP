// LOC-04, ARQ-06, RUST-08, TST-14
//! Agregación consolidada `"Todos los locales"` con aritmética entera exacta (`Cup` / `Cantidad`).

use serde::{Deserialize, Serialize};
use vxpm_core::{AppResult, Cantidad, Cup, LocalId};

/// Resumen operativo y monetario de un único local dentro de un rango de fechas (`LOC-04`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResumenLocal {
    /// Identificador del local.
    pub local_id: LocalId,
    /// Nombre legible del local.
    pub nombre: String,
    /// Si el local está activo.
    pub activo: bool,
    /// Total vendido en el período (efectivo + transferencia).
    pub ventas_total: Cup,
    /// Total vendido en efectivo.
    pub ventas_efectivo: Cup,
    /// Total vendido por transferencia electrónica.
    pub ventas_transferencia: Cup,
    /// Número de ventas registradas en el período.
    pub cantidad_ventas: u64,
    /// Número de productos activos en el catálogo del local.
    pub productos_activos: u64,
    /// Suma de existencias de productos activos (escala 3, milésimas).
    pub stock_total: Cantidad,
    /// Valor del inventario activo a precio de costo (`SUM(cantidad * precio_costo)`).
    pub valor_inventario_costo: Cup,
    /// Valor del inventario activo a precio de venta (`SUM(cantidad * precio_venta)`).
    pub valor_inventario_venta: Cup,
    /// `true` si el local tiene un turno abierto o pendiente de confirmación (`LOC-07`).
    pub tiene_turno_abierto: bool,
}

/// Vista consolidada `"Todos los locales"` para el dueño (`LOC-04`, `USR-03`).
///
/// Invariante verificado en `TST-14`: cada total coincide exactamente con la suma de `por_local`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Consolidado {
    /// Suma de `ventas_total` de todos los locales incluidos.
    pub ventas_total: Cup,
    /// Suma de `ventas_efectivo`.
    pub ventas_efectivo: Cup,
    /// Suma de `ventas_transferencia`.
    pub ventas_transferencia: Cup,
    /// Suma de `cantidad_ventas`.
    pub cantidad_ventas: u64,
    /// Suma de `productos_activos`.
    pub productos_activos: u64,
    /// Suma de `stock_total`.
    pub stock_total: Cantidad,
    /// Suma de `valor_inventario_costo`.
    pub valor_inventario_costo: Cup,
    /// Suma de `valor_inventario_venta`.
    pub valor_inventario_venta: Cup,
    /// Total de locales con turno abierto o pendiente de cierre.
    pub turnos_abiertos: u64,
    /// Desglose ordenado por local.
    pub por_local: Vec<ResumenLocal>,
}

impl Consolidado {
    /// Agrega una lista de [`ResumenLocal`] con sumas enteras verificadas contra *overflow*.
    pub fn desde_resumenes(por_local: Vec<ResumenLocal>) -> AppResult<Self> {
        let mut ventas_total = Cup::CERO;
        let mut ventas_efectivo = Cup::CERO;
        let mut ventas_transferencia = Cup::CERO;
        let mut cantidad_ventas: u64 = 0;
        let mut productos_activos: u64 = 0;
        let mut stock_total = Cantidad::CERO;
        let mut valor_inventario_costo = Cup::CERO;
        let mut valor_inventario_venta = Cup::CERO;
        let mut turnos_abiertos: u64 = 0;

        for item in &por_local {
            ventas_total = ventas_total.sumar(item.ventas_total)?;
            ventas_efectivo = ventas_efectivo.sumar(item.ventas_efectivo)?;
            ventas_transferencia = ventas_transferencia.sumar(item.ventas_transferencia)?;
            cantidad_ventas = cantidad_ventas.saturating_add(item.cantidad_ventas);
            productos_activos = productos_activos.saturating_add(item.productos_activos);
            stock_total = stock_total.sumar(item.stock_total)?;
            valor_inventario_costo = valor_inventario_costo.sumar(item.valor_inventario_costo)?;
            valor_inventario_venta = valor_inventario_venta.sumar(item.valor_inventario_venta)?;
            if item.tiene_turno_abierto {
                turnos_abiertos = turnos_abiertos.saturating_add(1);
            }
        }

        Ok(Self {
            ventas_total,
            ventas_efectivo,
            ventas_transferencia,
            cantidad_ventas,
            productos_activos,
            stock_total,
            valor_inventario_costo,
            valor_inventario_venta,
            turnos_abiertos,
            por_local,
        })
    }
}
