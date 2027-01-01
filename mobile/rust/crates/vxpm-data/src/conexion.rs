// ARQ-04, ARQ-15, DB-20, DB-21, SEC-01, TST-02
//! Conexión encapsulada `SQLCipher` (`AES-256`) con `WAL`, `foreign_keys=ON` y `busy_timeout=5000`.

use std::path::Path;

use rusqlite::{Connection, Transaction, TransactionBehavior};
use vxpm_core::{AppResult, Clock, SystemClock, VXPMError};
use vxpm_crypto::Aead;
use vxpm_crypto::{ClaveAead, NonceAead};
use zeroize::Zeroizing;

use crate::clave::ClaveBaseDatos;
use crate::error_sql::mapear_error;
use crate::migraciones::{self, Migracion, RegistroMigracion};
use crate::repo::{
    AuditoriaRepo, ClienteRepo, ConfigRepo, GestionRepo, InsumoRepo, LicenciaRepo, LocalRepo,
    PerfilRepo, PrecioRepo, ProductoRepo, ServicioRepo, SyncRepo, TurnoRepo, VentaRepo,
};

/// Tiempo de espera ante contención de escritura en milisegundos (`DB-21`).
pub const BUSY_TIMEOUT_MS: i64 = 5_000;

// Dominio propio de VXP-M. Los volcados de la fuente con `PWA` no son compatibles;
// el puente WASM/PWA se excluyó deliberadamente de este workspace.
const MAGIC_VOLCADO_CIFRADO: &[u8; 8] = b"MVXPM001";
const AAD_VOLCADO_CIFRADO: &[u8] = b"VXPM:MOBILE:SQLCipher:v1";

/// Instantánea verificable de los pragmas activos de `SQLCipher` (`DB-21`, `SEC-01`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EstadoPragmas {
    /// Modo de diario (`"wal"` en archivo, `"memory"` en `:memory:`).
    pub journal_mode: String,
    /// Indica si `PRAGMA foreign_keys` está activado (`true`).
    pub foreign_keys: bool,
    /// `PRAGMA busy_timeout` efectivo en milisegundos (`5000`).
    pub busy_timeout_ms: i64,
    /// `PRAGMA user_version` actual.
    pub user_version: u32,
    /// Versión de `SQLCipher` enlazada (ej. `"4.20.0 community"`).
    pub cipher_version: String,
}

/// Conexión única gestionada por Rust hacia la base cifrada `SQLCipher` (`ARQ-04`).
pub struct BaseDatos {
    conn: Connection,
}

/// Manejador transaccional (`BEGIN IMMEDIATE`) que expone todos los repositorios (`RUST-03`).
///
/// Hace *rollback* automático si la clausura devuelve `Err(...)`.
pub struct TransaccionBd<'a> {
    tx: Transaction<'a>,
}

impl BaseDatos {
    /// Abre (o crea) la base `SQLCipher` en `ruta`, aplica pragmas y ejecuta migraciones oficiales.
    pub fn abrir_archivo(ruta: &Path, clave: &ClaveBaseDatos) -> AppResult<Self> {
        Self::abrir_archivo_con_reloj(ruta, clave, &SystemClock)
    }

    /// Variante con [`Clock`] inyectable (`ARQ-07`) para pruebas deterministas.
    pub fn abrir_archivo_con_reloj(
        ruta: &Path,
        clave: &ClaveBaseDatos,
        reloj: &dyn Clock,
    ) -> AppResult<Self> {
        if let Some(padre) = ruta.parent() {
            if !padre.as_os_str().is_empty() {
                std::fs::create_dir_all(padre).map_err(|_| VXPMError::BaseDatosError)?;
            }
        }
        let mut conn = Connection::open(ruta).map_err(|e| mapear_error(&e, "abrir archivo"))?;
        configurar_sqlcipher(&conn, clave, true)?;
        let _ = migraciones::ejecutar_oficiales(&mut conn, reloj)?;
        Ok(Self { conn })
    }

    /// Abre una base `SQLCipher` real en `:memory:` con migraciones aplicadas (`TST-02`).
    pub fn abrir_en_memoria(clave: &ClaveBaseDatos) -> AppResult<Self> {
        Self::abrir_en_memoria_con_reloj(clave, &SystemClock)
    }

    /// Variante en `:memory:` con [`Clock`] inyectable (`ARQ-07`).
    pub fn abrir_en_memoria_con_reloj(
        clave: &ClaveBaseDatos,
        reloj: &dyn Clock,
    ) -> AppResult<Self> {
        let mut conn =
            Connection::open_in_memory().map_err(|e| mapear_error(&e, "abrir memoria"))?;
        configurar_sqlcipher(&conn, clave, false)?;
        let _ = migraciones::ejecutar_oficiales(&mut conn, reloj)?;
        Ok(Self { conn })
    }

    /// Abre una base en `:memory:` aplicando una lista personalizada de migraciones (`TST-11`).
    pub fn abrir_en_memoria_con_migraciones(
        clave: &ClaveBaseDatos,
        lista: &[Migracion],
        reloj: &dyn Clock,
    ) -> AppResult<Self> {
        let mut conn =
            Connection::open_in_memory().map_err(|e| mapear_error(&e, "abrir memoria"))?;
        configurar_sqlcipher(&conn, clave, false)?;
        let _ = migraciones::ejecutar_lista(&mut conn, lista, reloj)?;
        Ok(Self { conn })
    }

    /// Exporta la base completa como un volcado cifrado con `XChaCha20-Poly1305`.
    ///
    /// `sqlite3_serialize` devuelve las páginas en claro; este método las cifra con la
    /// misma clave `AES-256` de la base antes de entregar bytes a la plataforma.
    pub fn exportar_bytes_cifrados(&mut self, clave: &ClaveBaseDatos) -> AppResult<Vec<u8>> {
        let datos = Zeroizing::new(
            self.conn
                .serialize(rusqlite::MAIN_DB)
                .map_err(|e| mapear_error(&e, "serializar base"))?
                .to_vec(),
        );
        let clave_aead = ClaveAead::desde_bytes(*clave.como_bytes());
        let nonce = NonceAead::generar()?;
        let cifrado = Aead::seal(&clave_aead, &nonce, &datos, AAD_VOLCADO_CIFRADO)?;
        let mut salida = Vec::with_capacity(
            MAGIC_VOLCADO_CIFRADO.len() + vxpm_crypto::LONGITUD_NONCE_AEAD + cifrado.len(),
        );
        salida.extend_from_slice(MAGIC_VOLCADO_CIFRADO);
        salida.extend_from_slice(nonce.como_bytes());
        salida.extend_from_slice(&cifrado);
        Ok(salida)
    }

    /// Abre una base en memoria desde un volcado de [`Self::exportar_bytes_cifrados`].
    ///
    /// Rechaza claves incorrectas, volcados truncados o alterados antes de deserializar.
    pub fn abrir_desde_bytes_cifrados(
        clave: &ClaveBaseDatos,
        bytes: &[u8],
        reloj: &dyn Clock,
    ) -> AppResult<Self> {
        let cabecera = MAGIC_VOLCADO_CIFRADO.len() + vxpm_crypto::LONGITUD_NONCE_AEAD;
        if bytes.len() <= cabecera || !bytes.starts_with(MAGIC_VOLCADO_CIFRADO) {
            return Err(VXPMError::BaseDatosClaveInvalida);
        }
        let nonce = NonceAead::desde_slice(&bytes[MAGIC_VOLCADO_CIFRADO.len()..cabecera])?;
        let clave_aead = ClaveAead::desde_bytes(*clave.como_bytes());
        let plano = Zeroizing::new(
            Aead::open(&clave_aead, &nonce, &bytes[cabecera..], AAD_VOLCADO_CIFRADO)
                .map_err(|_| VXPMError::BaseDatosClaveInvalida)?,
        );
        let mut conn =
            Connection::open_in_memory().map_err(|e| mapear_error(&e, "abrir memoria"))?;
        configurar_sqlcipher(&conn, clave, false)?;
        conn.deserialize_read_exact(rusqlite::MAIN_DB, &**plano, plano.len(), false)
            .map_err(|_| VXPMError::BaseDatosClaveInvalida)?;
        let _ = migraciones::ejecutar_oficiales(&mut conn, reloj)?;
        Ok(Self { conn })
    }

    /// Re-ejecuta una lista de migraciones sobre la conexión abierta (`TST-11`).
    pub fn aplicar_migraciones_personalizadas(
        &mut self,
        lista: &[Migracion],
        reloj: &dyn Clock,
    ) -> AppResult<u32> {
        migraciones::ejecutar_lista(&mut self.conn, lista, reloj)
    }

    /// Consulta los pragmas efectivos de `SQLCipher` (`DB-21`, `SEC-01`).
    pub fn estado_pragmas(&self) -> AppResult<EstadoPragmas> {
        let journal_mode: String = self
            .conn
            .pragma_query_value(None, "journal_mode", |f| f.get(0))
            .map_err(|e| mapear_error(&e, "journal_mode"))?;
        let fk: i64 = self
            .conn
            .pragma_query_value(None, "foreign_keys", |f| f.get(0))
            .map_err(|e| mapear_error(&e, "foreign_keys"))?;
        let busy_timeout_ms: i64 = self
            .conn
            .pragma_query_value(None, "busy_timeout", |f| f.get(0))
            .map_err(|e| mapear_error(&e, "busy_timeout"))?;
        let user_version = migraciones::leer_user_version(&self.conn)?;
        let cipher_version: String = self
            .conn
            .pragma_query_value(None, "cipher_version", |f| f.get(0))
            .map_err(|e| mapear_error(&e, "cipher_version"))?;
        Ok(EstadoPragmas {
            journal_mode: journal_mode.to_ascii_lowercase(),
            foreign_keys: fk == 1,
            busy_timeout_ms,
            user_version,
            cipher_version,
        })
    }

    /// Lista el historial de migraciones aplicadas (`esquema_migraciones`).
    pub fn historial_migraciones(&self) -> AppResult<Vec<RegistroMigracion>> {
        migraciones::listar_aplicadas(&self.conn)
    }

    /// Ejecuta una operación atómica `BEGIN IMMEDIATE` con *rollback* automático ante error.
    pub fn transaccion<T, F>(&mut self, operacion: F) -> AppResult<T>
    where
        F: FnOnce(&TransaccionBd<'_>) -> AppResult<T>,
    {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| mapear_error(&e, "iniciar transacción"))?;
        let wrapper = TransaccionBd { tx };
        let resultado = operacion(&wrapper)?;
        wrapper
            .tx
            .commit()
            .map_err(|e| mapear_error(&e, "confirmar transacción"))?;
        Ok(resultado)
    }

    /// Ejecuta una sentencia SQL arbitraria solo para verificar triggers/pragmas en pruebas.
    #[doc(hidden)]
    pub fn ejecutar_sql_verificacion(&self, sql: &str) -> AppResult<usize> {
        self.conn
            .execute(sql, [])
            .map_err(|e| mapear_error(&e, "verificación sql"))
    }

    /// Repositorio de locales (`DB-01`, `LOC-01`).
    #[must_use]
    pub const fn locales(&self) -> LocalRepo<'_> {
        LocalRepo::nuevo(&self.conn)
    }

    /// Repositorio de productos y recetas (`DB-02`, `DB-05`).
    #[must_use]
    pub const fn productos(&self) -> ProductoRepo<'_> {
        ProductoRepo::nuevo(&self.conn)
    }

    /// Repositorio de insumos (`DB-03`).
    #[must_use]
    pub const fn insumos(&self) -> InsumoRepo<'_> {
        InsumoRepo::nuevo(&self.conn)
    }

    /// Repositorio de servicios (`DB-04`).
    #[must_use]
    pub const fn servicios(&self) -> ServicioRepo<'_> {
        ServicioRepo::nuevo(&self.conn)
    }

    /// Repositorio de ventas y detalles snapshot (`DB-06`, `DB-07`).
    #[must_use]
    pub const fn ventas(&self) -> VentaRepo<'_> {
        VentaRepo::nuevo(&self.conn)
    }

    /// Repositorio de turnos y movimientos de caja (`DB-08`, `DB-09`).
    #[must_use]
    pub const fn turnos(&self) -> TurnoRepo<'_> {
        TurnoRepo::nuevo(&self.conn)
    }

    /// Repositorio de clientes fijos (`DB-10`).
    #[must_use]
    pub const fn clientes(&self) -> ClienteRepo<'_> {
        ClienteRepo::nuevo(&self.conn)
    }

    /// Repositorio de perfil y cuentas de cobro (`DB-11`, `DB-12`).
    #[must_use]
    pub const fn perfil(&self) -> PerfilRepo<'_> {
        PerfilRepo::nuevo(&self.conn)
    }

    /// Repositorio de histórico de precios y fichas de costo (`DB-13`, `DB-15`).
    #[must_use]
    pub const fn precios(&self) -> PrecioRepo<'_> {
        PrecioRepo::nuevo(&self.conn)
    }

    /// Repositorio de gestión y libro mayor de inventario (`DB-14`).
    #[must_use]
    pub const fn gestion(&self) -> GestionRepo<'_> {
        GestionRepo::nuevo(&self.conn)
    }

    /// Repositorio de auditoría *append-only* (`DB-17`, `SEC-08`).
    #[must_use]
    pub const fn auditoria(&self) -> AuditoriaRepo<'_> {
        AuditoriaRepo::nuevo(&self.conn)
    }

    /// Repositorio de comandos de sincronización y vinculaciones (`DB-16`, `DB-18`).
    #[must_use]
    pub const fn sync(&self) -> SyncRepo<'_> {
        SyncRepo::nuevo(&self.conn)
    }

    /// Repositorio *append-only* de estados de licencia local (`DB-19`).
    #[must_use]
    pub const fn licencias(&self) -> LicenciaRepo<'_> {
        LicenciaRepo::nuevo(&self.conn)
    }

    /// Repositorio de configuración clave-valor local (`RUST-03`, `LOC-03`).
    #[must_use]
    pub const fn config(&self) -> ConfigRepo<'_> {
        ConfigRepo::nuevo(&self.conn)
    }

    /// Verifica `PRAGMA foreign_key_check` y `PRAGMA integrity_check` (`BKP-06`, `DB-21`).
    pub fn verificar_integridad(&self) -> AppResult<()> {
        let mut fk_stmt = self
            .conn
            .prepare("PRAGMA foreign_key_check")
            .map_err(|e| mapear_error(&e, "foreign_key_check"))?;
        let tiene_fk_rota = fk_stmt
            .exists([])
            .map_err(|e| mapear_error(&e, "foreign_key_check"))?;
        if tiene_fk_rota {
            return Err(VXPMError::RespaldoCorrupto);
        }
        let estado: String = self
            .conn
            .pragma_query_value(None, "integrity_check", |f| f.get(0))
            .map_err(|e| mapear_error(&e, "integrity_check"))?;
        if estado != "ok" {
            return Err(VXPMError::RespaldoCorrupto);
        }
        Ok(())
    }

    /// Reemplaza atómicamente la conexión actual por otra ya validada (usado por `BKP-06`).
    pub fn reemplazar_desde(&mut self, nueva: Self) {
        self.conn = nueva.conn;
    }
}

impl std::fmt::Debug for BaseDatos {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("BaseDatos(SQLCipher)")
    }
}

impl TransaccionBd<'_> {
    /// Repositorio de locales dentro de la transacción.
    #[must_use]
    pub fn locales(&self) -> LocalRepo<'_> {
        LocalRepo::nuevo(&self.tx)
    }

    /// Repositorio de productos y recetas dentro de la transacción.
    #[must_use]
    pub fn productos(&self) -> ProductoRepo<'_> {
        ProductoRepo::nuevo(&self.tx)
    }

    /// Repositorio de insumos dentro de la transacción.
    #[must_use]
    pub fn insumos(&self) -> InsumoRepo<'_> {
        InsumoRepo::nuevo(&self.tx)
    }

    /// Repositorio de servicios dentro de la transacción.
    #[must_use]
    pub fn servicios(&self) -> ServicioRepo<'_> {
        ServicioRepo::nuevo(&self.tx)
    }

    /// Repositorio de ventas dentro de la transacción.
    #[must_use]
    pub fn ventas(&self) -> VentaRepo<'_> {
        VentaRepo::nuevo(&self.tx)
    }

    /// Repositorio de turnos dentro de la transacción.
    #[must_use]
    pub fn turnos(&self) -> TurnoRepo<'_> {
        TurnoRepo::nuevo(&self.tx)
    }

    /// Repositorio de clientes dentro de la transacción.
    #[must_use]
    pub fn clientes(&self) -> ClienteRepo<'_> {
        ClienteRepo::nuevo(&self.tx)
    }

    /// Repositorio de perfil dentro de la transacción.
    #[must_use]
    pub fn perfil(&self) -> PerfilRepo<'_> {
        PerfilRepo::nuevo(&self.tx)
    }

    /// Repositorio de precios dentro de la transacción.
    #[must_use]
    pub fn precios(&self) -> PrecioRepo<'_> {
        PrecioRepo::nuevo(&self.tx)
    }

    /// Repositorio de gestión e inventario dentro de la transacción.
    #[must_use]
    pub fn gestion(&self) -> GestionRepo<'_> {
        GestionRepo::nuevo(&self.tx)
    }

    /// Repositorio de auditoría dentro de la transacción.
    #[must_use]
    pub fn auditoria(&self) -> AuditoriaRepo<'_> {
        AuditoriaRepo::nuevo(&self.tx)
    }

    /// Repositorio de sincronización dentro de la transacción.
    #[must_use]
    pub fn sync(&self) -> SyncRepo<'_> {
        SyncRepo::nuevo(&self.tx)
    }

    /// Repositorio de licencias dentro de la transacción.
    #[must_use]
    pub fn licencias(&self) -> LicenciaRepo<'_> {
        LicenciaRepo::nuevo(&self.tx)
    }

    /// Repositorio de configuración dentro de la transacción.
    #[must_use]
    pub fn config(&self) -> ConfigRepo<'_> {
        ConfigRepo::nuevo(&self.tx)
    }
}

/// Configura `SQLCipher` `AES-256`, valida la clave y activa los pragmas obligatorios (`DB-20/21`).
fn configurar_sqlcipher(
    conn: &Connection,
    clave: &ClaveBaseDatos,
    es_archivo: bool,
) -> AppResult<()> {
    let literal = clave.literal_pragma();
    let stmt_clave = Zeroizing::new(format!("PRAGMA key = \"{}\";", literal.as_str()));
    conn.execute_batch(stmt_clave.as_str())
        .map_err(|_| VXPMError::BaseDatosClaveInvalida)?;

    // Verifica de inmediato que la clave descifra la cabecera de SQLCipher.
    let _: i64 = conn
        .query_row("SELECT count(*) FROM sqlite_master", [], |f| f.get(0))
        .map_err(|_| VXPMError::BaseDatosClaveInvalida)?;

    // Confirma que estamos realmente enlazados contra SQLCipher y no SQLite plano (SEC-01).
    let version_cifrado: String = conn
        .pragma_query_value(None, "cipher_version", |f| f.get(0))
        .map_err(|_| VXPMError::BaseDatosClaveInvalida)?;
    if version_cifrado.trim().is_empty() {
        return Err(VXPMError::BaseDatosClaveInvalida);
    }

    // Limpieza de memoria de páginas SQLCipher y pragmas DB-21.
    let _ = conn.execute_batch("PRAGMA cipher_memory_security = ON;");
    conn.pragma_update(None, "foreign_keys", "ON")
        .map_err(|e| mapear_error(&e, "foreign_keys"))?;
    conn.pragma_update(None, "busy_timeout", BUSY_TIMEOUT_MS)
        .map_err(|e| mapear_error(&e, "busy_timeout"))?;
    conn.pragma_update(None, "synchronous", "NORMAL")
        .map_err(|e| mapear_error(&e, "synchronous"))?;

    if es_archivo {
        let modo: String = conn
            .pragma_update_and_check(None, "journal_mode", "WAL", |f| f.get(0))
            .map_err(|e| mapear_error(&e, "journal_mode"))?;
        if !modo.eq_ignore_ascii_case("wal") {
            return Err(VXPMError::BaseDatosError);
        }
    }
    Ok(())
}

/// Ejecuta `operacion` dentro de un `SAVEPOINT` anidado seguro (`COMMIT` o `ROLLBACK TO`).
pub(crate) fn en_savepoint<T, F>(conn: &Connection, nombre: &str, operacion: F) -> AppResult<T>
where
    F: FnOnce(&Connection) -> AppResult<T>,
{
    let abrir = format!("SAVEPOINT {nombre}");
    conn.execute_batch(&abrir)
        .map_err(|e| mapear_error(&e, nombre))?;
    match operacion(conn) {
        Ok(valor) => {
            let liberar = format!("RELEASE SAVEPOINT {nombre}");
            conn.execute_batch(&liberar)
                .map_err(|e| mapear_error(&e, nombre))?;
            Ok(valor)
        }
        Err(err) => {
            let revertir = format!("ROLLBACK TO SAVEPOINT {nombre}; RELEASE SAVEPOINT {nombre};");
            let _ = conn.execute_batch(&revertir);
            Err(err)
        }
    }
}
