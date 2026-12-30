// DB-02, DB-03, DB-04, DB-05, LOC-02, RUST-03
//! Repositorios de catálogo aislados por `local_id`: `ProductoRepo`, `InsumoRepo` y `ServicioRepo`.

use vxpm_core::{AppResult, Cantidad, Cup, EntidadId, Instante, LocalId, VXPMError};
use vxpm_domain::model::{Elaboracion, Insumo, Producto, Receta, Servicio, UnidadMedida};
use rusqlite::{params, Connection, OptionalExtension as _, Row};

use crate::conexion::en_savepoint;
use crate::error_sql::mapear_error;
use crate::repo::{bool_a_sql, sql_a_bool};

/// Repositorio de [`Producto`] y su [`Receta`] (`DB-02`, `DB-05`).
#[derive(Clone, Copy)]
pub struct ProductoRepo<'a> {
    conn: &'a Connection,
}

impl<'a> ProductoRepo<'a> {
    #[must_use]
    pub(crate) const fn nuevo(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// Inserta un producto en el local indicado por `producto.local_id()`.
    pub fn crear(&self, producto: &Producto) -> AppResult<()> {
        self.conn
            .execute(
                "INSERT INTO producto \
                 (id, local_id, categoria, nombre, codigo_barras, precio_costo, precio_venta, \
                  cantidad, activo, creado_en, sku) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    producto.id().as_str(),
                    producto.local_id().as_str(),
                    producto.categoria(),
                    producto.nombre(),
                    producto.codigo_barras(),
                    producto.precio_costo().centavos(),
                    producto.precio_venta().centavos(),
                    producto.cantidad().milesimas(),
                    bool_a_sql(producto.esta_activo()),
                    producto.creado_en().epoch_ms(),
                    producto.sku(),
                ],
            )
            .map_err(|e| mapear_error(&e, "producto"))?;
        Ok(())
    }

    /// Obtiene un producto estrictamente dentro de `local_id` (`LOC-02`).
    pub fn obtener(&self, local_id: &LocalId, id: &EntidadId) -> AppResult<Option<Producto>> {
        let fila = self
            .conn
            .query_row(
                "SELECT id, local_id, categoria, nombre, codigo_barras, precio_costo, \
                 precio_venta, cantidad, activo, creado_en, sku \
                 FROM producto WHERE local_id = ?1 AND id = ?2",
                params![local_id.as_str(), id.as_str()],
                extraer_fila_producto,
            )
            .optional()
            .map_err(|e| mapear_error(&e, "producto"))?;
        fila.map(construir_producto).transpose()
    }

    /// Busca un producto por código de barras dentro de `local_id`.
    pub fn buscar_por_codigo_barras(
        &self,
        local_id: &LocalId,
        codigo: &str,
    ) -> AppResult<Option<Producto>> {
        let fila = self
            .conn
            .query_row(
                "SELECT id, local_id, categoria, nombre, codigo_barras, precio_costo, \
                 precio_venta, cantidad, activo, creado_en, sku \
                 FROM producto WHERE local_id = ?1 AND codigo_barras = ?2",
                params![local_id.as_str(), codigo.trim()],
                extraer_fila_producto,
            )
            .optional()
            .map_err(|e| mapear_error(&e, "producto"))?;
        fila.map(construir_producto).transpose()
    }

    /// Lista los productos de `local_id` ordenados por categoría y nombre.
    pub fn listar(&self, local_id: &LocalId, solo_activos: bool) -> AppResult<Vec<Producto>> {
        let sql = if solo_activos {
            "SELECT id, local_id, categoria, nombre, codigo_barras, precio_costo, precio_venta, \
             cantidad, activo, creado_en, sku \
             FROM producto WHERE local_id = ?1 AND activo = 1 \
             ORDER BY categoria ASC, nombre ASC, id ASC"
        } else {
            "SELECT id, local_id, categoria, nombre, codigo_barras, precio_costo, precio_venta, \
             cantidad, activo, creado_en, sku \
             FROM producto WHERE local_id = ?1 \
             ORDER BY categoria ASC, nombre ASC, id ASC"
        };
        let mut stmt = self
            .conn
            .prepare(sql)
            .map_err(|e| mapear_error(&e, "producto"))?;
        let filas = stmt
            .query_map(params![local_id.as_str()], extraer_fila_producto)
            .map_err(|e| mapear_error(&e, "producto"))?;
        let mut salida = Vec::new();
        for item in filas {
            salida.push(construir_producto(
                item.map_err(|e| mapear_error(&e, "producto"))?,
            )?);
        }
        Ok(salida)
    }

    /// Actualiza un producto validando que pertenezca al mismo `local_id`.
    pub fn actualizar(&self, producto: &Producto) -> AppResult<()> {
        let filas = self
            .conn
            .execute(
                "UPDATE producto \
                 SET categoria = ?3, nombre = ?4, codigo_barras = ?5, precio_costo = ?6, \
                     precio_venta = ?7, cantidad = ?8, activo = ?9, sku = ?10 \
                 WHERE local_id = ?1 AND id = ?2",
                params![
                    producto.local_id().as_str(),
                    producto.id().as_str(),
                    producto.categoria(),
                    producto.nombre(),
                    producto.codigo_barras(),
                    producto.precio_costo().centavos(),
                    producto.precio_venta().centavos(),
                    producto.cantidad().milesimas(),
                    bool_a_sql(producto.esta_activo()),
                    producto.sku(),
                ],
            )
            .map_err(|e| mapear_error(&e, "producto"))?;
        if filas == 0 {
            return Err(VXPMError::NoEncontrado {
                entidad: "producto".to_owned(),
            });
        }
        Ok(())
    }

    /// Reemplaza de forma atómica la receta (`elaboracion`) de un producto en su local (`DB-05`).
    pub fn guardar_receta(&self, receta: &Receta) -> AppResult<()> {
        en_savepoint(self.conn, "sp_guardar_receta", |c| {
            c.execute(
                "DELETE FROM elaboracion WHERE local_id = ?1 AND producto_id = ?2",
                params![receta.local_id().as_str(), receta.producto_id().as_str()],
            )
            .map_err(|e| mapear_error(&e, "elaboracion"))?;

            for ing in receta.ingredientes() {
                c.execute(
                    "INSERT INTO elaboracion (id, local_id, producto_id, insumo_id, cantidad) \
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        ing.id().as_str(),
                        ing.local_id().as_str(),
                        ing.producto_id().as_str(),
                        ing.insumo_id().as_str(),
                        ing.cantidad().milesimas(),
                    ],
                )
                .map_err(|e| mapear_error(&e, "elaboracion"))?;
            }
            Ok(())
        })
    }

    /// Obtiene la receta de un producto dentro de `local_id` (`DB-05`).
    pub fn obtener_receta(&self, local_id: &LocalId, producto_id: &EntidadId) -> AppResult<Receta> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, local_id, producto_id, insumo_id, cantidad \
                 FROM elaboracion \
                 WHERE local_id = ?1 AND producto_id = ?2 \
                 ORDER BY insumo_id ASC, id ASC",
            )
            .map_err(|e| mapear_error(&e, "elaboracion"))?;
        let filas = stmt
            .query_map(params![local_id.as_str(), producto_id.as_str()], |f| {
                Ok((
                    f.get::<_, String>(0)?,
                    f.get::<_, String>(1)?,
                    f.get::<_, String>(2)?,
                    f.get::<_, String>(3)?,
                    f.get::<_, i64>(4)?,
                ))
            })
            .map_err(|e| mapear_error(&e, "elaboracion"))?;
        let mut ingredientes = Vec::new();
        for item in filas {
            let (id, loc, prod, ins, cant) = item.map_err(|e| mapear_error(&e, "elaboracion"))?;
            ingredientes.push(Elaboracion::nuevo(
                EntidadId::parsear(id)?,
                LocalId::parsear(loc)?,
                EntidadId::parsear(prod)?,
                EntidadId::parsear(ins)?,
                Cantidad::desde_milesimas(cant),
            )?);
        }
        Receta::nueva(local_id.clone(), producto_id.clone(), ingredientes)
    }
}

type FilaProducto = (
    String,
    String,
    String,
    String,
    Option<String>,
    i64,
    i64,
    i64,
    i64,
    i64,
    Option<String>,
);

fn extraer_fila_producto(fila: &Row<'_>) -> rusqlite::Result<FilaProducto> {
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
    ))
}

fn construir_producto(fila: FilaProducto) -> AppResult<Producto> {
    let (id, local_id, categoria, nom, barcode, costo, venta, cantidad_mil, activo, creado_ms, sku) =
        fila;
    let res = Producto::nuevo_con_sku(
        EntidadId::parsear(id)?,
        LocalId::parsear(local_id)?,
        &categoria,
        &nom,
        sku.as_deref(),
        barcode.as_deref(),
        Cup::desde_centavos(costo),
        Cup::desde_centavos(venta),
        Cantidad::desde_milesimas(cantidad_mil),
        sql_a_bool(activo)?,
        Instante::desde_epoch_ms(creado_ms)?,
    )?;
    Ok(res.valor)
}

/// Repositorio de [`Insumo`] (`DB-03`).
#[derive(Clone, Copy)]
pub struct InsumoRepo<'a> {
    conn: &'a Connection,
}

impl<'a> InsumoRepo<'a> {
    #[must_use]
    pub(crate) const fn nuevo(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// Inserta un insumo en su local.
    pub fn crear(&self, insumo: &Insumo) -> AppResult<()> {
        let unidad_txt = unidad_a_sql(insumo.unidad());
        self.conn
            .execute(
                "INSERT INTO insumo (id, local_id, nombre, unidad, costo, cantidad, activo) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    insumo.id().as_str(),
                    insumo.local_id().as_str(),
                    insumo.nombre(),
                    unidad_txt,
                    insumo.costo().centavos(),
                    insumo.cantidad().milesimas(),
                    bool_a_sql(insumo.esta_activo()),
                ],
            )
            .map_err(|e| mapear_error(&e, "insumo"))?;
        Ok(())
    }

    /// Obtiene un insumo dentro de `local_id`.
    pub fn obtener(&self, local_id: &LocalId, id: &EntidadId) -> AppResult<Option<Insumo>> {
        let fila = self
            .conn
            .query_row(
                "SELECT id, local_id, nombre, unidad, costo, cantidad, activo \
                 FROM insumo WHERE local_id = ?1 AND id = ?2",
                params![local_id.as_str(), id.as_str()],
                extraer_fila_insumo,
            )
            .optional()
            .map_err(|e| mapear_error(&e, "insumo"))?;
        fila.map(construir_insumo).transpose()
    }

    /// Lista los insumos de `local_id` ordenados por nombre.
    pub fn listar(&self, local_id: &LocalId, solo_activos: bool) -> AppResult<Vec<Insumo>> {
        let sql = if solo_activos {
            "SELECT id, local_id, nombre, unidad, costo, cantidad, activo \
             FROM insumo WHERE local_id = ?1 AND activo = 1 ORDER BY nombre ASC, id ASC"
        } else {
            "SELECT id, local_id, nombre, unidad, costo, cantidad, activo \
             FROM insumo WHERE local_id = ?1 ORDER BY nombre ASC, id ASC"
        };
        let mut stmt = self
            .conn
            .prepare(sql)
            .map_err(|e| mapear_error(&e, "insumo"))?;
        let filas = stmt
            .query_map(params![local_id.as_str()], extraer_fila_insumo)
            .map_err(|e| mapear_error(&e, "insumo"))?;
        let mut salida = Vec::new();
        for item in filas {
            salida.push(construir_insumo(
                item.map_err(|e| mapear_error(&e, "insumo"))?,
            )?);
        }
        Ok(salida)
    }

    /// Actualiza un insumo existente dentro de su `local_id`.
    pub fn actualizar(&self, insumo: &Insumo) -> AppResult<()> {
        let unidad_txt = unidad_a_sql(insumo.unidad());
        let filas = self
            .conn
            .execute(
                "UPDATE insumo \
                 SET nombre = ?3, unidad = ?4, costo = ?5, cantidad = ?6, activo = ?7 \
                 WHERE local_id = ?1 AND id = ?2",
                params![
                    insumo.local_id().as_str(),
                    insumo.id().as_str(),
                    insumo.nombre(),
                    unidad_txt,
                    insumo.costo().centavos(),
                    insumo.cantidad().milesimas(),
                    bool_a_sql(insumo.esta_activo()),
                ],
            )
            .map_err(|e| mapear_error(&e, "insumo"))?;
        if filas == 0 {
            return Err(VXPMError::NoEncontrado {
                entidad: "insumo".to_owned(),
            });
        }
        Ok(())
    }
}

type FilaInsumo = (String, String, String, String, i64, i64, i64);

fn extraer_fila_insumo(fila: &Row<'_>) -> rusqlite::Result<FilaInsumo> {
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

fn construir_insumo(fila: FilaInsumo) -> AppResult<Insumo> {
    let (id, local_id, nombre, unidad, costo, cantidad, activo) = fila;
    Insumo::nuevo(
        EntidadId::parsear(id)?,
        LocalId::parsear(local_id)?,
        &nombre,
        sql_a_unidad(&unidad)?,
        Cup::desde_centavos(costo),
        Cantidad::desde_milesimas(cantidad),
        sql_a_bool(activo)?,
    )
}

fn unidad_a_sql(unidad: &UnidadMedida) -> String {
    match unidad {
        UnidadMedida::Unidad => "u".to_owned(),
        UnidadMedida::Kilogramo => "kg".to_owned(),
        UnidadMedida::Gramo => "g".to_owned(),
        UnidadMedida::Libra => "lb".to_owned(),
        UnidadMedida::Litro => "L".to_owned(),
        UnidadMedida::Mililitro => "mL".to_owned(),
        UnidadMedida::Metro => "m".to_owned(),
        UnidadMedida::Otra(etiqueta) => format!("OTRA:{etiqueta}"),
    }
}

fn sql_a_unidad(valor: &str) -> AppResult<UnidadMedida> {
    match valor {
        "u" => Ok(UnidadMedida::Unidad),
        "kg" => Ok(UnidadMedida::Kilogramo),
        "g" => Ok(UnidadMedida::Gramo),
        "lb" => Ok(UnidadMedida::Libra),
        "L" => Ok(UnidadMedida::Litro),
        "mL" => Ok(UnidadMedida::Mililitro),
        "m" => Ok(UnidadMedida::Metro),
        _ => valor
            .strip_prefix("OTRA:")
            .map_or_else(|| UnidadMedida::otra(valor), UnidadMedida::otra),
    }
}

/// Repositorio de [`Servicio`] (`DB-04`).
#[derive(Clone, Copy)]
pub struct ServicioRepo<'a> {
    conn: &'a Connection,
}

impl<'a> ServicioRepo<'a> {
    #[must_use]
    pub(crate) const fn nuevo(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// Inserta un servicio en su local.
    pub fn crear(&self, servicio: &Servicio) -> AppResult<()> {
        self.conn
            .execute(
                "INSERT INTO servicio (id, local_id, nombre, precio, activo) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    servicio.id().as_str(),
                    servicio.local_id().as_str(),
                    servicio.nombre(),
                    servicio.precio().centavos(),
                    bool_a_sql(servicio.esta_activo()),
                ],
            )
            .map_err(|e| mapear_error(&e, "servicio"))?;
        Ok(())
    }

    /// Obtiene un servicio dentro de `local_id`.
    pub fn obtener(&self, local_id: &LocalId, id: &EntidadId) -> AppResult<Option<Servicio>> {
        let fila = self
            .conn
            .query_row(
                "SELECT id, local_id, nombre, precio, activo \
                 FROM servicio WHERE local_id = ?1 AND id = ?2",
                params![local_id.as_str(), id.as_str()],
                extraer_fila_servicio,
            )
            .optional()
            .map_err(|e| mapear_error(&e, "servicio"))?;
        fila.map(construir_servicio).transpose()
    }

    /// Lista los servicios de `local_id` ordenados por nombre.
    pub fn listar(&self, local_id: &LocalId, solo_activos: bool) -> AppResult<Vec<Servicio>> {
        let sql = if solo_activos {
            "SELECT id, local_id, nombre, precio, activo \
             FROM servicio WHERE local_id = ?1 AND activo = 1 ORDER BY nombre ASC, id ASC"
        } else {
            "SELECT id, local_id, nombre, precio, activo \
             FROM servicio WHERE local_id = ?1 ORDER BY nombre ASC, id ASC"
        };
        let mut stmt = self
            .conn
            .prepare(sql)
            .map_err(|e| mapear_error(&e, "servicio"))?;
        let filas = stmt
            .query_map(params![local_id.as_str()], extraer_fila_servicio)
            .map_err(|e| mapear_error(&e, "servicio"))?;
        let mut salida = Vec::new();
        for item in filas {
            salida.push(construir_servicio(
                item.map_err(|e| mapear_error(&e, "servicio"))?,
            )?);
        }
        Ok(salida)
    }

    /// Actualiza un servicio existente dentro de su `local_id`.
    pub fn actualizar(&self, servicio: &Servicio) -> AppResult<()> {
        let filas = self
            .conn
            .execute(
                "UPDATE servicio SET nombre = ?3, precio = ?4, activo = ?5 \
                 WHERE local_id = ?1 AND id = ?2",
                params![
                    servicio.local_id().as_str(),
                    servicio.id().as_str(),
                    servicio.nombre(),
                    servicio.precio().centavos(),
                    bool_a_sql(servicio.esta_activo()),
                ],
            )
            .map_err(|e| mapear_error(&e, "servicio"))?;
        if filas == 0 {
            return Err(VXPMError::NoEncontrado {
                entidad: "servicio".to_owned(),
            });
        }
        Ok(())
    }
}

type FilaServicio = (String, String, String, i64, i64);

fn extraer_fila_servicio(fila: &Row<'_>) -> rusqlite::Result<FilaServicio> {
    Ok((
        fila.get(0)?,
        fila.get(1)?,
        fila.get(2)?,
        fila.get(3)?,
        fila.get(4)?,
    ))
}

fn construir_servicio(fila: FilaServicio) -> AppResult<Servicio> {
    let (id, local_id, nombre, precio, activo) = fila;
    Servicio::nuevo(
        EntidadId::parsear(id)?,
        LocalId::parsear(local_id)?,
        &nombre,
        Cup::desde_centavos(precio),
        sql_a_bool(activo)?,
    )
}
