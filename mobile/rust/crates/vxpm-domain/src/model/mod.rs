// RUST-02 — Exportación de modelos de dominio (`DB-01..DB-19`).
//! Entidades y objetos de valor inmutables del dominio `VXPM`.

pub mod auditoria;
pub mod catalogo;
pub mod cliente;
pub mod estadisticas;
pub mod inventario;
pub mod licencia;
pub mod local;
pub mod perfil;
pub mod precio;
pub mod sync;
pub mod turno;
pub mod venta;

pub use auditoria::{AccionAuditoria, RegistroAuditoria};
pub use catalogo::{Elaboracion, Insumo, Producto, Receta, Servicio, UnidadMedida};
pub use cliente::ClienteFijo;
pub use estadisticas::{consolidar_resumenes, Periodo, PuntoSerie, ResumenGeneral, TopProducto};
pub use inventario::{
    calcular_stock, GestionInventario, MovimientoStock, TipoGestionInventario, TipoMovimientoStock,
};
pub use licencia::{EstadoLicenciaLocal, RegistroLicenciaLocal, TipoLicencia, DURACION_TRIAL_DIAS};
pub use local::Local;
pub use perfil::{Perfil, TarjetaCobro, TelefonoCobro};
pub use precio::{FichaCosto, PrecioHistorico};
pub use sync::{ComandoSync, EstadoComandoSync, HuellaComando, Vinculacion};
pub use turno::{
    ConteoCaja, DenominacionCup, EstadoTurno, MovimientoCaja, ResumenTurno, TipoMovimientoCaja,
    Turno,
};
pub use venta::{DatosTransferencia, DetalleVenta, MetodoPago, Venta};
