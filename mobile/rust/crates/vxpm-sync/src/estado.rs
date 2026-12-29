// SYN-01..04, SYN-12, SYN-13
//! Estados visibles de sincronización (`AvisoSync`, `OperacionesEnCurso`) y transporte.

use serde::{Deserialize, Serialize};

/// Transporte de sincronización seleccionado o activo (`SYN-01..04`, `ARQ-17`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ModoTransporte {
    /// Punto de acceso (hotspot) creado por el Principal (móvil o PC).
    Hotspot,
    /// Misma red `Wi-Fi` / LAN con descubrimiento `mDNS` y *broadcast* UDP.
    #[default]
    WifiMdns,
    /// Variante heredada conservada por compatibilidad; relay está deshabilitado.
    RelayE2ee,
}

impl ModoTransporte {
    /// Etiqueta legible en español (Cuba).
    #[must_use]
    pub const fn etiqueta(self) -> &'static str {
        match self {
            Self::Hotspot => "Hotspot móvil / PC",
            Self::WifiMdns => "Misma Wi-Fi (mDNS)",
            Self::RelayE2ee => "Relay heredado (deshabilitado)",
        }
    }
}

/// Política de resolución de conflictos para campos mutables (`SYN-13`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum PoliticaConflicto {
    /// El dueño en la app Principal decide qué versión prevalece (por defecto).
    #[default]
    PrincipalDecide,
    /// Prevalece la escritura más reciente (`creado_en_ms`; empate gana Principal).
    LastWriteWins,
}

/// Aviso de estado visible en cabecera y pantalla de sincronización (`SYN-12`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum AvisoSync {
    /// Sin conexión activa con pares (operando 100 % offline).
    #[default]
    SinConexion,
    /// Receptor del Principal escuchando en LAN/hotspot esperando secundarias.
    EsperandoPares,
    /// Negociando conexión TCP local y autenticación mutua.
    Conectando,
    /// Transfiriendo copia inicial, comandos o deltas cifrados.
    Sincronizando,
    /// Bandeja al día sin comandos pendientes ni conflictos.
    AlDia,
    /// Sincronizado con conflictos mutables esperando decisión del Principal.
    ConConflictos,
    /// Último intento falló por error transitorio de red o protocolo.
    Error,
    /// Acceso revocado por el dispositivo Principal (`USR-07`, `SYN-11`).
    Revocado,
}

/// Contadores de operaciones en curso y en bandeja (`SYN-12`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct OperacionesEnCurso {
    /// Comandos locales pendientes de transmisión.
    pub pendientes: u64,
    /// Comandos transmitidos esperando acuse.
    pub enviados: u64,
    /// Comandos aplicados de forma idempotente.
    pub aplicados: u64,
    /// Comandos rechazados por permiso o validación.
    pub rechazados: u64,
    /// Conflictos mutables pendientes de decisión (`SYN-13`).
    pub conflictos_pendientes: u64,
    /// Turnos en `PendienteConfirmacionCierre` (`USR-08`).
    pub turnos_por_confirmar: u64,
}

/// Instantánea completa del estado de sincronización para la capa UI (`SYN-12`, `MOD-14`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EstadoSyncSnapshot {
    /// Aviso principal para barra superior y pantalla.
    pub aviso: AvisoSync,
    /// Contadores de bandeja, conflictos y cierres pendientes.
    pub operaciones: OperacionesEnCurso,
    /// Transporte preferido configurado por el usuario.
    pub transporte_preferido: ModoTransporte,
    /// Política de conflictos activa (`SYN-13`).
    pub politica_conflicto: PoliticaConflicto,
    /// `true` si el receptor TCP del Principal está escuchando.
    pub servidor_activo: bool,
    /// Dirección local del receptor TCP cuando está activo (`ip:puerto`).
    pub direccion_servidor: Option<String>,
    /// Dirección remota configurada o emparejada (`ip:puerto`).
    pub direccion_remota: Option<String>,
    /// Campo heredado; los snapshots VXP-M lo devuelven en `None`.
    pub relay_url: Option<String>,
    /// Campo heredado; los snapshots VXP-M lo devuelven en `None`.
    pub relay_sala: Option<String>,
    /// Clave pública `Ed25519` local en hexadecimal (64 chars).
    pub clave_publica_local_hex: String,
    /// Última sincronización exitosa en UTC (ms).
    pub ultimo_sync_en_ms: Option<i64>,
    /// Mensaje breve del último error o aviso (sin secretos ni PII).
    pub ultimo_mensaje: Option<String>,
    /// `true` si la secundaria cuenta con emparejamiento guardado.
    pub emparejado: bool,
}
