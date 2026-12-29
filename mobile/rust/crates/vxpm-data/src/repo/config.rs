// RUST-03, LOC-03
//! Repositorio clave-valor de configuración local del dispositivo (`ConfigRepo`).

use vxpm_core::{AppResult, LocalId, VXPMError, NegocioId};
use rusqlite::{params, Connection, OptionalExtension as _};

use crate::error_sql::mapear_error;

const CLAVE_LOCAL_ACTIVO: &str = "local_activo_id";
const CLAVE_NEGOCIO_ID: &str = "negocio_id";

/// Repositorio de preferencias locales persistidas en `SQLCipher` (`RUST-03`, `LOC-03`).
#[derive(Clone, Copy)]
pub struct ConfigRepo<'a> {
    conn: &'a Connection,
}

impl<'a> ConfigRepo<'a> {
    #[must_use]
    pub(crate) const fn nuevo(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// Inserta o actualiza una entrada de configuración.
    pub fn establecer(&self, clave: &str, valor: &str) -> AppResult<()> {
        let limpia = clave.trim();
        if limpia.is_empty() {
            return Err(VXPMError::CampoVacio {
                campo: "clave de configuración".to_owned(),
            });
        }
        self.conn
            .execute(
                "INSERT INTO configuracion (clave, valor) VALUES (?1, ?2) \
                 ON CONFLICT(clave) DO UPDATE SET valor = excluded.valor",
                params![limpia, valor],
            )
            .map_err(|e| mapear_error(&e, "configuracion"))?;
        Ok(())
    }

    /// Recupera el valor de una clave si existe.
    pub fn obtener(&self, clave: &str) -> AppResult<Option<String>> {
        self.conn
            .query_row(
                "SELECT valor FROM configuracion WHERE clave = ?1",
                params![clave.trim()],
                |f| f.get(0),
            )
            .optional()
            .map_err(|e| mapear_error(&e, "configuracion"))
    }

    /// Elimina una clave de configuración (idempotente).
    pub fn eliminar(&self, clave: &str) -> AppResult<()> {
        self.conn
            .execute(
                "DELETE FROM configuracion WHERE clave = ?1",
                params![clave.trim()],
            )
            .map_err(|e| mapear_error(&e, "configuracion"))?;
        Ok(())
    }

    /// Obtiene el identificador estable del negocio sin inicializar una base nueva.
    pub fn obtener_id_negocio(&self) -> AppResult<Option<NegocioId>> {
        self.obtener(CLAVE_NEGOCIO_ID)?
            .map(NegocioId::parsear)
            .transpose()
    }

    /// Obtiene el identificador estable del negocio; lo crea solo para una base aún no inicializada.
    ///
    /// La identidad viaja dentro de la instantánea cifrada para distinguir el negocio completo
    /// de sus sucursales y validar futuras copias externas (`USR-01`, `BKP-10`).
    pub fn obtener_o_crear_id_negocio(&self) -> AppResult<NegocioId> {
        if let Some(id) = self.obtener_id_negocio()? {
            Ok(id)
        } else {
            let id = NegocioId::nuevo();
            self.establecer(CLAVE_NEGOCIO_ID, id.as_str())?;
            Ok(id)
        }
    }

    /// Persiste el identificador del local activo en el dispositivo (`LOC-03`).
    pub fn establecer_local_activo(&self, local_id: &LocalId) -> AppResult<()> {
        self.establecer(CLAVE_LOCAL_ACTIVO, local_id.as_str())
    }

    /// Recupera el local activo persistido si existe (`LOC-03`).
    pub fn obtener_local_activo(&self) -> AppResult<Option<LocalId>> {
        self.obtener(CLAVE_LOCAL_ACTIVO)?
            .map(LocalId::parsear)
            .transpose()
    }

    /// Lista todas las entradas clave-valor ordenadas alfabéticamente (`BKP-06`, `BKP-10`).
    pub fn listar_todas(&self) -> AppResult<Vec<(String, String)>> {
        let mut stmt = self
            .conn
            .prepare("SELECT clave, valor FROM configuracion ORDER BY clave ASC")
            .map_err(|e| mapear_error(&e, "configuracion"))?;
        let filas = stmt
            .query_map([], |f| Ok((f.get::<_, String>(0)?, f.get::<_, String>(1)?)))
            .map_err(|e| mapear_error(&e, "configuracion"))?;
        let mut salida = Vec::new();
        for item in filas {
            salida.push(item.map_err(|e| mapear_error(&e, "configuracion"))?);
        }
        Ok(salida)
    }
}
