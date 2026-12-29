// DB-16, DB-18, SYN-07, SYN-14, USR-06, USR-07
//! Modelos de bandeja de comandos de sincronización y vinculación de dispositivos.

use vxpm_core::{
    AppResult, DispositivoId, EntidadId, Hex, Instante, LocalId, VXPMError, Rol,
};
use serde::{Deserialize, Serialize};

use crate::validacion::texto_requerido;

const MAX_PAYLOAD: usize = 262_144;

/// Huella `SHA-256` (64 dígitos hex) que garantiza idempotencia y deduplicación (`DB-16`, `SYN-07`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct HuellaComando(String);

impl HuellaComando {
    /// Valida una huella hexadecimal de 32 bytes (64 caracteres hex).
    pub fn parsear(hex: &str) -> AppResult<Self> {
        let bytes = Hex::decodificar_fijo::<32>(hex.trim())?;
        Ok(Self(Hex::codificar(&bytes)))
    }

    /// Representación hexadecimal en minúsculas.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Estado en el ciclo de vida de un comando en `sync_comando`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EstadoComandoSync {
    /// Encolado localmente pendiente de envío.
    Pendiente,
    /// Transmitido al principal, esperando acuse.
    Enviado,
    /// Aplicado de forma idempotente en el principal.
    Aplicado,
    /// Rechazado por validación o permiso.
    Rechazado,
}

/// Comando de sincronización con `local_id` obligatorio (`DB-16`, `LOC-08`, `SYN-14`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComandoSync {
    id: EntidadId,
    huella: HuellaComando,
    local_id: LocalId,
    origen: DispositivoId,
    payload: String,
    estado: EstadoComandoSync,
    intentos: u32,
}

impl ComandoSync {
    /// Crea un comando en estado `Pendiente` con 0 intentos.
    pub fn nuevo(
        id: EntidadId,
        huella: HuellaComando,
        local_id: LocalId,
        origen: DispositivoId,
        payload: &str,
    ) -> AppResult<Self> {
        Ok(Self {
            id,
            huella,
            local_id,
            origen,
            payload: texto_requerido(payload, "payload de sync", MAX_PAYLOAD)?,
            estado: EstadoComandoSync::Pendiente,
            intentos: 0,
        })
    }

    /// Reconstruye un comando desde persistencia (`RUST-03`).
    pub fn reconstruir(
        id: EntidadId,
        huella: HuellaComando,
        local_id: LocalId,
        origen: DispositivoId,
        payload: &str,
        estado: EstadoComandoSync,
        intentos: u32,
    ) -> AppResult<Self> {
        let mut cmd = Self::nuevo(id, huella, local_id, origen, payload)?;
        cmd.estado = estado;
        cmd.intentos = intentos;
        Ok(cmd)
    }

    /// Identificador del comando.
    #[must_use]
    pub const fn id(&self) -> &EntidadId {
        &self.id
    }

    /// Huella única de deduplicación.
    #[must_use]
    pub const fn huella(&self) -> &HuellaComando {
        &self.huella
    }

    /// Local al que pertenece el comando.
    #[must_use]
    pub const fn local_id(&self) -> &LocalId {
        &self.local_id
    }

    /// Dispositivo emisor.
    #[must_use]
    pub const fn origen(&self) -> &DispositivoId {
        &self.origen
    }

    /// Carga útil canónica serializada.
    #[must_use]
    pub fn payload(&self) -> &str {
        &self.payload
    }

    /// Estado actual.
    #[must_use]
    pub const fn estado(&self) -> EstadoComandoSync {
        self.estado
    }

    /// Número de intentos realizados.
    #[must_use]
    pub const fn intentos(&self) -> u32 {
        self.intentos
    }

    /// Devuelve una copia con el contador de intentos incrementado y estado actualizado.
    #[must_use]
    pub fn registrar_intento(&self, nuevo_estado: EstadoComandoSync) -> Self {
        let mut copia = self.clone();
        copia.intentos = copia.intentos.saturating_add(1);
        copia.estado = nuevo_estado;
        copia
    }
}

/// Vínculo de confianza entre el dispositivo principal y una secundaria (`DB-18`, `USR-06`, `USR-07`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vinculacion {
    id: EntidadId,
    rol: Rol,
    local_id: LocalId,
    dispositivo_id: DispositivoId,
    clave_publica_hex: String,
    creado_en: Instante,
    revocada_en: Option<Instante>,
}

impl Vinculacion {
    /// Crea una vinculación validando clave pública `Ed25519` hexadecimal de 32 bytes.
    pub fn nueva(
        id: EntidadId,
        rol: Rol,
        local_id: LocalId,
        dispositivo_id: DispositivoId,
        clave_publica_hex: &str,
        creado_en: Instante,
    ) -> AppResult<Self> {
        let bytes = Hex::decodificar_fijo::<32>(clave_publica_hex.trim())?;
        Ok(Self {
            id,
            rol,
            local_id,
            dispositivo_id,
            clave_publica_hex: Hex::codificar(&bytes),
            creado_en,
            revocada_en: None,
        })
    }

    /// Reconstruye una vinculación desde persistencia (`RUST-03`).
    pub fn reconstruir(
        id: EntidadId,
        rol: Rol,
        local_id: LocalId,
        dispositivo_id: DispositivoId,
        clave_publica_hex: &str,
        creado_en: Instante,
        revocada_en: Option<Instante>,
    ) -> AppResult<Self> {
        let base = Self::nueva(
            id,
            rol,
            local_id,
            dispositivo_id,
            clave_publica_hex,
            creado_en,
        )?;
        match revocada_en {
            Some(en) => base.revocar(en),
            None => Ok(base),
        }
    }

    /// Identificador de la vinculación.
    #[must_use]
    pub const fn id(&self) -> &EntidadId {
        &self.id
    }

    /// Rol asignado al dispositivo vinculado.
    #[must_use]
    pub const fn rol(&self) -> Rol {
        self.rol
    }

    /// Local asignado a la secundaria (`USR-06`).
    #[must_use]
    pub const fn local_id(&self) -> &LocalId {
        &self.local_id
    }

    /// Dispositivo vinculado.
    #[must_use]
    pub const fn dispositivo_id(&self) -> &DispositivoId {
        &self.dispositivo_id
    }

    /// Clave pública `Ed25519` en hexadecimal (64 caracteres).
    #[must_use]
    pub fn clave_publica_hex(&self) -> &str {
        &self.clave_publica_hex
    }

    /// Fecha UTC de emparejamiento.
    #[must_use]
    pub const fn creado_en(&self) -> Instante {
        self.creado_en
    }

    /// Fecha UTC de revocación, si fue revocada.
    #[must_use]
    pub const fn revocada_en(&self) -> Option<Instante> {
        self.revocada_en
    }

    /// Indica si la vinculación sigue activa.
    #[must_use]
    pub const fn esta_activa(&self) -> bool {
        self.revocada_en.is_none()
    }

    /// Revoca el acceso del dispositivo (`USR-07`, `SEC-11`).
    pub fn revocar(&self, en: Instante) -> AppResult<Self> {
        if en < self.creado_en {
            return Err(VXPMError::RangoFechasInvalido);
        }
        let mut copia = self.clone();
        copia.revocada_en = Some(en);
        Ok(copia)
    }
}
