// ARQ-15, DB-22, REG-06, TST-11
//! Motor determinista e idempotente de migraciones versionadas por `PRAGMA user_version`.
//!
//! Según la resolución `DB-22` (2026-12-06, `docs/decisiones.md`), el esquema arranca limpio
//! en `v1` sin compatibilidad heredada con Room v5–v21. Cada migración se ejecuta dentro de
//! una transacción atómica, registra su huella `SHA-256` en `esquema_migraciones` y avanza
//! `PRAGMA user_version` estrictamente de uno en uno.

use vxpm_core::{AppResult, Clock, Instante, VXPMError};
use vxpm_crypto::hash_sha256;
use rusqlite::{params, Connection, OptionalExtension as _, TransactionBehavior};

use crate::error_sql::mapear_error;

/// Versión más reciente del esquema incluida en este binario (`ARQ-15`).
pub const VERSION_ESQUEMA_ACTUAL: u32 = 2;

/// Definición estática de una migración SQL versionada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Migracion {
    /// Número entero secuencial (`1, 2, 3, ...`).
    pub version: u32,
    /// Descripción breve en español (Cuba).
    pub descripcion: &'static str,
    /// Script SQL determinista (prohibido `DROP TABLE`, `DB-22`).
    pub sql: &'static str,
}

/// Registro histórico de una migración aplicada, leído desde `esquema_migraciones`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistroMigracion {
    /// Versión aplicada.
    pub version: u32,
    /// Descripción registrada.
    pub descripcion: String,
    /// Huella `SHA-256` hexadecimal (64 caracteres) del SQL aplicado.
    pub sha256_sql: String,
    /// Instante UTC de aplicación.
    pub aplicada_en: Instante,
}

/// Catálogo oficial y ordenado de migraciones de `VXPM`.
pub const MIGRACIONES: &[Migracion] = &[
    Migracion {
        version: 1,
        descripcion:
            "Esquema limpio inicial v1 (DB-01..DB-19, libro mayor de stock y triggers inmutables)",
        sql: include_str!("sql/001_esquema_inicial.sql"),
    },
    Migracion {
        version: 2,
        descripcion: "Escala 3 y SKU independiente en metadatos y catálogo",
        sql: include_str!("sql/002_escala_cantidad.sql"),
    },
];

/// Lee `PRAGMA user_version` de la conexión.
pub(crate) fn leer_user_version(conn: &Connection) -> AppResult<u32> {
    conn.pragma_query_value(None, "user_version", |fila| fila.get(0))
        .map_err(|e| mapear_error(&e, "user_version"))
}

/// Aplica el catálogo oficial [`MIGRACIONES`] hasta [`VERSION_ESQUEMA_ACTUAL`].
pub(crate) fn ejecutar_oficiales(conn: &mut Connection, reloj: &dyn Clock) -> AppResult<u32> {
    ejecutar_lista(conn, MIGRACIONES, reloj)
}

/// Aplica una secuencia ordenada de migraciones de forma atómica, determinista e idempotente.
///
/// Valida que:
/// - las versiones sean estrictamente consecutivas `1..=N`;
/// - la BD no tenga una `user_version` superior a `N` ([`VXPMError::BaseDatosVersionFutura`]);
/// - toda migración ya aplicada conserve la misma huella `SHA-256` registrada;
/// - cada migración pendiente haga *rollback* completo ante cualquier fallo SQL.
pub(crate) fn ejecutar_lista(
    conn: &mut Connection,
    migraciones: &[Migracion],
    reloj: &dyn Clock,
) -> AppResult<u32> {
    let mut esperada = 1u32;
    for mig in migraciones {
        if mig.version != esperada {
            return Err(VXPMError::BaseDatosMigracion {
                version: mig.version,
            });
        }
        esperada = esperada.saturating_add(1);
    }

    let soportada = migraciones.last().map_or(0, |m| m.version);
    let actual = leer_user_version(conn)?;
    if actual > soportada {
        return Err(VXPMError::BaseDatosVersionFutura {
            encontrada: actual,
            soportada,
        });
    }

    // Verifica integridad SHA-256 de las migraciones ya aplicadas.
    if actual >= 1 {
        for mig in migraciones.iter().filter(|m| m.version <= actual) {
            let huella_esperada = hash_sha256(mig.sql.as_bytes()).a_hex();
            let huella_bd: Option<String> = conn
                .query_row(
                    "SELECT sha256_sql FROM esquema_migraciones WHERE version = ?1",
                    params![mig.version],
                    |fila| fila.get(0),
                )
                .optional()
                .map_err(|_| VXPMError::BaseDatosMigracion {
                    version: mig.version,
                })?;
            if huella_bd.as_deref() != Some(huella_esperada.as_str()) {
                return Err(VXPMError::BaseDatosMigracion {
                    version: mig.version,
                });
            }
        }
    }

    for mig in migraciones.iter().filter(|m| m.version > actual) {
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| VXPMError::BaseDatosMigracion {
                version: mig.version,
            })?;
        tx.execute_batch(mig.sql)
            .map_err(|_| VXPMError::BaseDatosMigracion {
                version: mig.version,
            })?;

        let huella = hash_sha256(mig.sql.as_bytes()).a_hex();
        let ahora_ms = reloj.ahora().epoch_ms();
        tx.execute(
            "INSERT INTO esquema_migraciones (version, descripcion, sha256_sql, aplicada_en) \
             VALUES (?1, ?2, ?3, ?4)",
            params![mig.version, mig.descripcion, huella, ahora_ms],
        )
        .map_err(|_| VXPMError::BaseDatosMigracion {
            version: mig.version,
        })?;

        tx.pragma_update(None, "user_version", mig.version)
            .map_err(|_| VXPMError::BaseDatosMigracion {
                version: mig.version,
            })?;
        tx.commit()
            .map_err(|_| VXPMError::BaseDatosMigracion {
                version: mig.version,
            })?;
    }

    leer_user_version(conn)
}

/// Lista las migraciones registradas en orden ascendente.
pub(crate) fn listar_aplicadas(conn: &Connection) -> AppResult<Vec<RegistroMigracion>> {
    let mut stmt = conn
        .prepare(
            "SELECT version, descripcion, sha256_sql, aplicada_en \
             FROM esquema_migraciones ORDER BY version ASC",
        )
        .map_err(|e| mapear_error(&e, "esquema_migraciones"))?;
    let filas = stmt
        .query_map([], |fila| {
            Ok((
                fila.get::<_, u32>(0)?,
                fila.get::<_, String>(1)?,
                fila.get::<_, String>(2)?,
                fila.get::<_, i64>(3)?,
            ))
        })
        .map_err(|e| mapear_error(&e, "esquema_migraciones"))?;

    let mut salida = Vec::new();
    for item in filas {
        let (version, descripcion, sha256_sql, aplicada_en_ms) =
            item.map_err(|e| mapear_error(&e, "esquema_migraciones"))?;
        salida.push(RegistroMigracion {
            version,
            descripcion,
            sha256_sql,
            aplicada_en: Instante::desde_epoch_ms(aplicada_en_ms)?,
        });
    }
    Ok(salida)
}
