// DB-08, DB-09, LOC-07, USR-08, RUST-03
//! Repositorio de turnos de caja (único abierto por local) y movimientos auditados (`TurnoRepo`).

use rusqlite::{params, Connection, OptionalExtension as _, Row};
use vxpm_core::{AppResult, Cup, EntidadId, Instante, LocalId, OperacionId, VXPMError};
use vxpm_domain::model::{
    ConteoCaja, EstadoTurno, MovimientoCaja, ResumenTurno, TipoMovimientoCaja, Turno,
};

use crate::error_sql::mapear_error;

/// Repositorio de [`Turno`] y [`MovimientoCaja`] (`DB-08`, `DB-09`, `USR-08`).
#[derive(Clone, Copy)]
pub struct TurnoRepo<'a> {
    conn: &'a Connection,
}

impl<'a> TurnoRepo<'a> {
    #[must_use]
    pub(crate) const fn nuevo(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// Abre un turno nuevo; el índice único parcial garantiza máximo 1 abierto por `local_id`.
    pub fn abrir(&self, turno: &Turno) -> AppResult<()> {
        if turno.estado() != EstadoTurno::Abierto {
            return Err(VXPMError::TurnoYaCerrado);
        }
        self.conn
            .execute(
                "INSERT INTO turno \
                 (id, local_id, estado, abierto_en, cierre_solicitado_en, cierre_solicitado_por, \
                  cerrado_en, abierto_por, cerrado_por, fondo_inicial, resumen_json, conteo_json) \
                 VALUES (?1, ?2, 'ABIERTO', ?3, NULL, NULL, NULL, ?4, NULL, ?5, NULL, NULL)",
                params![
                    turno.id().as_str(),
                    turno.local_id().as_str(),
                    turno.abierto_en().epoch_ms(),
                    turno.abierto_por(),
                    turno.fondo_inicial().centavos(),
                ],
            )
            .map_err(|e| mapear_error(&e, "turno"))?;
        Ok(())
    }

    /// Obtiene un turno por `id` dentro de `local_id`.
    pub fn obtener(&self, local_id: &LocalId, id: &EntidadId) -> AppResult<Option<Turno>> {
        let fila = self
            .conn
            .query_row(
                "SELECT id, local_id, estado, abierto_en, cierre_solicitado_en, \
                 cierre_solicitado_por, cerrado_en, abierto_por, cerrado_por, fondo_inicial, \
                 resumen_json, conteo_json \
                 FROM turno WHERE local_id = ?1 AND id = ?2",
                params![local_id.as_str(), id.as_str()],
                extraer_fila_turno,
            )
            .optional()
            .map_err(|e| mapear_error(&e, "turno"))?;
        fila.map(construir_turno).transpose()
    }

    /// Devuelve el turno actualmente abierto (o pendiente de confirmación de cierre) en `local_id`.
    pub fn obtener_abierto(&self, local_id: &LocalId) -> AppResult<Option<Turno>> {
        let fila = self
            .conn
            .query_row(
                "SELECT id, local_id, estado, abierto_en, cierre_solicitado_en, \
                 cierre_solicitado_por, cerrado_en, abierto_por, cerrado_por, fondo_inicial, \
                 resumen_json, conteo_json \
                 FROM turno WHERE local_id = ?1 AND cerrado_en IS NULL",
                params![local_id.as_str()],
                extraer_fila_turno,
            )
            .optional()
            .map_err(|e| mapear_error(&e, "turno"))?;
        fila.map(construir_turno).transpose()
    }

    /// Persiste una solicitud de cierre offline emitida por una secundaria (`USR-08`).
    pub fn solicitar_cierre_offline(&self, turno: &Turno) -> AppResult<()> {
        if turno.estado() != EstadoTurno::PendienteConfirmacionCierre {
            return Err(VXPMError::TurnoSinSolicitudCierre);
        }
        let resumen_json = serializar_opcional(turno.resumen())?;
        let conteo_json = serializar_opcional(turno.conteo())?;
        let sol_en = turno
            .cierre_solicitado_en()
            .map(Instante::epoch_ms)
            .ok_or(VXPMError::TurnoSinSolicitudCierre)?;
        let filas = self
            .conn
            .execute(
                "UPDATE turno \
                 SET estado = 'PENDIENTE_CIERRE', cierre_solicitado_en = ?3, \
                     cierre_solicitado_por = ?4, resumen_json = ?5, conteo_json = ?6 \
                 WHERE local_id = ?1 AND id = ?2 AND estado = 'ABIERTO'",
                params![
                    turno.local_id().as_str(),
                    turno.id().as_str(),
                    sol_en,
                    turno.cierre_solicitado_por(),
                    resumen_json,
                    conteo_json,
                ],
            )
            .map_err(|e| mapear_error(&e, "turno"))?;
        if filas == 0 {
            return Err(VXPMError::TurnoYaCerrado);
        }
        Ok(())
    }

    /// Persiste el cierre definitivo de un turno (directo o tras confirmación del Principal).
    pub fn cerrar(&self, turno: &Turno) -> AppResult<()> {
        if turno.estado() != EstadoTurno::Cerrado {
            return Err(VXPMError::BaseDatosError);
        }
        let cerrado_en = turno
            .cerrado_en()
            .map(Instante::epoch_ms)
            .ok_or(VXPMError::BaseDatosError)?;
        let resumen_json = serializar_opcional(turno.resumen())?;
        let conteo_json = serializar_opcional(turno.conteo())?;
        let filas = self
            .conn
            .execute(
                "UPDATE turno \
                 SET estado = 'CERRADO', cierre_solicitado_en = ?3, cierre_solicitado_por = ?4, \
                     cerrado_en = ?5, cerrado_por = ?6, resumen_json = ?7, conteo_json = ?8 \
                 WHERE local_id = ?1 AND id = ?2 AND cerrado_en IS NULL",
                params![
                    turno.local_id().as_str(),
                    turno.id().as_str(),
                    turno.cierre_solicitado_en().map(Instante::epoch_ms),
                    turno.cierre_solicitado_por(),
                    cerrado_en,
                    turno.cerrado_por(),
                    resumen_json,
                    conteo_json,
                ],
            )
            .map_err(|e| mapear_error(&e, "turno"))?;
        if filas == 0 {
            return Err(VXPMError::TurnoYaCerrado);
        }
        Ok(())
    }

    /// Lista los turnos de `local_id` del más reciente al más antiguo.
    pub fn listar(&self, local_id: &LocalId) -> AppResult<Vec<Turno>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, local_id, estado, abierto_en, cierre_solicitado_en, \
                 cierre_solicitado_por, cerrado_en, abierto_por, cerrado_por, fondo_inicial, \
                 resumen_json, conteo_json \
                 FROM turno WHERE local_id = ?1 ORDER BY abierto_en DESC, id DESC",
            )
            .map_err(|e| mapear_error(&e, "turno"))?;
        let filas = stmt
            .query_map(params![local_id.as_str()], extraer_fila_turno)
            .map_err(|e| mapear_error(&e, "turno"))?;
        let mut salida = Vec::new();
        for item in filas {
            salida.push(construir_turno(
                item.map_err(|e| mapear_error(&e, "turno"))?,
            )?);
        }
        Ok(salida)
    }

    /// Inserta un movimiento auditado *append-only* en `movimiento` (`DB-09`).
    pub fn registrar_movimiento(&self, mov: &MovimientoCaja) -> AppResult<()> {
        self.conn
            .execute(
                "INSERT INTO movimiento \
                 (id, operacion_id, local_id, turno_id, tipo, importe, motivo, creado_en) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    mov.id().as_str(),
                    mov.operacion_id().as_str(),
                    mov.local_id().as_str(),
                    mov.turno_id().as_str(),
                    tipo_mov_a_sql(mov.tipo()),
                    mov.importe().centavos(),
                    mov.motivo(),
                    mov.creado_en().epoch_ms(),
                ],
            )
            .map_err(|e| mapear_error(&e, "movimiento"))?;
        Ok(())
    }

    /// Lista los movimientos de caja de un turno dentro de `local_id`.
    pub fn listar_movimientos(
        &self,
        local_id: &LocalId,
        turno_id: &EntidadId,
    ) -> AppResult<Vec<MovimientoCaja>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, operacion_id, local_id, turno_id, tipo, importe, motivo, creado_en \
                 FROM movimiento WHERE local_id = ?1 AND turno_id = ?2 \
                 ORDER BY creado_en ASC, id ASC",
            )
            .map_err(|e| mapear_error(&e, "movimiento"))?;
        let filas = stmt
            .query_map(params![local_id.as_str(), turno_id.as_str()], |f| {
                Ok((
                    f.get::<_, String>(0)?,
                    f.get::<_, String>(1)?,
                    f.get::<_, String>(2)?,
                    f.get::<_, String>(3)?,
                    f.get::<_, String>(4)?,
                    f.get::<_, i64>(5)?,
                    f.get::<_, String>(6)?,
                    f.get::<_, i64>(7)?,
                ))
            })
            .map_err(|e| mapear_error(&e, "movimiento"))?;
        let mut salida = Vec::new();
        for item in filas {
            let (id, op_id, loc_id, t_id, tipo_s, imp, motivo, creado_ms) =
                item.map_err(|e| mapear_error(&e, "movimiento"))?;
            salida.push(MovimientoCaja::nuevo(
                EntidadId::parsear(id)?,
                OperacionId::parsear(op_id)?,
                LocalId::parsear(loc_id)?,
                EntidadId::parsear(t_id)?,
                sql_a_tipo_mov(&tipo_s)?,
                Cup::desde_centavos(imp),
                &motivo,
                Instante::desde_epoch_ms(creado_ms)?,
            )?);
        }
        Ok(salida)
    }
}

type FilaTurno = (
    String,
    String,
    String,
    i64,
    Option<i64>,
    Option<String>,
    Option<i64>,
    String,
    Option<String>,
    i64,
    Option<String>,
    Option<String>,
);

fn extraer_fila_turno(fila: &Row<'_>) -> rusqlite::Result<FilaTurno> {
    Ok((
        fila.get(0)?,
        fila.get(1)?,
        fila.get(2)?,
        fila.get(3)?,
        fila.get(4)?,
        fila.get(5)?,
        fila.get(6)?,
        fila.get(7)?,
        fila.get(8)?,
        fila.get(9)?,
        fila.get(10)?,
        fila.get(11)?,
    ))
}

fn construir_turno(fila: FilaTurno) -> AppResult<Turno> {
    let (
        id,
        local_id,
        estado_sql,
        abierto_ms,
        sol_ms,
        sol_por,
        cerrado_ms,
        abierto_por,
        cerrado_por,
        fondo_cts,
        res_json,
        cnt_json,
    ) = fila;
    let estado = match estado_sql.as_str() {
        "ABIERTO" => EstadoTurno::Abierto,
        "PENDIENTE_CIERRE" => EstadoTurno::PendienteConfirmacionCierre,
        "CERRADO" => EstadoTurno::Cerrado,
        _ => return Err(VXPMError::BaseDatosError),
    };
    let resumen: Option<ResumenTurno> = res_json
        .as_deref()
        .map(serde_json::from_str)
        .transpose()
        .map_err(|_| VXPMError::BaseDatosError)?;
    let conteo: Option<ConteoCaja> = cnt_json
        .as_deref()
        .map(serde_json::from_str)
        .transpose()
        .map_err(|_| VXPMError::BaseDatosError)?;
    Turno::reconstruir(
        EntidadId::parsear(id)?,
        LocalId::parsear(local_id)?,
        estado,
        Instante::desde_epoch_ms(abierto_ms)?,
        &abierto_por,
        Cup::desde_centavos(fondo_cts),
        sol_ms.map(Instante::desde_epoch_ms).transpose()?,
        sol_por.as_deref(),
        cerrado_ms.map(Instante::desde_epoch_ms).transpose()?,
        cerrado_por.as_deref(),
        resumen,
        conteo,
    )
}

fn serializar_opcional<T: serde::Serialize>(valor: Option<&T>) -> AppResult<Option<String>> {
    valor
        .map(serde_json::to_string)
        .transpose()
        .map_err(|_| VXPMError::BaseDatosError)
}

const fn tipo_mov_a_sql(tipo: TipoMovimientoCaja) -> &'static str {
    match tipo {
        TipoMovimientoCaja::Entrada => "ENTRADA",
        TipoMovimientoCaja::Salida => "SALIDA",
        TipoMovimientoCaja::CorreccionVenta => "CORRECCION_VENTA",
    }
}

fn sql_a_tipo_mov(valor: &str) -> AppResult<TipoMovimientoCaja> {
    match valor {
        "ENTRADA" => Ok(TipoMovimientoCaja::Entrada),
        "SALIDA" => Ok(TipoMovimientoCaja::Salida),
        "CORRECCION_VENTA" => Ok(TipoMovimientoCaja::CorreccionVenta),
        _ => Err(VXPMError::BaseDatosError),
    }
}
