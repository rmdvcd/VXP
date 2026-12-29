// DB-11, DB-12, LOC-02, RUST-03
//! Repositorio de perfil único (`id = 1`) y cuentas de cobro del negocio (`tarjeta`/`telefono`).

use vxpm_core::{AppResult, EntidadId, LocalId, VXPMError};
use vxpm_domain::model::{Perfil, TarjetaCobro, TelefonoCobro};
use rusqlite::{params, Connection, OptionalExtension as _};

use crate::error_sql::mapear_error;
use crate::repo::{modo_uso_a_sql, rol_a_sql, sql_a_modo_uso, sql_a_rol};

/// Repositorio de [`Perfil`], [`TarjetaCobro`] y [`TelefonoCobro`] (`DB-11`, `DB-12`).
#[derive(Clone, Copy)]
pub struct PerfilRepo<'a> {
    conn: &'a Connection,
}

impl<'a> PerfilRepo<'a> {
    #[must_use]
    pub(crate) const fn nuevo(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// Inserta o actualiza la fila única de perfil del dispositivo (`id = 1`).
    pub fn guardar_perfil(&self, perfil: &Perfil) -> AppResult<()> {
        self.conn
            .execute(
                "INSERT INTO perfil \
                 (id, nombre, apellidos, ci, telefono, nombre_negocio, logo_path, \
                  tarjeta_pago_id, telefono_pago_id, rol, modo_uso) \
                 VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10) \
                 ON CONFLICT(id) DO UPDATE SET \
                     nombre = excluded.nombre, \
                     apellidos = excluded.apellidos, \
                     ci = excluded.ci, \
                     telefono = excluded.telefono, \
                     nombre_negocio = excluded.nombre_negocio, \
                     logo_path = excluded.logo_path, \
                     tarjeta_pago_id = excluded.tarjeta_pago_id, \
                     telefono_pago_id = excluded.telefono_pago_id, \
                     rol = excluded.rol, \
                     modo_uso = excluded.modo_uso",
                params![
                    perfil.nombre(),
                    perfil.apellidos(),
                    perfil.ci(),
                    perfil.telefono(),
                    perfil.nombre_negocio(),
                    perfil.logo_path(),
                    perfil.tarjeta_pago_id().map(EntidadId::as_str),
                    perfil.telefono_pago_id().map(EntidadId::as_str),
                    rol_a_sql(perfil.rol()),
                    modo_uso_a_sql(perfil.modo_uso()),
                ],
            )
            .map_err(|e| mapear_error(&e, "perfil"))?;
        Ok(())
    }

    /// Obtiene el perfil único del dispositivo si ya fue inicializado.
    pub fn obtener_perfil(&self) -> AppResult<Option<Perfil>> {
        let fila = self
            .conn
            .query_row(
                "SELECT nombre, apellidos, ci, telefono, nombre_negocio, logo_path, \
                 tarjeta_pago_id, telefono_pago_id, rol, modo_uso \
                 FROM perfil WHERE id = 1",
                [],
                |f| {
                    Ok((
                        f.get::<_, String>(0)?,
                        f.get::<_, String>(1)?,
                        f.get::<_, Option<String>>(2)?,
                        f.get::<_, Option<String>>(3)?,
                        f.get::<_, String>(4)?,
                        f.get::<_, Option<String>>(5)?,
                        f.get::<_, Option<String>>(6)?,
                        f.get::<_, Option<String>>(7)?,
                        f.get::<_, String>(8)?,
                        f.get::<_, String>(9)?,
                    ))
                },
            )
            .optional()
            .map_err(|e| mapear_error(&e, "perfil"))?;

        match fila {
            None => Ok(None),
            Some((nom, ape, ci, tel, neg, logo, tarj_id, tel_id, rol_s, modo_s)) => {
                Ok(Some(Perfil::nuevo(
                    &nom,
                    &ape,
                    ci.as_deref(),
                    tel.as_deref(),
                    &neg,
                    logo.as_deref(),
                    tarj_id.map(EntidadId::parsear).transpose()?,
                    tel_id.map(EntidadId::parsear).transpose()?,
                    sql_a_rol(&rol_s)?,
                    sql_a_modo_uso(&modo_s)?,
                )?))
            }
        }
    }

    /// Inserta una tarjeta de cobro destino del negocio en su local (`DB-12`).
    pub fn guardar_tarjeta(&self, tarjeta: &TarjetaCobro) -> AppResult<()> {
        self.conn
            .execute(
                "INSERT INTO tarjeta (id, local_id, numero, etiqueta) VALUES (?1, ?2, ?3, ?4)",
                params![
                    tarjeta.id().as_str(),
                    tarjeta.local_id().as_str(),
                    tarjeta.numero(),
                    tarjeta.etiqueta(),
                ],
            )
            .map_err(|e| mapear_error(&e, "tarjeta"))?;
        Ok(())
    }

    /// Lista las tarjetas de cobro de `local_id` ordenadas por etiqueta.
    pub fn listar_tarjetas(&self, local_id: &LocalId) -> AppResult<Vec<TarjetaCobro>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, local_id, numero, etiqueta FROM tarjeta \
                 WHERE local_id = ?1 ORDER BY etiqueta ASC, id ASC",
            )
            .map_err(|e| mapear_error(&e, "tarjeta"))?;
        let filas = stmt
            .query_map(params![local_id.as_str()], |f| {
                Ok((
                    f.get::<_, String>(0)?,
                    f.get::<_, String>(1)?,
                    f.get::<_, String>(2)?,
                    f.get::<_, String>(3)?,
                ))
            })
            .map_err(|e| mapear_error(&e, "tarjeta"))?;
        let mut salida = Vec::new();
        for item in filas {
            let (id, loc, num, etiq) = item.map_err(|e| mapear_error(&e, "tarjeta"))?;
            salida.push(TarjetaCobro::nuevo(
                EntidadId::parsear(id)?,
                LocalId::parsear(loc)?,
                &num,
                &etiq,
            )?);
        }
        Ok(salida)
    }

    /// Elimina una tarjeta de cobro perteneciente a `local_id`.
    pub fn eliminar_tarjeta(&self, local_id: &LocalId, id: &EntidadId) -> AppResult<()> {
        let filas = self
            .conn
            .execute(
                "DELETE FROM tarjeta WHERE local_id = ?1 AND id = ?2",
                params![local_id.as_str(), id.as_str()],
            )
            .map_err(|e| mapear_error(&e, "tarjeta"))?;
        if filas == 0 {
            return Err(VXPMError::NoEncontrado {
                entidad: "tarjeta".to_owned(),
            });
        }
        Ok(())
    }

    /// Inserta un teléfono de cobro destino del negocio en su local (`DB-12`).
    pub fn guardar_telefono(&self, telefono: &TelefonoCobro) -> AppResult<()> {
        self.conn
            .execute(
                "INSERT INTO telefono (id, local_id, numero, etiqueta) VALUES (?1, ?2, ?3, ?4)",
                params![
                    telefono.id().as_str(),
                    telefono.local_id().as_str(),
                    telefono.numero(),
                    telefono.etiqueta(),
                ],
            )
            .map_err(|e| mapear_error(&e, "telefono"))?;
        Ok(())
    }

    /// Lista los teléfonos de cobro de `local_id` ordenados por etiqueta.
    pub fn listar_telefonos(&self, local_id: &LocalId) -> AppResult<Vec<TelefonoCobro>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, local_id, numero, etiqueta FROM telefono \
                 WHERE local_id = ?1 ORDER BY etiqueta ASC, id ASC",
            )
            .map_err(|e| mapear_error(&e, "telefono"))?;
        let filas = stmt
            .query_map(params![local_id.as_str()], |f| {
                Ok((
                    f.get::<_, String>(0)?,
                    f.get::<_, String>(1)?,
                    f.get::<_, String>(2)?,
                    f.get::<_, String>(3)?,
                ))
            })
            .map_err(|e| mapear_error(&e, "telefono"))?;
        let mut salida = Vec::new();
        for item in filas {
            let (id, loc, num, etiq) = item.map_err(|e| mapear_error(&e, "telefono"))?;
            salida.push(TelefonoCobro::nuevo(
                EntidadId::parsear(id)?,
                LocalId::parsear(loc)?,
                &num,
                &etiq,
            )?);
        }
        Ok(salida)
    }

    /// Elimina un teléfono de cobro perteneciente a `local_id`.
    pub fn eliminar_telefono(&self, local_id: &LocalId, id: &EntidadId) -> AppResult<()> {
        let filas = self
            .conn
            .execute(
                "DELETE FROM telefono WHERE local_id = ?1 AND id = ?2",
                params![local_id.as_str(), id.as_str()],
            )
            .map_err(|e| mapear_error(&e, "telefono"))?;
        if filas == 0 {
            return Err(VXPMError::NoEncontrado {
                entidad: "telefono".to_owned(),
            });
        }
        Ok(())
    }
}
