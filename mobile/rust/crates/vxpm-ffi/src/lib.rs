// RUST-09, ARQ-02, ARQ-11, FFI-01..10, SEC-10, TST-05
//! Fachada única de `VXPM` (`VXPMCore`) exportada vía `UniFFI` para Android (Kotlin)
//! e iOS (Swift).
//!
//! Ningún tipo interno de `rusqlite`, `ed25519_dalek` o `chacha20poly1305` se expone aquí.

#![deny(clippy::float_arithmetic)]

pub mod dto;
pub mod error;
pub mod nucleo;

pub use dto::{
    AbrirTurnoEntrada, AnuncioPrincipalDto, AplicarSubTokenEntrada, AvisoSyncDto,
    CerrarTurnoEntrada, ClienteFijoDto, ComandoSyncDto, ConfigCoreDto, ConfigHotspotDto,
    ConfigurarSyncEntrada, ConflictoSyncDto, ConsolidadoDto, CrearClienteEntrada,
    CrearInsumoEntrada, CrearProductoEntrada, CrearServicioEntrada, DenominacionConteoDto,
    DestinoRaizDto, DetalleVentaDto, EstadoComandoSyncDto, EstadoLicenciaDto, EstadoSyncDto,
    EstadoTurnoDto, InfoNucleoDto, InsumoDto, LineaVentaEntrada, LocalActivoDto, LocalDto,
    MetodoPagoDto, ModoTransporteDto, ModoUsoDto, PerfilDto, PoliticaConflictoDto,
    PrecioHistoricoDto, ProductoDto, QrVinculacionDto, RegistrarVentaEntrada, RegistroAuditoriaDto,
    ResolucionConflictoDto, RespaldoExportadoDto, ResultadoProductoDto, ResultadoRespaldoDto,
    ResultadoSyncDto, ResumenLocalDto, RevincularEntrada, RolDto, ServicioDto, TarjetaCobroDto,
    TelefonoCobroDto, TipoLicenciaDto, TurnoDto, VentaDto, VinculacionDto,
    VincularSecundariaEntrada, MAX_BYTES_RESPALDO_FFI,
};
pub use dto::{EstadoActualizacionDto, InfoActualizacionDto};
pub use error::{FfiResult, VXPMError};
pub use nucleo::{
    formatear_cup, generar_clave_bd_hex, parsear_cup, verificar_panic_safety, version_nucleo,
    VXPMCore,
};

pub use vxpm_domain::vxpm_politicas::{
    formatear_importe_cup, formatear_tarjeta_enmascarada, formatear_telefono,
    sanitizar_nombre_archivo,
};

uniffi::setup_scaffolding!();
