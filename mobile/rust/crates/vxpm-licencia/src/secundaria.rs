// LIC-09, LIC-17, USR-09, SEC-11, RUST-05
//! Verificador de `SubToken` para dispositivos secundarios (`VerificadorPermisoSecundaria`).
//!
//! Según la resolución `LIC-17` / `USR-09` (2026-12-06, `docs/decisiones.md`):
//! la licencia del principal cubre a **todas** las secundarias; las secundarias **no** necesitan
//! licencia comercial propia, pero sí un `SubToken` válido emitido y firmado por el principal
//! vinculado a su `DeviceId` y a su `local_id` asignado (`LIC-09`).

use vxpm_core::{
    normalizar_permisos, parsear_permiso, AppResult, Clock, LocalId, VXPMError,
};
use vxpm_crypto::{ClavePublicaEd25519, Signer};

use crate::codec::SubToken;
use crate::dispositivo::DeviceId;
use crate::trust::TrustDirectory;

/// Permiso verificado y vigente de una secundaria.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermisoSecundariaVerificado {
    /// Identificador del `SubToken`.
    pub token_id: String,
    /// Licencia del principal que respalda a esta secundaria (`LIC-17`).
    pub principal_lic_id: String,
    /// Local único asignado (`LOC-05`).
    pub local_id: LocalId,
    /// Módulos canónicos habilitados: `administration`, `management`, `sales`, `monitoring`.
    pub permisos: Vec<String>,
}

impl PermisoSecundariaVerificado {
    /// Indica si incluye un módulo canónico o su alias legacy.
    #[must_use]
    pub fn tiene_permiso(&self, codigo: &str) -> bool {
        parsear_permiso(codigo).is_some_and(|permiso| {
            self.permisos
                .iter()
                .any(|actual| parsear_permiso(actual) == Some(permiso))
        })
    }
}

/// Verifica un [`SubToken`] de secundaria sin necesidad de red (`LIC-09`, `ARQ-05`).
pub struct VerificadorPermisoSecundaria;

impl VerificadorPermisoSecundaria {
    /// Verifica firma `Ed25519` del principal, coincidencia de `DeviceId`, `local_id`, vigencia
    /// temporal y ausencia en listas de revocación (`LIC-09`, `SEC-11`).
    pub fn verificar(
        token: &SubToken,
        clave_publica_principal: &ClavePublicaEd25519,
        secundaria_actual: &DeviceId,
        local_esperado: &LocalId,
        directorio: &TrustDirectory,
        reloj: &dyn Clock,
    ) -> AppResult<PermisoSecundariaVerificado> {
        let ahora = reloj.ahora();
        let aad = token.payload.aad_canonico()?;
        Signer::verify(clave_publica_principal, &aad, &token.firma)
            .map_err(|_| VXPMError::SubTokenInvalido)?;

        if &token.payload.secundaria_device_id != secundaria_actual {
            return Err(VXPMError::SubTokenInvalido);
        }
        if &token.payload.local_id != local_esperado {
            return Err(VXPMError::LocalNoAsignado);
        }
        if ahora >= token.payload.vence_en {
            return Err(VXPMError::SubTokenInvalido);
        }
        if directorio.licencia_esta_revocada(&token.payload.principal_lic_id)
            || directorio.dispositivo_esta_revocado(secundaria_actual.as_str())
            || directorio.dispositivo_esta_revocado(token.payload.principal_device_id.as_str())
        {
            return Err(VXPMError::LicenciaRevocada);
        }

        let permisos = normalizar_permisos(&token.payload.permisos)
            .map_err(|_| VXPMError::SubTokenInvalido)?;
        Ok(PermisoSecundariaVerificado {
            token_id: token.payload.token_id.clone(),
            principal_lic_id: token.payload.principal_lic_id.clone(),
            local_id: token.payload.local_id.clone(),
            permisos,
        })
    }

    /// Comprueba si una secundaria sin `SubToken` puede operar (siempre devuelve error `LIC-09`).
    pub fn exigir_token(token: Option<&SubToken>) -> AppResult<&SubToken> {
        token.ok_or(VXPMError::SubTokenInvalido)
    }
}
