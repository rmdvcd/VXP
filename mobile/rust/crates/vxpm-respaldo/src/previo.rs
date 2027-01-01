// BKP-08, SEC-09, RUST-06
//! `RespaldoPrevio` automático antes de instalar una actualización de `VXPM`.

use std::path::{Path, PathBuf};

use vxpm_core::{AppResult, Clock, Rol, VXPMError};
use vxpm_crypto::ParametrosKdf;
use vxpm_data::{BaseDatos, ClaveBaseDatos};

use crate::formato::{OpcionesExportacion, PoliticaContrasena, TAMANO_CHUNK_POR_DEFECTO};
use crate::instantanea::{exportar_base_datos, importar_en_archivo_sqlcipher, ResultadoRespaldo};

/// Manejador del respaldo automático previo a una actualización (`BKP-08`, `SEC-09`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RespaldoPrevio {
    /// Ruta en disco del archivo `.vxpm` generado antes de actualizar.
    pub ruta_archivo: PathBuf,
    /// Metadatos del respaldo creado.
    pub resultado: ResultadoRespaldo,
}

impl RespaldoPrevio {
    /// Crea un respaldo cifrado automático en `directorio_respaldos` antes de actualizar.
    pub fn crear_antes_de_actualizar(
        bd: &BaseDatos,
        directorio_respaldos: &Path,
        version_actual: &str,
        contrasena_respaldo: &str,
        parametros_kdf: ParametrosKdf,
        reloj: &dyn Clock,
    ) -> AppResult<Self> {
        std::fs::create_dir_all(directorio_respaldos).map_err(|_| VXPMError::AlmacenIo)?;
        let ahora = reloj.ahora();
        let fecha = ahora.fecha_iso_havana()?;
        let nombre = format!(
            "respaldo-previo-v{version_actual}-{fecha}-{}.vxpm",
            ahora.epoch_ms()
        );
        let opciones = OpcionesExportacion {
            politica: PoliticaContrasena::con_contrasena(contrasena_respaldo),
            parametros_kdf,
            tamano_chunk: TAMANO_CHUNK_POR_DEFECTO,
            version_app: version_actual.to_owned(),
            creado_en: ahora,
        };
        let (bytes, resultado) =
            exportar_base_datos(bd, Rol::Principal, &nombre, &opciones, None, |_| {})?;
        let ruta_archivo = directorio_respaldos.join(&resultado.nombre_archivo);
        std::fs::write(&ruta_archivo, &bytes).map_err(|_| VXPMError::AlmacenIo)?;
        Ok(Self {
            ruta_archivo,
            resultado,
        })
    }

    /// Restaura la base de datos en `ruta_bd` si la actualización falló (`BKP-08`, `SEC-09`).
    /// Regla `SEC-09` (aprendizaje VXPM): el respaldo previo a actualizar se conserva
    /// como punto de recuperación explícito y nunca debe auto-importarse sobre una base migrada.
    #[must_use]
    pub fn requiere_recuperacion_explicita(&self) -> bool {
        true
    }

    /// Restaura el respaldo previo sobre `ruta_bd` cuando la actualización falló (`BKP-08`, `SEC-09`).
    pub fn restaurar_si_fallo(
        &self,
        ruta_bd: &Path,
        clave_bd: &ClaveBaseDatos,
        contrasena_respaldo: &str,
        reloj: &dyn Clock,
    ) -> AppResult<ResultadoRespaldo> {
        let bytes = std::fs::read(&self.ruta_archivo).map_err(|_| VXPMError::AlmacenIo)?;
        importar_en_archivo_sqlcipher(
            ruta_bd,
            clave_bd,
            &bytes,
            &self.resultado.nombre_archivo,
            Some(contrasena_respaldo),
            reloj,
            None,
            |_| {},
        )
    }
}
