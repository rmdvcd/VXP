// RUST-06, BKP-01..11, SEC-02, SEC-09, TST-04
//! Crate de respaldos cifrados `.vxpm` (`XChaCha20-Poly1305` *chunked* + `Argon2id`).
//!
//! Solo soporta el formato `.vxpm` (`BKP-09`, sin exportación a PDF). La contraseña es
//! obligatoria por defecto (`BKP-04`, `REG-05`) y las secundarias tienen bloqueada la exportación
//! (`BKP-11`).

#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic)]

pub mod formato;
pub mod instantanea;
pub mod previo;

pub use formato::{
    exportar, exportar_con_opciones, exportar_determinista, importar, importar_con_progreso,
    leer_cabecera, normalizar_nombre_archivo, BanderaCancelacion, CabeceraKdf, CabeceraRespaldo,
    OpcionesExportacion, PoliticaContrasena, ProgresoRespaldo, EXTENSION_RESPALDO, MAGIC_RESPALDO,
    MAX_CABECERA_BYTES, TAMANO_CHUNK_MAX, TAMANO_CHUNK_MIN, TAMANO_CHUNK_POR_DEFECTO,
    VERSION_FORMATO_RESPALDO,
};
pub use instantanea::{
    capturar_instantanea, exportar_base_datos, importar_base_datos_en_memoria,
    importar_en_archivo_sqlcipher, poblar_base_vacia, restaurar_negocio_en_archivo_sqlcipher,
    restaurar_negocio_en_memoria, DatosLocalInstantanea, InstantaneaMultiLocal, ResultadoRespaldo,
    VERSION_INSTANTANEA,
};
pub use previo::RespaldoPrevio;
