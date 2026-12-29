// LIC-02, LIC-07, SEC-03, SEC-11, RUST-05
//! Directorio de confianza `TrustDirectory` con claves públicas `Ed25519`, revocaciones
//! firmadas monótonas y verificación de frescura de solicitudes.
//!
//! Solo contiene **claves públicas**; jamás claves privadas (`LIC-02`, `REG-07`).

use std::collections::{BTreeMap, BTreeSet};

use vxpm_core::{AppResult, Hex, Instante, VXPMError};
use vxpm_crypto::{hash_sha256, ClavePublicaEd25519, Signer};
use serde::{Deserialize, Serialize};

use crate::codec::ListaRevocaciones;

/// JSON *bootstrap* embebido con emisores públicos iniciales (`LIC-07`).
pub const DIRECTORIO_BOOTSTRAP_JSON: &str = include_str!("directorio-bootstrap.json");

/// Ventana máxima de frescura por defecto para una solicitud de licencia: 72 horas (`LIC-07`).
pub const VENTANA_FRESCURA_SOLICITUD_MS: i64 = 72 * 3_600 * 1_000;

/// Tolerancia máxima hacia el futuro por desfase de reloj del dispositivo: 10 minutos.
pub const TOLERANCIA_FUTURO_MS: i64 = 10 * 60 * 1_000;

/// Entrada de un emisor público `Ed25519` dentro del `TrustDirectory`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmisorConfiable {
    /// Identificador estable del emisor (ej. `"mvx-prod-2026"`).
    pub emisor_id: String,
    /// Descripción legible.
    pub etiqueta: String,
    /// Clave pública `Ed25519` validada.
    pub clave_publica: ClavePublicaEd25519,
    /// Huella `SHA-256` (64 hex minúsculas) de los 32 bytes de `clave_publica`.
    pub huella_sha256: String,
    /// Si el emisor está activo para emitir/verificar.
    pub activo: bool,
    /// Fecha UTC de alta del emisor.
    pub emitido_en: Instante,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct EmisorJson {
    emisor_id: String,
    etiqueta: String,
    clave_publica_hex: String,
    activo: bool,
    emitido_en_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct DirectorioJson {
    version: u16,
    #[serde(default)]
    descripcion: String,
    emisores: Vec<EmisorJson>,
    #[serde(default)]
    secuencia_revocaciones: u64,
    #[serde(default)]
    licencias_revocadas: Vec<String>,
    #[serde(default)]
    emisores_revocados: Vec<String>,
    #[serde(default)]
    dispositivos_revocados: Vec<String>,
}

/// Directorio en memoria de emisores confiables y revocaciones (`LIC-07`, `SEC-11`).
#[derive(Debug, Clone)]
pub struct TrustDirectory {
    emisores: BTreeMap<String, EmisorConfiable>,
    secuencia_revocaciones: u64,
    licencias_revocadas: BTreeSet<String>,
    emisores_revocados: BTreeSet<String>,
    dispositivos_revocados: BTreeSet<String>,
    ventana_frescura_ms: i64,
}

impl TrustDirectory {
    /// Carga el directorio *bootstrap* embebido (`directorio-bootstrap.json`).
    pub fn bootstrap() -> AppResult<Self> {
        Self::desde_json(DIRECTORIO_BOOTSTRAP_JSON)
    }

    /// Carga y valida un `TrustDirectory` desde JSON.
    pub fn desde_json(json: &str) -> AppResult<Self> {
        let doc: DirectorioJson =
            serde_json::from_str(json).map_err(|_| VXPMError::LicenciaFormatoInvalido)?;
        if doc.version != 1 {
            return Err(VXPMError::LicenciaFormatoInvalido);
        }
        let mut emisores = BTreeMap::new();
        for item in doc.emisores {
            if item.emisor_id.trim().is_empty() {
                return Err(VXPMError::LicenciaFormatoInvalido);
            }
            let pk_bytes = Hex::decodificar_fijo::<32>(&item.clave_publica_hex)?;
            let clave_publica = ClavePublicaEd25519::desde_bytes(pk_bytes)?;
            let huella_sha256 = hash_sha256(clave_publica.como_bytes()).a_hex();
            let emitido_en = Instante::desde_epoch_ms(item.emitido_en_ms)?;
            emisores.insert(
                item.emisor_id.clone(),
                EmisorConfiable {
                    emisor_id: item.emisor_id,
                    etiqueta: item.etiqueta,
                    clave_publica,
                    huella_sha256,
                    activo: item.activo,
                    emitido_en,
                },
            );
        }
        Ok(Self {
            emisores,
            secuencia_revocaciones: doc.secuencia_revocaciones,
            licencias_revocadas: doc.licencias_revocadas.into_iter().collect(),
            emisores_revocados: doc.emisores_revocados.into_iter().collect(),
            dispositivos_revocados: doc
                .dispositivos_revocados
                .into_iter()
                .map(|d| d.to_ascii_lowercase())
                .collect(),
            ventana_frescura_ms: VENTANA_FRESCURA_SOLICITUD_MS,
        })
    }

    /// Construye un directorio programáticamente a partir de emisores públicos validados.
    #[must_use]
    pub fn con_emisores(lista: Vec<EmisorConfiable>) -> Self {
        let mut emisores = BTreeMap::new();
        for e in lista {
            emisores.insert(e.emisor_id.clone(), e);
        }
        Self {
            emisores,
            secuencia_revocaciones: 0,
            licencias_revocadas: BTreeSet::new(),
            emisores_revocados: BTreeSet::new(),
            dispositivos_revocados: BTreeSet::new(),
            ventana_frescura_ms: VENTANA_FRESCURA_SOLICITUD_MS,
        }
    }

    /// Serializa el directorio actual a JSON canónico para persistencia local.
    pub fn a_json(&self) -> AppResult<String> {
        let doc = DirectorioJson {
            version: 1,
            descripcion: "TrustDirectory VXPM".to_owned(),
            emisores: self
                .emisores
                .values()
                .map(|e| EmisorJson {
                    emisor_id: e.emisor_id.clone(),
                    etiqueta: e.etiqueta.clone(),
                    clave_publica_hex: Hex::codificar(e.clave_publica.como_bytes()),
                    activo: e.activo,
                    emitido_en_ms: e.emitido_en.epoch_ms(),
                })
                .collect(),
            secuencia_revocaciones: self.secuencia_revocaciones,
            licencias_revocadas: self.licencias_revocadas.iter().cloned().collect(),
            emisores_revocados: self.emisores_revocados.iter().cloned().collect(),
            dispositivos_revocados: self.dispositivos_revocados.iter().cloned().collect(),
        };
        serde_json::to_string_pretty(&doc).map_err(|_| VXPMError::LicenciaFormatoInvalido)
    }

    /// Ajusta la ventana de frescura para solicitudes de licencia (debe ser `> 0`).
    pub fn con_ventana_frescura_ms(mut self, ms: i64) -> AppResult<Self> {
        if ms <= 0 {
            return Err(VXPMError::LicenciaFormatoInvalido);
        }
        self.ventana_frescura_ms = ms;
        Ok(self)
    }

    /// Busca un emisor activo y no revocado por `emisor_id`.
    pub fn obtener_emisor_valido(&self, emisor_id: &str) -> AppResult<&EmisorConfiable> {
        if self.emisores_revocados.contains(emisor_id) {
            return Err(VXPMError::LicenciaRevocada);
        }
        let emisor = self
            .emisores
            .get(emisor_id)
            .ok_or(VXPMError::LicenciaEmisorNoConfiable)?;
        if !emisor.activo {
            return Err(VXPMError::LicenciaRevocada);
        }
        Ok(emisor)
    }

    /// Indica si una licencia `lic_id` está revocada.
    #[must_use]
    pub fn licencia_esta_revocada(&self, lic_id: &str) -> bool {
        self.licencias_revocadas.contains(lic_id)
    }

    /// Indica si un `DeviceId` (hex) está revocado (`SEC-11`).
    #[must_use]
    pub fn dispositivo_esta_revocado(&self, device_id_hex: &str) -> bool {
        self.dispositivos_revocados
            .contains(&device_id_hex.trim().to_ascii_lowercase())
    }

    /// Número de secuencia actual de la lista de revocaciones aplicada.
    #[must_use]
    pub const fn secuencia_revocaciones(&self) -> u64 {
        self.secuencia_revocaciones
    }

    /// Verifica la firma `Ed25519` y aplica una [`ListaRevocaciones`] (`LIC-07`, `SEC-11`).
    ///
    /// Rechaza listas firmadas por emisores no confiables/revocados o con `secuencia` inferior
    /// a la ya aplicada (protección contra *rollback*). Si `secuencia` coincide, devuelve
    /// `Ok(false)` (idempotente).
    pub fn aplicar_lista_revocaciones(&mut self, lista: &ListaRevocaciones) -> AppResult<bool> {
        let emisor = self.obtener_emisor_valido(&lista.payload.emisor_id)?;
        let aad = lista.payload.aad_canonico()?;
        Signer::verify(&emisor.clave_publica, &aad, &lista.firma)
            .map_err(|_| VXPMError::LicenciaFirmaInvalida)?;

        if lista.payload.secuencia < self.secuencia_revocaciones {
            return Err(VXPMError::LicenciaRevocada);
        }
        if lista.payload.secuencia == self.secuencia_revocaciones {
            return Ok(false);
        }

        self.secuencia_revocaciones = lista.payload.secuencia;
        for lic in &lista.payload.licencias_revocadas {
            self.licencias_revocadas.insert(lic.clone());
        }
        for em in &lista.payload.emisores_revocados {
            self.emisores_revocados.insert(em.clone());
        }
        for disp in &lista.payload.dispositivos_revocados {
            self.dispositivos_revocados
                .insert(disp.trim().to_ascii_lowercase());
        }
        Ok(true)
    }

    /// Verifica que una solicitud creada en `creada_en` esté dentro de la ventana de frescura
    /// respecto a `ahora` (`LIC-07`, `ARQ-07`).
    pub fn verificar_frescura_solicitud(
        &self,
        creada_en: Instante,
        ahora: Instante,
    ) -> AppResult<()> {
        let edad_ms = ahora.diferencia_ms(creada_en)?;
        if edad_ms < -TOLERANCIA_FUTURO_MS || edad_ms > self.ventana_frescura_ms {
            return Err(VXPMError::LicenciaSolicitudCaducada);
        }
        Ok(())
    }
}

/// Construye un [`EmisorConfiable`] calculando automáticamente su huella `SHA-256`.
#[must_use]
pub fn crear_emisor_confiable(
    emisor_id: &str,
    etiqueta: &str,
    clave_publica: ClavePublicaEd25519,
    emitido_en: Instante,
) -> EmisorConfiable {
    EmisorConfiable {
        emisor_id: emisor_id.to_owned(),
        etiqueta: etiqueta.to_owned(),
        huella_sha256: hash_sha256(clave_publica.como_bytes()).a_hex(),
        clave_publica,
        activo: true,
        emitido_en,
    }
}
