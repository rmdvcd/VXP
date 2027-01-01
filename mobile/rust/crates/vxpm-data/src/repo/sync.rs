// DB-16, DB-18, LOC-08, SYN-07, USR-06, USR-07, RUST-03
//! Repositorio de bandeja de comandos `sync_comando` (con dedupe por huella) y `vinculacion`.

use rusqlite::{params, Connection, OptionalExtension as _, Row};
use vxpm_core::{AppResult, DispositivoId, EntidadId, Instante, LocalId, VXPMError};
use vxpm_domain::model::{ComandoSync, EstadoComandoSync, HuellaComando, Vinculacion};

use crate::error_sql::mapear_error;
use crate::repo::{rol_a_sql, sql_a_rol};

/// Repositorio de [`ComandoSync`] y [`Vinculacion`] (`DB-16`, `DB-18`).
#[derive(Clone, Copy)]
pub struct SyncRepo<'a> {
    conn: &'a Connection,
}

impl<'a> SyncRepo<'a> {
    #[must_use]
    pub(crate) const fn nuevo(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// Encola un comando solo si su `huella` `SHA-256` no existe todavía (`DB-16`, `SYN-07`).
    ///
    /// Devuelve `Ok(true)` si se insertó y `Ok(false)` si ya existía (deduplicado).
    pub fn encolar_si_nuevo(&self, comando: &ComandoSync) -> AppResult<bool> {
        let filas = self
            .conn
            .execute(
                "INSERT INTO sync_comando \
                 (id, huella, local_id, origen, payload, estado, intentos) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) \
                 ON CONFLICT(huella) DO NOTHING",
                params![
                    comando.id().as_str(),
                    comando.huella().as_str(),
                    comando.local_id().as_str(),
                    comando.origen().as_str(),
                    comando.payload(),
                    estado_a_sql(comando.estado()),
                    i64::from(comando.intentos()),
                ],
            )
            .map_err(|e| mapear_error(&e, "sync_comando"))?;
        Ok(filas == 1)
    }

    /// Obtiene un comando por `id` dentro de `local_id`.
    pub fn obtener_comando(
        &self,
        local_id: &LocalId,
        id: &EntidadId,
    ) -> AppResult<Option<ComandoSync>> {
        let fila = self
            .conn
            .query_row(
                "SELECT id, huella, local_id, origen, payload, estado, intentos \
                 FROM sync_comando WHERE local_id = ?1 AND id = ?2",
                params![local_id.as_str(), id.as_str()],
                extraer_fila_comando,
            )
            .optional()
            .map_err(|e| mapear_error(&e, "sync_comando"))?;
        fila.map(construir_comando).transpose()
    }

    /// Lista los comandos de `local_id` filtrados por `estado` en orden FIFO (`rowid ASC`).
    pub fn listar_comandos_por_estado(
        &self,
        local_id: &LocalId,
        estado: EstadoComandoSync,
    ) -> AppResult<Vec<ComandoSync>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, huella, local_id, origen, payload, estado, intentos \
                 FROM sync_comando WHERE local_id = ?1 AND estado = ?2 \
                 ORDER BY rowid ASC",
            )
            .map_err(|e| mapear_error(&e, "sync_comando"))?;
        let filas = stmt
            .query_map(
                params![local_id.as_str(), estado_a_sql(estado)],
                extraer_fila_comando,
            )
            .map_err(|e| mapear_error(&e, "sync_comando"))?;
        let mut salida = Vec::new();
        for item in filas {
            salida.push(construir_comando(
                item.map_err(|e| mapear_error(&e, "sync_comando"))?,
            )?);
        }
        Ok(salida)
    }

    /// Obtiene un comando por su `huella` `SHA-256` única (`SYN-07`).
    pub fn obtener_comando_por_huella(
        &self,
        huella: &HuellaComando,
    ) -> AppResult<Option<ComandoSync>> {
        let fila = self
            .conn
            .query_row(
                "SELECT id, huella, local_id, origen, payload, estado, intentos \
                 FROM sync_comando WHERE huella = ?1",
                params![huella.as_str()],
                extraer_fila_comando,
            )
            .optional()
            .map_err(|e| mapear_error(&e, "sync_comando"))?;
        fila.map(construir_comando).transpose()
    }

    /// Lista comandos en orden FIFO opcionalmente filtrados por `local_id` y/o `estado`.
    pub fn listar_comandos(
        &self,
        local_id: Option<&LocalId>,
        estado: Option<EstadoComandoSync>,
    ) -> AppResult<Vec<ComandoSync>> {
        let mut salida = Vec::new();
        match (local_id, estado) {
            (Some(loc), Some(est)) => return self.listar_comandos_por_estado(loc, est),
            (Some(loc), None) => {
                let mut stmt = self
                    .conn
                    .prepare(
                        "SELECT id, huella, local_id, origen, payload, estado, intentos \
                         FROM sync_comando WHERE local_id = ?1 ORDER BY rowid ASC",
                    )
                    .map_err(|e| mapear_error(&e, "sync_comando"))?;
                let filas = stmt
                    .query_map(params![loc.as_str()], extraer_fila_comando)
                    .map_err(|e| mapear_error(&e, "sync_comando"))?;
                for item in filas {
                    salida.push(construir_comando(
                        item.map_err(|e| mapear_error(&e, "sync_comando"))?,
                    )?);
                }
            }
            (None, Some(est)) => {
                let mut stmt = self
                    .conn
                    .prepare(
                        "SELECT id, huella, local_id, origen, payload, estado, intentos \
                         FROM sync_comando WHERE estado = ?1 ORDER BY rowid ASC",
                    )
                    .map_err(|e| mapear_error(&e, "sync_comando"))?;
                let filas = stmt
                    .query_map(params![estado_a_sql(est)], extraer_fila_comando)
                    .map_err(|e| mapear_error(&e, "sync_comando"))?;
                for item in filas {
                    salida.push(construir_comando(
                        item.map_err(|e| mapear_error(&e, "sync_comando"))?,
                    )?);
                }
            }
            (None, None) => {
                let mut stmt = self
                    .conn
                    .prepare(
                        "SELECT id, huella, local_id, origen, payload, estado, intentos \
                         FROM sync_comando ORDER BY rowid ASC",
                    )
                    .map_err(|e| mapear_error(&e, "sync_comando"))?;
                let filas = stmt
                    .query_map([], extraer_fila_comando)
                    .map_err(|e| mapear_error(&e, "sync_comando"))?;
                for item in filas {
                    salida.push(construir_comando(
                        item.map_err(|e| mapear_error(&e, "sync_comando"))?,
                    )?);
                }
            }
        }
        Ok(salida)
    }

    /// Actualiza `estado` e `intentos` de un comando existente dentro de su `local_id`.
    pub fn actualizar_estado_comando(&self, comando: &ComandoSync) -> AppResult<()> {
        let filas = self
            .conn
            .execute(
                "UPDATE sync_comando SET estado = ?3, intentos = ?4 \
                 WHERE local_id = ?1 AND id = ?2",
                params![
                    comando.local_id().as_str(),
                    comando.id().as_str(),
                    estado_a_sql(comando.estado()),
                    i64::from(comando.intentos()),
                ],
            )
            .map_err(|e| mapear_error(&e, "sync_comando"))?;
        if filas == 0 {
            return Err(VXPMError::NoEncontrado {
                entidad: "sync_comando".to_owned(),
            });
        }
        Ok(())
    }

    /// Registra una vinculación de dispositivo con `dispositivo_id` único (`DB-18`).
    pub fn guardar_vinculacion(&self, vinculacion: &Vinculacion) -> AppResult<()> {
        self.conn
            .execute(
                "INSERT INTO vinculacion \
                 (id, rol, local_id, dispositivo_id, clave_publica, creado_en, revocada_en) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    vinculacion.id().as_str(),
                    rol_a_sql(vinculacion.rol()),
                    vinculacion.local_id().as_str(),
                    vinculacion.dispositivo_id().as_str(),
                    vinculacion.clave_publica_hex(),
                    vinculacion.creado_en().epoch_ms(),
                    vinculacion.revocada_en().map(Instante::epoch_ms),
                ],
            )
            .map_err(|e| mapear_error(&e, "vinculacion"))?;
        Ok(())
    }

    /// Busca una vinculación por `dispositivo_id`.
    pub fn obtener_vinculacion_por_dispositivo(
        &self,
        dispositivo_id: &DispositivoId,
    ) -> AppResult<Option<Vinculacion>> {
        let fila = self
            .conn
            .query_row(
                "SELECT id, rol, local_id, dispositivo_id, clave_publica, creado_en, revocada_en \
                 FROM vinculacion WHERE dispositivo_id = ?1",
                params![dispositivo_id.as_str()],
                extraer_fila_vinculacion,
            )
            .optional()
            .map_err(|e| mapear_error(&e, "vinculacion"))?;
        fila.map(construir_vinculacion).transpose()
    }

    /// Lista las vinculaciones asociadas a `local_id` (`USR-06`).
    pub fn listar_vinculaciones(
        &self,
        local_id: &LocalId,
        solo_activas: bool,
    ) -> AppResult<Vec<Vinculacion>> {
        let sql = if solo_activas {
            "SELECT id, rol, local_id, dispositivo_id, clave_publica, creado_en, revocada_en \
             FROM vinculacion WHERE local_id = ?1 AND revocada_en IS NULL \
             ORDER BY creado_en ASC, id ASC"
        } else {
            "SELECT id, rol, local_id, dispositivo_id, clave_publica, creado_en, revocada_en \
             FROM vinculacion WHERE local_id = ?1 ORDER BY creado_en ASC, id ASC"
        };
        let mut stmt = self
            .conn
            .prepare(sql)
            .map_err(|e| mapear_error(&e, "vinculacion"))?;
        let filas = stmt
            .query_map(params![local_id.as_str()], extraer_fila_vinculacion)
            .map_err(|e| mapear_error(&e, "vinculacion"))?;
        let mut salida = Vec::new();
        for item in filas {
            salida.push(construir_vinculacion(
                item.map_err(|e| mapear_error(&e, "vinculacion"))?,
            )?);
        }
        Ok(salida)
    }

    /// Revoca una vinculación activa dentro de `local_id` (`USR-07`).
    pub fn revocar_vinculacion(
        &self,
        local_id: &LocalId,
        dispositivo_id: &DispositivoId,
        en: Instante,
    ) -> AppResult<()> {
        let existente = self
            .obtener_vinculacion_por_dispositivo(dispositivo_id)?
            .filter(|v| v.local_id() == local_id)
            .ok_or_else(|| VXPMError::NoEncontrado {
                entidad: "vinculacion".to_owned(),
            })?;
        let revocada = existente.revocar(en)?;
        let rev_ms = revocada
            .revocada_en()
            .map(Instante::epoch_ms)
            .ok_or(VXPMError::BaseDatosError)?;
        self.conn
            .execute(
                "UPDATE vinculacion SET revocada_en = ?3 \
                 WHERE local_id = ?1 AND dispositivo_id = ?2",
                params![local_id.as_str(), dispositivo_id.as_str(), rev_ms],
            )
            .map_err(|e| mapear_error(&e, "vinculacion"))?;
        Ok(())
    }

    /// Lista todas las vinculaciones del negocio across locales (**solo `Principal`**, `DB-18`, `UI-11`).
    pub fn listar_todas_vinculaciones(&self, solo_activas: bool) -> AppResult<Vec<Vinculacion>> {
        let sql = if solo_activas {
            "SELECT id, rol, local_id, dispositivo_id, clave_publica, creado_en, revocada_en \
             FROM vinculacion WHERE revocada_en IS NULL \
             ORDER BY creado_en ASC, id ASC"
        } else {
            "SELECT id, rol, local_id, dispositivo_id, clave_publica, creado_en, revocada_en \
             FROM vinculacion ORDER BY creado_en ASC, id ASC"
        };
        let mut stmt = self
            .conn
            .prepare(sql)
            .map_err(|e| mapear_error(&e, "vinculacion"))?;
        let filas = stmt
            .query_map([], extraer_fila_vinculacion)
            .map_err(|e| mapear_error(&e, "vinculacion"))?;
        let mut salida = Vec::new();
        for item in filas {
            salida.push(construir_vinculacion(
                item.map_err(|e| mapear_error(&e, "vinculacion"))?,
            )?);
        }
        Ok(salida)
    }

    /// Reasigna el local de una vinculación activa (`USR-06`).
    pub fn reasignar_local_vinculacion(
        &self,
        dispositivo_id: &DispositivoId,
        nuevo_local_id: &LocalId,
    ) -> AppResult<Vinculacion> {
        let existente = self
            .obtener_vinculacion_por_dispositivo(dispositivo_id)?
            .ok_or_else(|| VXPMError::NoEncontrado {
                entidad: "vinculacion".to_owned(),
            })?;
        if !existente.esta_activa() {
            return Err(VXPMError::AccesoRevocado);
        }
        self.conn
            .execute(
                "UPDATE vinculacion SET local_id = ?2 \
                 WHERE dispositivo_id = ?1 AND revocada_en IS NULL",
                params![dispositivo_id.as_str(), nuevo_local_id.as_str()],
            )
            .map_err(|e| mapear_error(&e, "vinculacion"))?;
        self.obtener_vinculacion_por_dispositivo(dispositivo_id)?
            .ok_or_else(|| VXPMError::NoEncontrado {
                entidad: "vinculacion".to_owned(),
            })
    }
}

type FilaComando = (String, String, String, String, String, String, i64);

fn extraer_fila_comando(fila: &Row<'_>) -> rusqlite::Result<FilaComando> {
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

fn construir_comando(fila: FilaComando) -> AppResult<ComandoSync> {
    let (id, huella, loc_id, origen, payload, estado_s, intentos_i64) = fila;
    let intentos = u32::try_from(intentos_i64).map_err(|_| VXPMError::BaseDatosError)?;
    ComandoSync::reconstruir(
        EntidadId::parsear(id)?,
        HuellaComando::parsear(&huella)?,
        LocalId::parsear(loc_id)?,
        DispositivoId::parsear(origen)?,
        &payload,
        sql_a_estado(&estado_s)?,
        intentos,
    )
}

type FilaVinculacion = (String, String, String, String, String, i64, Option<i64>);

fn extraer_fila_vinculacion(fila: &Row<'_>) -> rusqlite::Result<FilaVinculacion> {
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

fn construir_vinculacion(fila: FilaVinculacion) -> AppResult<Vinculacion> {
    let (id, rol_s, loc_id, disp_id, pk_hex, creado_ms, rev_ms) = fila;
    Vinculacion::reconstruir(
        EntidadId::parsear(id)?,
        sql_a_rol(&rol_s)?,
        LocalId::parsear(loc_id)?,
        DispositivoId::parsear(disp_id)?,
        &pk_hex,
        Instante::desde_epoch_ms(creado_ms)?,
        rev_ms.map(Instante::desde_epoch_ms).transpose()?,
    )
}

const fn estado_a_sql(estado: EstadoComandoSync) -> &'static str {
    match estado {
        EstadoComandoSync::Pendiente => "PENDIENTE",
        EstadoComandoSync::Enviado => "ENVIADO",
        EstadoComandoSync::Aplicado => "APLICADO",
        EstadoComandoSync::Rechazado => "RECHAZADO",
    }
}

fn sql_a_estado(valor: &str) -> AppResult<EstadoComandoSync> {
    match valor {
        "PENDIENTE" => Ok(EstadoComandoSync::Pendiente),
        "ENVIADO" => Ok(EstadoComandoSync::Enviado),
        "APLICADO" => Ok(EstadoComandoSync::Aplicado),
        "RECHAZADO" => Ok(EstadoComandoSync::Rechazado),
        _ => Err(VXPMError::BaseDatosError),
    }
}
