// RUST-07, SYN-01..15, SEC-04, SEC-11, TST-13
//! Motor de sincronización cifrada de `VXPM` para Wi-Fi/LAN y hotspot.
//! Los tipos relay heredados permanecen por compatibilidad, pero están deshabilitados.
//!
//! Cero dependencias externas adicionales sobre el workspace y `#![forbid(unsafe_code)]`.

#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic)]

pub mod bandeja;
pub mod canal;
pub mod copia_base;
pub mod descubrimiento;
pub mod ejecutor;
pub mod estado;
pub mod protocolo;
pub mod qr;
pub mod reintento;
pub mod sesion;

pub use bandeja::BandejaComandos;
pub use canal::{
    conectar_tcp, conectar_via_relay, relay_no_habilitado, CanalCifrado, PeerAutenticado,
    RelayTcpServidor, MAX_FRAME_BYTES,
};
pub use copia_base::{ContenidoCopiaLocal, CopiaBaseSync, ResumenCopiaAplicada};
pub use descubrimiento::{
    descubrir_principales_en, descubrir_principales_lan, detectar_ip_local_probable,
    preparar_config_hotspot, preparar_config_hotspot_para_os, responder_si_consulta,
    AnuncioPrincipal, CapacidadHotspot, ConfigHotspot, PUERTO_DESCUBRIMIENTO_UDP,
    PUERTO_SYNC_TCP_DEFECTO, SERVICIO_MDNS,
};
pub use ejecutor::{
    hash_entidad_mutable, listar_conflictos, registrar_edicion_local_mutable, resolver_conflicto,
    ConflictoSync, EjecutorComandos, ResolucionConflicto, CLAVE_CONFLICTOS_JSON,
};
pub use estado::{
    AvisoSync, EstadoSyncSnapshot, ModoTransporte, OperacionesEnCurso, PoliticaConflicto,
};
pub use protocolo::{
    AcuseComando, EntradaRevocado, EstadoAcuse, ListaRevocadosFirmada, MensajeProtocolo,
    OrdenCierreRemoto, SobreComando, TipoComandoPayload, VentanaGraciaLicencia,
    VERSION_PROTOCOLO_SYNC,
};
pub use qr::{
    IdentidadSync, ParametrosQrVinculacion, QrVinculacion, PREFIJO_QR_SYNC, TTL_QR_DEFECTO_MS,
    VERSION_QR_SYNC,
};
pub use reintento::ReintentoConexion;
pub use sesion::{
    atender_sesion_principal, construir_estado_snapshot, ejecutar_sesion_secundaria,
    emitir_lista_revocados, gracia_licencia_vigente, guardar_config_sync,
    guardar_emparejamiento_desde_qr, guardar_secreto_vinculacion, leer_politica_conflicto,
    leer_revocaciones_entregadas, leer_transporte_preferido, obtener_emparejamiento,
    obtener_o_crear_identidad, obtener_o_crear_sala_relay, programar_cierre_remoto,
    registrar_error_sync, registrar_token_qr_activo, EmparejamientoSecundaria, ResultadoCicloSync,
    CLAVE_IDENTIDAD_SEMILLA_HEX, GRACIA_OFFLINE_SECUNDARIA_MS,
};
