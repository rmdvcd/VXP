// DB-19, LIC-03, LIC-04
//! Registro *append-only* de estados de licencia local y catálogo cerrado `TipoLicencia`.
//!
//! Catálogo confirmado por el dueño (`LIC-04`, 2026-12-06):
//! `MENSUAL`, `TRIMESTRAL`, `ANUAL`, `PERPETUA` y `Trial` de 15 días.

use vxpm_core::{AppResult, EntidadId, Hex, Instante, VXPMError};
use serde::{Deserialize, Serialize};

use crate::validacion::texto_opcional;

/// Duración oficial del período de prueba (`Trial`) en días (`LIC-04`).
pub const DURACION_TRIAL_DIAS: i64 = 15;

const MAX_LIC_ID: usize = 64;

/// Catálogo cerrado y versionado de tipos de licencia (`LIC-04`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TipoLicencia {
    /// Licencia de 30 días.
    Mensual,
    /// Licencia de 90 días.
    Trimestral,
    /// Licencia de 365 días.
    Anual,
    /// Licencia sin fecha de expiración.
    Perpetua,
}

impl TipoLicencia {
    /// Código textual canónico persistido en `SQLite` (`DB-19`).
    #[must_use]
    pub const fn codigo(self) -> &'static str {
        match self {
            Self::Mensual => "MENSUAL",
            Self::Trimestral => "TRIMESTRAL",
            Self::Anual => "ANUAL",
            Self::Perpetua => "PERPETUA",
        }
    }

    /// Parsea un código textual canónico.
    pub fn desde_codigo(codigo: &str) -> AppResult<Self> {
        match codigo {
            "MENSUAL" => Ok(Self::Mensual),
            "TRIMESTRAL" => Ok(Self::Trimestral),
            "ANUAL" => Ok(Self::Anual),
            "PERPETUA" => Ok(Self::Perpetua),
            _ => Err(VXPMError::IdentificadorInvalido {
                tipo: "tipo de licencia".to_owned(),
            }),
        }
    }
}

/// Estado persistido de la licencia local (`LIC-03`, `DB-19`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EstadoLicenciaLocal {
    /// Sin licencia ni período de prueba iniciado.
    None,
    /// En período de prueba activo (`DURACION_TRIAL_DIAS`).
    Trial,
    /// Período de prueba vencido.
    TrialExpired,
    /// Licencia temporal activa.
    Active,
    /// Licencia temporal vencida.
    Expired,
    /// Licencia perpetua activa (nunca bloquea, `LIC-11`).
    Perpetual,
    /// Licencia rechazada (firma inválida, revocada o de otro dispositivo).
    Rejected,
}

impl EstadoLicenciaLocal {
    /// Código textual canónico persistido en `SQLite` (`DB-19`).
    #[must_use]
    pub const fn codigo(self) -> &'static str {
        match self {
            Self::None => "NONE",
            Self::Trial => "TRIAL",
            Self::TrialExpired => "TRIAL_EXPIRED",
            Self::Active => "ACTIVE",
            Self::Expired => "EXPIRED",
            Self::Perpetual => "PERPETUAL",
            Self::Rejected => "REJECTED",
        }
    }

    /// Parsea un código textual canónico.
    pub fn desde_codigo(codigo: &str) -> AppResult<Self> {
        match codigo {
            "NONE" => Ok(Self::None),
            "TRIAL" => Ok(Self::Trial),
            "TRIAL_EXPIRED" => Ok(Self::TrialExpired),
            "ACTIVE" => Ok(Self::Active),
            "EXPIRED" => Ok(Self::Expired),
            "PERPETUAL" => Ok(Self::Perpetual),
            "REJECTED" => Ok(Self::Rejected),
            _ => Err(VXPMError::IdentificadorInvalido {
                tipo: "estado de licencia".to_owned(),
            }),
        }
    }
}

/// Asiento *append-only* en `licencia_local` (`DB-19`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegistroLicenciaLocal {
    id: EntidadId,
    estado: EstadoLicenciaLocal,
    tipo: Option<TipoLicencia>,
    vence: Option<Instante>,
    lic_id: Option<String>,
    huella_emisor: Option<String>,
    actualizado_en: Instante,
}

impl RegistroLicenciaLocal {
    /// Construye un registro de estado validando coherencia mínima y huella hexadecimal opcional.
    pub fn nuevo(
        id: EntidadId,
        estado: EstadoLicenciaLocal,
        tipo: Option<TipoLicencia>,
        vence: Option<Instante>,
        lic_id: Option<&str>,
        huella_emisor: Option<&str>,
        actualizado_en: Instante,
    ) -> AppResult<Self> {
        let lic_val = texto_opcional(lic_id, "identificador de licencia", MAX_LIC_ID)?;
        let huella_val = match huella_emisor.map(str::trim).filter(|s| !s.is_empty()) {
            Some(hex) => {
                let bytes = Hex::decodificar_fijo::<32>(hex)?;
                Some(Hex::codificar(&bytes))
            }
            None => None,
        };
        if matches!(
            estado,
            EstadoLicenciaLocal::Active | EstadoLicenciaLocal::Perpetual
        ) && lic_val.is_none()
        {
            return Err(VXPMError::CampoVacio {
                campo: "identificador de licencia".to_owned(),
            });
        }
        if estado == EstadoLicenciaLocal::Perpetual && tipo != Some(TipoLicencia::Perpetua) {
            return Err(VXPMError::IdentificadorInvalido {
                tipo: "tipo de licencia perpetua".to_owned(),
            });
        }
        Ok(Self {
            id,
            estado,
            tipo,
            vence,
            lic_id: lic_val,
            huella_emisor: huella_val,
            actualizado_en,
        })
    }

    /// Identificador del asiento.
    #[must_use]
    pub const fn id(&self) -> &EntidadId {
        &self.id
    }

    /// Estado registrado.
    #[must_use]
    pub const fn estado(&self) -> EstadoLicenciaLocal {
        self.estado
    }

    /// Tipo de licencia asociado, si aplica.
    #[must_use]
    pub const fn tipo(&self) -> Option<TipoLicencia> {
        self.tipo
    }

    /// Fecha UTC de vencimiento, si aplica (`None` en `Perpetual` o `None`).
    #[must_use]
    pub const fn vence(&self) -> Option<Instante> {
        self.vence
    }

    /// Identificador lógico de la licencia emitida.
    #[must_use]
    pub fn lic_id(&self) -> Option<&str> {
        self.lic_id.as_deref()
    }

    /// Huella `SHA-256` (64 hex) de la clave pública emisora en `TrustDirectory`.
    #[must_use]
    pub fn huella_emisor(&self) -> Option<&str> {
        self.huella_emisor.as_deref()
    }

    /// Instante UTC en que se registró el estado.
    #[must_use]
    pub const fn actualizado_en(&self) -> Instante {
        self.actualizado_en
    }
}
