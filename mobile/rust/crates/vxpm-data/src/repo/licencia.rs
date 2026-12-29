// DB-19, LIC-03, LIC-04, RUST-03
//! Repositorio *append-only* del historial de estados de licencia local (`LicenciaRepo`).

use vxpm_core::{AppResult, EntidadId, Instante};
use vxpm_domain::model::{EstadoLicenciaLocal, RegistroLicenciaLocal, TipoLicencia};
use rusqlite::{params, Connection, OptionalExtension as _, Row};

use crate::error_sql::mapear_error;

/// Repositorio *append-only* de [`RegistroLicenciaLocal`] (`DB-19`).
#[derive(Clone, Copy)]
pub struct LicenciaRepo<'a> {
    conn: &'a Connection,
}

impl<'a> LicenciaRepo<'a> {
    #[must_use]
    pub(crate) const fn nuevo(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// Registra una nueva transición de estado de licencia (nunca sobreescribe anteriores).
    pub fn registrar_estado(&self, registro: &RegistroLicenciaLocal) -> AppResult<()> {
        self.conn
            .execute(
                "INSERT INTO licencia_local \
                 (id, estado, tipo, vence, lic_id, huella_emisor, actualizado_en) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    registro.id().as_str(),
                    registro.estado().codigo(),
                    registro.tipo().map(TipoLicencia::codigo),
                    registro.vence().map(Instante::epoch_ms),
                    registro.lic_id(),
                    registro.huella_emisor(),
                    registro.actualizado_en().epoch_ms(),
                ],
            )
            .map_err(|e| mapear_error(&e, "licencia_local"))?;
        Ok(())
    }

    /// Devuelve el estado de licencia más reciente persistido.
    pub fn obtener_actual(&self) -> AppResult<Option<RegistroLicenciaLocal>> {
        let fila = self
            .conn
            .query_row(
                "SELECT id, estado, tipo, vence, lic_id, huella_emisor, actualizado_en \
                 FROM licencia_local ORDER BY actualizado_en DESC, rowid DESC LIMIT 1",
                [],
                extraer_fila_licencia,
            )
            .optional()
            .map_err(|e| mapear_error(&e, "licencia_local"))?;
        fila.map(construir_licencia).transpose()
    }

    /// Lista el historial completo *append-only* del más reciente al más antiguo.
    pub fn listar_historial(&self) -> AppResult<Vec<RegistroLicenciaLocal>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, estado, tipo, vence, lic_id, huella_emisor, actualizado_en \
                 FROM licencia_local ORDER BY actualizado_en DESC, rowid DESC",
            )
            .map_err(|e| mapear_error(&e, "licencia_local"))?;
        let filas = stmt
            .query_map([], extraer_fila_licencia)
            .map_err(|e| mapear_error(&e, "licencia_local"))?;
        let mut salida = Vec::new();
        for item in filas {
            salida.push(construir_licencia(
                item.map_err(|e| mapear_error(&e, "licencia_local"))?,
            )?);
        }
        Ok(salida)
    }
}

type FilaLicencia = (
    String,
    String,
    Option<String>,
    Option<i64>,
    Option<String>,
    Option<String>,
    i64,
);

fn extraer_fila_licencia(fila: &Row<'_>) -> rusqlite::Result<FilaLicencia> {
    Ok((
        fila.get(0)?,
        fila.get(1)?,
        fila.get(2)?,
        fila.get(3)?,
        fila.get(4)?,
        fila.get(5)?,
        fila.get(6)?,
    ))
}

fn construir_licencia(fila: FilaLicencia) -> AppResult<RegistroLicenciaLocal> {
    let (id, estado_s, tipo_s, vence_ms, lic_id, huella, act_ms) = fila;
    RegistroLicenciaLocal::nuevo(
        EntidadId::parsear(id)?,
        EstadoLicenciaLocal::desde_codigo(&estado_s)?,
        tipo_s
            .as_deref()
            .map(TipoLicencia::desde_codigo)
            .transpose()?,
        vence_ms.map(Instante::desde_epoch_ms).transpose()?,
        lic_id.as_deref(),
        huella.as_deref(),
        Instante::desde_epoch_ms(act_ms)?,
    )
}
