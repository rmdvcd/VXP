// DB-06, DB-07, ARQ-06, MOD-02
//! Modelos inmutables de `Venta`, `DetalleVenta` (snapshot) y `MetodoPago`.

use vxpm_core::{
    AppResult, Cantidad, Cup, EntidadId, Instante, LocalId, VXPMError, OperacionId,
};
use serde::{Deserialize, Serialize};

use crate::validacion::{texto_opcional, texto_requerido};

const MAX_NOMBRE: usize = 100;
const MAX_CATEGORIA: usize = 60;
const MAX_VENDEDOR: usize = 80;
const MAX_REFERENCIA_TX: usize = 64;
const MAX_CANAL: usize = 32;

/// Datos de una transferencia electrónica (`Transfermóvil` / `EnZona`, `MOD-02`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatosTransferencia {
    numero_transaccion: String,
    canal: Option<String>,
    telefono_origen: Option<String>,
}

impl DatosTransferencia {
    /// Crea datos de transferencia exigiendo número de transacción no vacío.
    pub fn nuevo(
        numero_transaccion: &str,
        canal: Option<&str>,
        telefono_origen: Option<&str>,
    ) -> AppResult<Self> {
        let referencia = numero_transaccion.trim();
        if referencia.is_empty() {
            return Err(VXPMError::TransferenciaSinReferencia);
        }
        if referencia.chars().count() > MAX_REFERENCIA_TX {
            return Err(VXPMError::CampoDemasiadoLargo {
                campo: "número de transacción".to_owned(),
                maximo: MAX_REFERENCIA_TX,
            });
        }
        Ok(Self {
            numero_transaccion: referencia.to_owned(),
            canal: texto_opcional(canal, "canal de transferencia", MAX_CANAL)?,
            telefono_origen: texto_opcional(telefono_origen, "teléfono origen", 20)?,
        })
    }

    /// Número de transacción capturado (manual, QR o SMS).
    #[must_use]
    pub fn numero_transaccion(&self) -> &str {
        &self.numero_transaccion
    }

    /// Canal opcional (ej. `Transfermóvil`, `EnZona`).
    #[must_use]
    pub fn canal(&self) -> Option<&str> {
        self.canal.as_deref()
    }

    /// Teléfono origen opcional.
    #[must_use]
    pub fn telefono_origen(&self) -> Option<&str> {
        self.telefono_origen.as_deref()
    }
}

/// Método de pago admitido en una venta (`MOD-02`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MetodoPago {
    /// Cobro en efectivo en pesos cubanos (`CUP`).
    Efectivo,
    /// Cobro por transferencia electrónica verificada por número de transacción.
    Transferencia(DatosTransferencia),
}

/// Snapshot inmutable de una línea de venta al momento de registrar (`DB-07`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetalleVenta {
    producto_id: EntidadId,
    nombre: String,
    categoria: String,
    cantidad: Cantidad,
    precio_base: Cup,
    precio_unitario: Cup,
    costo_unitario: Cup,
    subtotal: Cup,
}

impl DetalleVenta {
    /// Construye una línea calculando su subtotal exacto (`precio_unitario × cantidad`, half-up).
    #[allow(clippy::too_many_arguments)]
    pub fn nuevo(
        producto_id: EntidadId,
        nombre: &str,
        categoria: &str,
        cantidad: Cantidad,
        precio_base: Cup,
        precio_unitario: Cup,
        costo_unitario: Cup,
    ) -> AppResult<Self> {
        if precio_base.es_negativo()
            || precio_unitario.es_negativo()
            || costo_unitario.es_negativo()
        {
            return Err(VXPMError::ImporteNegativo);
        }
        // Conservamos la fracción de escala 3; el subtotal monetario se
        // redondea half-up una sola vez al calcular el importe.
        let cant_pos = cantidad.exigir_positiva()?;
        let subtotal = precio_unitario.multiplicar_cantidad(cant_pos)?;
        Ok(Self {
            producto_id,
            nombre: texto_requerido(nombre, "nombre de línea", MAX_NOMBRE)?,
            categoria: texto_requerido(categoria, "categoría de línea", MAX_CATEGORIA)?,
            cantidad: cant_pos,
            precio_base,
            precio_unitario,
            costo_unitario,
            subtotal,
        })
    }

    /// Producto o servicio referenciado.
    #[must_use]
    pub const fn producto_id(&self) -> &EntidadId {
        &self.producto_id
    }

    /// Nombre capturado al momento de la venta.
    #[must_use]
    pub fn nombre(&self) -> &str {
        &self.nombre
    }

    /// Categoría capturada al momento de la venta.
    #[must_use]
    pub fn categoria(&self) -> &str {
        &self.categoria
    }

    /// Cantidad vendida (`> 0`).
    #[must_use]
    pub const fn cantidad(&self) -> Cantidad {
        self.cantidad
    }

    /// Precio de lista original.
    #[must_use]
    pub const fn precio_base(&self) -> Cup {
        self.precio_base
    }

    /// Precio unitario efectivamente cobrado.
    #[must_use]
    pub const fn precio_unitario(&self) -> Cup {
        self.precio_unitario
    }

    /// Costo unitario capturado al momento de la venta.
    #[must_use]
    pub const fn costo_unitario(&self) -> Cup {
        self.costo_unitario
    }

    /// Subtotal exacto de la línea (`precio_unitario × cantidad`).
    #[must_use]
    pub const fn subtotal(&self) -> Cup {
        self.subtotal
    }

    /// Costo total de la línea (`costo_unitario × cantidad`).
    pub fn costo_total(&self) -> AppResult<Cup> {
        self.costo_unitario.multiplicar_cantidad(self.cantidad)
    }
}

/// Venta inmutable registrada dentro de un local y un turno (`DB-06`).
///
/// Garantiza por construcción el invariante `ARQ-06`: `total == suma(detalles)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Venta {
    id: EntidadId,
    operacion_id: OperacionId,
    local_id: LocalId,
    turno_id: EntidadId,
    fecha: Instante,
    metodo_pago: MetodoPago,
    detalles: Vec<DetalleVenta>,
    total: Cup,
    cliente_fijo_id: Option<EntidadId>,
    vendedor: String,
}

impl Venta {
    /// Crea una venta calculando `total` exclusivamente a partir de `detalles`.
    #[allow(clippy::too_many_arguments)]
    pub fn nueva(
        id: EntidadId,
        operacion_id: OperacionId,
        local_id: LocalId,
        turno_id: EntidadId,
        fecha: Instante,
        metodo_pago: MetodoPago,
        detalles: Vec<DetalleVenta>,
        cliente_fijo_id: Option<EntidadId>,
        vendedor: &str,
    ) -> AppResult<Self> {
        if detalles.is_empty() {
            return Err(VXPMError::VentaSinDetalles);
        }
        let total = Cup::sumar_iter(detalles.iter().map(DetalleVenta::subtotal))?;
        Ok(Self {
            id,
            operacion_id,
            local_id,
            turno_id,
            fecha,
            metodo_pago,
            detalles,
            total,
            cliente_fijo_id,
            vendedor: texto_requerido(vendedor, "vendedor", MAX_VENDEDOR)?,
        })
    }

    /// Valida una venta reconstruida desde persistencia comprobando `total == suma(detalles)`.
    #[allow(clippy::too_many_arguments)]
    pub fn reconstruir(
        id: EntidadId,
        operacion_id: OperacionId,
        local_id: LocalId,
        turno_id: EntidadId,
        fecha: Instante,
        metodo_pago: MetodoPago,
        detalles: Vec<DetalleVenta>,
        total_almacenado: Cup,
        cliente_fijo_id: Option<EntidadId>,
        vendedor: &str,
    ) -> AppResult<Self> {
        let venta = Self::nueva(
            id,
            operacion_id,
            local_id,
            turno_id,
            fecha,
            metodo_pago,
            detalles,
            cliente_fijo_id,
            vendedor,
        )?;
        if venta.total != total_almacenado {
            return Err(VXPMError::TotalInconsistente);
        }
        Ok(venta)
    }

    /// Identificador único de la venta.
    #[must_use]
    pub const fn id(&self) -> &EntidadId {
        &self.id
    }

    /// Identificador de idempotencia (`ipv-pos.md` §8.3).
    #[must_use]
    pub const fn operacion_id(&self) -> &OperacionId {
        &self.operacion_id
    }

    /// Local donde se realizó la venta (`ARQ-14`).
    #[must_use]
    pub const fn local_id(&self) -> &LocalId {
        &self.local_id
    }

    /// Turno asociado.
    #[must_use]
    pub const fn turno_id(&self) -> &EntidadId {
        &self.turno_id
    }

    /// Instante UTC de registro.
    #[must_use]
    pub const fn fecha(&self) -> Instante {
        self.fecha
    }

    /// Método de pago.
    #[must_use]
    pub const fn metodo_pago(&self) -> &MetodoPago {
        &self.metodo_pago
    }

    /// Líneas de detalle snapshot.
    #[must_use]
    pub fn detalles(&self) -> &[DetalleVenta] {
        &self.detalles
    }

    /// Total exacto (`== suma(detalles)`).
    #[must_use]
    pub const fn total(&self) -> Cup {
        self.total
    }

    /// Cliente fijo asociado, si aplica.
    #[must_use]
    pub const fn cliente_fijo_id(&self) -> Option<&EntidadId> {
        self.cliente_fijo_id.as_ref()
    }

    /// Nombre del vendedor.
    #[must_use]
    pub fn vendedor(&self) -> &str {
        &self.vendedor
    }

    /// Calcula el vuelto a devolver al cliente (`recibido - total`, nunca negativo).
    pub fn calcular_vuelto(&self, recibido: Cup) -> AppResult<Cup> {
        let vuelto = recibido.restar(self.total)?;
        if vuelto.es_negativo() {
            return Err(VXPMError::ImporteNegativo);
        }
        Ok(vuelto)
    }

    /// Calcula la ganancia bruta (`total - suma(costo_total)`).
    pub fn ganancia_bruta(&self) -> AppResult<Cup> {
        let mut costo = Cup::CERO;
        for linea in &self.detalles {
            costo = costo.sumar(linea.costo_total()?)?;
        }
        self.total.restar(costo)
    }
}
