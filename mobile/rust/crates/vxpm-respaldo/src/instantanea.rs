// BKP-06, BKP-07, BKP-10, BKP-11, SEC-02, RUST-06
//! Serialización, validación previa y restauración atómica multi-local de [`BaseDatos`].
//!
//! Nunca muta la base de datos destino hasta que el archivo `.vxpm` se descifró,
//! validó contra las reglas de dominio, se pobló en una base `SQLCipher` limpia y aprobó
//! `PRAGMA foreign_key_check` + `PRAGMA integrity_check` (`BKP-06`).

use vxpm_core::{AppResult, Clock, Instante, VXPMError, NegocioId, Rol};
use vxpm_data::{BaseDatos, ClaveBaseDatos, VERSION_ESQUEMA_ACTUAL};
use vxpm_domain::model::{
    ClienteFijo, ComandoSync, EstadoComandoSync, EstadoTurno, FichaCosto, GestionInventario,
    Insumo, Local, MovimientoCaja, MovimientoStock, Perfil, PrecioHistorico, Producto, Receta,
    RegistroAuditoria, RegistroLicenciaLocal, Servicio, TarjetaCobro, TelefonoCobro, Turno, Venta,
    Vinculacion,
};
use serde::{Deserialize, Serialize};

use crate::formato::{
    exportar_con_opciones, importar_con_progreso, normalizar_nombre_archivo, BanderaCancelacion,
    OpcionesExportacion, ProgresoRespaldo,
};

/// Versión del esquema de instantánea JSON embebido dentro de `.vxpm`.
pub const VERSION_INSTANTANEA: u32 = 1;

/// Resultado legible de una exportación o importación de respaldo (`BKP-07`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResultadoRespaldo {
    /// Nombre final con extensión `.vxpm`.
    pub nombre_archivo: String,
    /// Mensaje exacto en español (Cuba): `"Respaldo guardado: ..."` / `"Respaldo importado: ..."`.
    pub mensaje: String,
    /// Tamaño del archivo `.vxpm` en bytes.
    pub bytes_totales: usize,
    /// Número de locales incluidos o restaurados (`BKP-10`).
    pub cantidad_locales: usize,
    /// Advertencias opcionales (ej. contraseña corta o exportación sin cifrar explícita).
    pub advertencias: Vec<String>,
}

/// Datos completos de un [`Local`] dentro de una instantánea multi-local (`BKP-10`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatosLocalInstantanea {
    /// Entidad raíz `local`.
    pub local: Local,
    /// Productos del local (activos e inactivos).
    pub productos: Vec<Producto>,
    /// Insumos del local.
    pub insumos: Vec<Insumo>,
    /// Servicios del local.
    pub servicios: Vec<Servicio>,
    /// Recetas (`elaboracion`) de los productos del local.
    pub recetas: Vec<Receta>,
    /// Clientes fijos del local.
    pub clientes: Vec<ClienteFijo>,
    /// Tarjetas de cobro destino del local.
    pub tarjetas: Vec<TarjetaCobro>,
    /// Teléfonos de cobro destino del local.
    pub telefonos: Vec<TelefonoCobro>,
    /// Turnos de caja (abiertos, pendientes y cerrados).
    pub turnos: Vec<Turno>,
    /// Ventas con sus detalles *snapshot*.
    pub ventas: Vec<Venta>,
    /// Movimientos de caja de los turnos del local.
    pub movimientos_caja: Vec<MovimientoCaja>,
    /// Histórico de precios por producto.
    pub precios: Vec<PrecioHistorico>,
    /// Fichas de costo *append-only*.
    pub fichas_costo: Vec<FichaCosto>,
    /// Eventos *append-only* de gestión de inventario.
    pub gestiones_inventario: Vec<GestionInventario>,
    /// Libro mayor *append-only* `movimiento_stock`.
    pub movimientos_stock: Vec<MovimientoStock>,
    /// Comandos de sincronización (`sync_comando`).
    pub comandos_sync: Vec<ComandoSync>,
    /// Vinculaciones de dispositivos del local.
    pub vinculaciones: Vec<Vinculacion>,
    /// Bitácora *append-only* de auditoría (`SEC-08`).
    pub auditoria: Vec<RegistroAuditoria>,
}

/// Instantánea completa y portable de todos los locales del principal (`BKP-10`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstantaneaMultiLocal {
    /// Versión del formato de instantánea (`1`).
    pub version_instantanea: u32,
    /// Identidad estable del negocio completo; opcional al leer respaldos heredados (`BKP-10`).
    #[serde(default)]
    pub negocio_id: Option<NegocioId>,
    /// `PRAGMA user_version` de origen.
    pub version_esquema_bd: u32,
    /// Perfil único del dispositivo (`id = 1`), si existe.
    pub perfil: Option<Perfil>,
    /// Configuración clave-valor local (incluye `local_activo_id`).
    pub configuracion: Vec<(String, String)>,
    /// Historial *append-only* de licencia local (`DB-19`).
    pub licencias: Vec<RegistroLicenciaLocal>,
    /// Todos los locales del negocio con su catálogo, ventas, turnos y auditoría.
    pub locales: Vec<DatosLocalInstantanea>,
}

/// Captura una [`InstantaneaMultiLocal`] completa de `bd`.
pub fn capturar_instantanea(bd: &BaseDatos) -> AppResult<InstantaneaMultiLocal> {
    let pragmas = bd.estado_pragmas()?;
    let negocio_id = bd.config().obtener_o_crear_id_negocio()?;
    let perfil = bd.perfil().obtener_perfil()?;
    let configuracion = bd.config().listar_todas()?;
    let mut licencias = bd.licencias().listar_historial()?;
    licencias.reverse(); // Orden cronológico ascendente para preservar orden `rowid`.

    let min_ts = Instante::desde_epoch_ms(0)?;
    let max_ts = Instante::desde_epoch_ms(4_102_444_800_000)?; // 2100-01-01T00:00:00Z

    let mut locales = Vec::new();
    for local in bd.locales().listar()? {
        let loc_id = local.id();
        let productos = bd.productos().listar(loc_id, false)?;
        let insumos = bd.insumos().listar(loc_id, false)?;
        let servicios = bd.servicios().listar(loc_id, false)?;
        let mut recetas = Vec::new();
        let mut precios = Vec::new();
        let mut fichas_costo = Vec::new();
        for prod in &productos {
            let receta = bd.productos().obtener_receta(loc_id, prod.id())?;
            if !receta.ingredientes().is_empty() {
                recetas.push(receta);
            }
            let mut hist_p = bd.precios().listar_historial(loc_id, prod.id())?;
            hist_p.reverse();
            precios.extend(hist_p);
            let mut hist_f = bd.precios().listar_fichas_costo(loc_id, prod.id())?;
            hist_f.reverse();
            fichas_costo.extend(hist_f);
        }
        let clientes = bd.clientes().listar(loc_id, false)?;
        let tarjetas = bd.perfil().listar_tarjetas(loc_id)?;
        let telefonos = bd.perfil().listar_telefonos(loc_id)?;
        let mut turnos = bd.turnos().listar(loc_id)?;
        turnos.reverse();
        let mut movimientos_caja = Vec::new();
        for turno in &turnos {
            movimientos_caja.extend(bd.turnos().listar_movimientos(loc_id, turno.id())?);
        }
        let ventas = bd.ventas().listar_por_rango(loc_id, min_ts, max_ts)?;
        let gestiones_inventario = bd.gestion().listar_gestiones(loc_id, min_ts, max_ts)?;
        let movimientos_stock = bd.gestion().listar_todos_movimientos_stock(loc_id)?;

        let mut comandos_sync = Vec::new();
        for estado in [
            EstadoComandoSync::Pendiente,
            EstadoComandoSync::Enviado,
            EstadoComandoSync::Aplicado,
            EstadoComandoSync::Rechazado,
        ] {
            comandos_sync.extend(bd.sync().listar_comandos_por_estado(loc_id, estado)?);
        }
        let vinculaciones = bd.sync().listar_vinculaciones(loc_id, false)?;
        let mut auditoria = bd.auditoria().listar_por_local(loc_id, u32::MAX)?;
        auditoria.reverse();

        locales.push(DatosLocalInstantanea {
            local,
            productos,
            insumos,
            servicios,
            recetas,
            clientes,
            tarjetas,
            telefonos,
            turnos,
            ventas,
            movimientos_caja,
            precios,
            fichas_costo,
            gestiones_inventario,
            movimientos_stock,
            comandos_sync,
            vinculaciones,
            auditoria,
        });
    }

    Ok(InstantaneaMultiLocal {
        version_instantanea: VERSION_INSTANTANEA,
        negocio_id: Some(negocio_id),
        version_esquema_bd: pragmas.user_version,
        perfil,
        configuracion,
        licencias,
        locales,
    })
}

fn resolver_negocio_id(inst: &InstantaneaMultiLocal) -> AppResult<NegocioId> {
    let mut valores = inst
        .configuracion
        .iter()
        .filter(|(clave, _)| clave == "negocio_id");
    let id_config = valores
        .next()
        .map(|(_, valor)| NegocioId::parsear(valor.clone()))
        .transpose()
        .map_err(|_| VXPMError::RespaldoCorrupto)?;
    if valores.next().is_some() {
        return Err(VXPMError::RespaldoCorrupto);
    }

    let id_cabecera = inst
        .negocio_id
        .as_ref()
        .map(|id| NegocioId::parsear(id.as_str()))
        .transpose()
        .map_err(|_| VXPMError::RespaldoCorrupto)?;

    match (id_cabecera, id_config) {
        (Some(id_cabecera), Some(id_config)) if id_cabecera == id_config => Ok(id_cabecera),
        (Some(_), Some(_)) => Err(VXPMError::RespaldoCorrupto),
        (Some(id), None) | (None, Some(id)) => Ok(id),
        (None, None) => Ok(NegocioId::nuevo()),
    }
}

/// Pobla una [`BaseDatos`] vacía con `inst` y valida `foreign_key_check` + `integrity_check`.
pub fn poblar_base_vacia(destino: &mut BaseDatos, inst: &InstantaneaMultiLocal) -> AppResult<()> {
    if inst.version_instantanea != VERSION_INSTANTANEA
        || inst.version_esquema_bd > VERSION_ESQUEMA_ACTUAL
    {
        return Err(VXPMError::RespaldoCorrupto);
    }
    let negocio_id = resolver_negocio_id(inst)?;

    destino.transaccion(|tx| {
        for loc_data in &inst.locales {
            tx.locales().crear(&loc_data.local)?;
            for prod in &loc_data.productos {
                tx.productos().crear(prod)?;
            }
            for ins in &loc_data.insumos {
                tx.insumos().crear(ins)?;
            }
            for srv in &loc_data.servicios {
                tx.servicios().crear(srv)?;
            }
            for receta in &loc_data.recetas {
                tx.productos().guardar_receta(receta)?;
            }
            for cli in &loc_data.clientes {
                tx.clientes().crear(cli)?;
            }
            for tarj in &loc_data.tarjetas {
                tx.perfil().guardar_tarjeta(tarj)?;
            }
            for tel in &loc_data.telefonos {
                tx.perfil().guardar_telefono(tel)?;
            }
            // Insertar turnos cerrados primero para respetar el índice parcial único de turno abierto.
            for turno in &loc_data.turnos {
                if turno.estado() == EstadoTurno::Cerrado {
                    restaurar_turno(tx.turnos(), turno)?;
                }
            }
            for turno in &loc_data.turnos {
                if turno.estado() != EstadoTurno::Cerrado {
                    restaurar_turno(tx.turnos(), turno)?;
                }
            }
            for venta in &loc_data.ventas {
                tx.ventas().registrar(venta)?;
            }
            for mov in &loc_data.movimientos_caja {
                tx.turnos().registrar_movimiento(mov)?;
            }
            for precio in &loc_data.precios {
                tx.precios().registrar_precio(precio)?;
            }
            for ficha in &loc_data.fichas_costo {
                tx.precios().registrar_ficha_costo(ficha)?;
            }
            for gi in &loc_data.gestiones_inventario {
                tx.gestion().registrar_gestion(gi)?;
            }
            for ms in &loc_data.movimientos_stock {
                tx.gestion().registrar_movimiento_stock(ms)?;
            }
            for cmd in &loc_data.comandos_sync {
                let _ = tx.sync().encolar_si_nuevo(cmd)?;
            }
            for vinc in &loc_data.vinculaciones {
                tx.sync().guardar_vinculacion(vinc)?;
            }
            for aud in &loc_data.auditoria {
                tx.auditoria().registrar(aud)?;
            }
        }

        if let Some(ref perfil) = inst.perfil {
            tx.perfil().guardar_perfil(perfil)?;
        }
        for (clave, valor) in &inst.configuracion {
            if clave != "negocio_id" {
                tx.config().establecer(clave, valor)?;
            }
        }
        tx.config().establecer("negocio_id", negocio_id.as_str())?;
        for lic in &inst.licencias {
            tx.licencias().registrar_estado(lic)?;
        }
        Ok(())
    })?;

    destino.verificar_integridad()?;
    Ok(())
}

fn restaurar_turno(repo: vxpm_data::TurnoRepo<'_>, turno: &Turno) -> AppResult<()> {
    let abierto = Turno::abrir(
        turno.id().clone(),
        turno.local_id().clone(),
        turno.abierto_en(),
        turno.abierto_por(),
        turno.fondo_inicial(),
    )?;
    repo.abrir(&abierto)?;
    match turno.estado() {
        EstadoTurno::Abierto => Ok(()),
        EstadoTurno::PendienteConfirmacionCierre => repo.solicitar_cierre_offline(turno),
        EstadoTurno::Cerrado => repo.cerrar(turno),
    }
}

/// Exporta toda la base multi-local a bytes `.vxpm`, bloqueando a `Rol::Secundaria` (`BKP-10`, `BKP-11`).
pub fn exportar_base_datos<F>(
    bd: &BaseDatos,
    rol: Rol,
    nombre_sugerido: &str,
    opciones: &OpcionesExportacion,
    cancelacion: Option<&BanderaCancelacion>,
    on_progreso: F,
) -> AppResult<(Vec<u8>, ResultadoRespaldo)>
where
    F: FnMut(ProgresoRespaldo),
{
    if rol != Rol::Principal {
        return Err(VXPMError::PermisoDenegado {
            rol: "Secundaria".to_owned(),
        });
    }
    let nombre_archivo = normalizar_nombre_archivo(nombre_sugerido)?;
    let instantanea = capturar_instantanea(bd)?;
    let cantidad_locales = instantanea.locales.len();
    let json =
        serde_json::to_vec(&instantanea).map_err(|_| VXPMError::RespaldoFormatoInvalido)?;
    let (bytes, advertencias) = exportar_con_opciones(&json, opciones, cancelacion, on_progreso)?;
    let resultado = ResultadoRespaldo {
        mensaje: format!("Respaldo guardado: {nombre_archivo}"),
        bytes_totales: bytes.len(),
        cantidad_locales,
        nombre_archivo,
        advertencias,
    };
    Ok((bytes, resultado))
}

/// Valida e importa un archivo `.vxpm` reemplazando **atómicamente** `bd` en memoria (`BKP-06`).
///
/// Esta API de reemplazo explícito no fija una identidad destino. Para restaurar sobre un negocio
/// ya asociado, usar [`restaurar_negocio_en_memoria`] y validar el `NegocioId` esperado.
/// Ante cualquier error (truncado, ajeno, contraseña incorrecta, KDF débil, FK rota),
/// `bd` permanece **100 % intacta**.
#[allow(clippy::too_many_arguments)]
pub fn importar_base_datos_en_memoria<F>(
    bd: &mut BaseDatos,
    clave_bd: &ClaveBaseDatos,
    archivo: &[u8],
    nombre_archivo: &str,
    contrasena: Option<&str>,
    reloj: &dyn Clock,
    cancelacion: Option<&BanderaCancelacion>,
    on_progreso: F,
) -> AppResult<ResultadoRespaldo>
where
    F: FnMut(ProgresoRespaldo),
{
    importar_base_datos_validando_negocio(
        bd,
        clave_bd,
        archivo,
        nombre_archivo,
        contrasena,
        reloj,
        cancelacion,
        None,
        on_progreso,
    )
}

/// Restaura una copia externa solo si pertenece al `NegocioId` esperado (`BP-02`, `BKP-10`).
///
/// La validación ocurre antes de crear staging o reemplazar la base activa; una copia de otro
/// negocio se rechaza sin cambiar datos locales.
#[allow(clippy::too_many_arguments)]
pub fn restaurar_negocio_en_memoria<F>(
    bd: &mut BaseDatos,
    clave_bd: &ClaveBaseDatos,
    archivo: &[u8],
    nombre_archivo: &str,
    contrasena: Option<&str>,
    reloj: &dyn Clock,
    cancelacion: Option<&BanderaCancelacion>,
    negocio_esperado: &NegocioId,
    on_progreso: F,
) -> AppResult<ResultadoRespaldo>
where
    F: FnMut(ProgresoRespaldo),
{
    importar_base_datos_validando_negocio(
        bd,
        clave_bd,
        archivo,
        nombre_archivo,
        contrasena,
        reloj,
        cancelacion,
        Some(negocio_esperado),
        on_progreso,
    )
}

#[allow(clippy::too_many_arguments)]
fn importar_base_datos_validando_negocio<F>(
    bd: &mut BaseDatos,
    clave_bd: &ClaveBaseDatos,
    archivo: &[u8],
    nombre_archivo: &str,
    contrasena: Option<&str>,
    reloj: &dyn Clock,
    cancelacion: Option<&BanderaCancelacion>,
    negocio_esperado: Option<&NegocioId>,
    on_progreso: F,
) -> AppResult<ResultadoRespaldo>
where
    F: FnMut(ProgresoRespaldo),
{
    let nombre = normalizar_nombre_archivo(nombre_archivo)?;
    let (plano, _) = importar_con_progreso(archivo, contrasena, cancelacion, on_progreso)?;
    let instantanea: InstantaneaMultiLocal =
        serde_json::from_slice(&plano).map_err(|_| VXPMError::RespaldoCorrupto)?;
    let negocio_del_respaldo = resolver_negocio_id(&instantanea)?;
    if negocio_esperado.is_some_and(|esperado| esperado != &negocio_del_respaldo) {
        return Err(VXPMError::RespaldoNegocioNoCoincide);
    }
    let mut staging = BaseDatos::abrir_en_memoria_con_reloj(clave_bd, reloj)?;
    poblar_base_vacia(&mut staging, &instantanea)?;

    // Solo aquí —con el 100 % validado— reemplazamos la conexión activa.
    bd.reemplazar_desde(staging);
    Ok(ResultadoRespaldo {
        mensaje: format!("Respaldo importado: {nombre}"),
        bytes_totales: archivo.len(),
        cantidad_locales: instantanea.locales.len(),
        nombre_archivo: nombre,
        advertencias: Vec::new(),
    })
}

/// Valida e importa explícitamente un `.vxpm` sobre un archivo `SQLCipher` en disco usando
/// archivo temporal y reemplazo atómico (`std::fs::rename`), dejando el original intacto ante error.
/// Para una base ya asociada a un negocio, usar [`restaurar_negocio_en_archivo_sqlcipher`].
#[allow(clippy::too_many_arguments)]
pub fn importar_en_archivo_sqlcipher<F>(
    ruta_bd: &std::path::Path,
    clave_bd: &ClaveBaseDatos,
    archivo: &[u8],
    nombre_archivo: &str,
    contrasena: Option<&str>,
    reloj: &dyn Clock,
    cancelacion: Option<&BanderaCancelacion>,
    on_progreso: F,
) -> AppResult<ResultadoRespaldo>
where
    F: FnMut(ProgresoRespaldo),
{
    importar_en_archivo_sqlcipher_validando_negocio(
        ruta_bd,
        clave_bd,
        archivo,
        nombre_archivo,
        contrasena,
        reloj,
        cancelacion,
        None,
        on_progreso,
    )
}

/// Restaura un respaldo en disco solo si corresponde al `NegocioId` esperado (`BP-02`, `BKP-10`).
#[allow(clippy::too_many_arguments)]
pub fn restaurar_negocio_en_archivo_sqlcipher<F>(
    ruta_bd: &std::path::Path,
    clave_bd: &ClaveBaseDatos,
    archivo: &[u8],
    nombre_archivo: &str,
    contrasena: Option<&str>,
    reloj: &dyn Clock,
    cancelacion: Option<&BanderaCancelacion>,
    negocio_esperado: &NegocioId,
    on_progreso: F,
) -> AppResult<ResultadoRespaldo>
where
    F: FnMut(ProgresoRespaldo),
{
    importar_en_archivo_sqlcipher_validando_negocio(
        ruta_bd,
        clave_bd,
        archivo,
        nombre_archivo,
        contrasena,
        reloj,
        cancelacion,
        Some(negocio_esperado),
        on_progreso,
    )
}

#[allow(clippy::too_many_arguments)]
fn importar_en_archivo_sqlcipher_validando_negocio<F>(
    ruta_bd: &std::path::Path,
    clave_bd: &ClaveBaseDatos,
    archivo: &[u8],
    nombre_archivo: &str,
    contrasena: Option<&str>,
    reloj: &dyn Clock,
    cancelacion: Option<&BanderaCancelacion>,
    negocio_esperado: Option<&NegocioId>,
    on_progreso: F,
) -> AppResult<ResultadoRespaldo>
where
    F: FnMut(ProgresoRespaldo),
{
    let nombre = normalizar_nombre_archivo(nombre_archivo)?;
    let (plano, _) = importar_con_progreso(archivo, contrasena, cancelacion, on_progreso)?;
    let instantanea: InstantaneaMultiLocal =
        serde_json::from_slice(&plano).map_err(|_| VXPMError::RespaldoCorrupto)?;
    let negocio_del_respaldo = resolver_negocio_id(&instantanea)?;
    if negocio_esperado.is_some_and(|esperado| esperado != &negocio_del_respaldo) {
        return Err(VXPMError::RespaldoNegocioNoCoincide);
    }

    let ruta_tmp = ruta_bd.with_extension("restaurando.tmp");
    let _ = std::fs::remove_file(&ruta_tmp);
    let resultado_staging = (|| -> AppResult<()> {
        let mut staging = BaseDatos::abrir_archivo_con_reloj(&ruta_tmp, clave_bd, reloj)?;
        poblar_base_vacia(&mut staging, &instantanea)?;
        drop(staging);
        Ok(())
    })();
    if let Err(err) = resultado_staging {
        limpiar_temporales_sqlite(&ruta_tmp);
        return Err(err);
    }

    // Limpia posibles sidecars WAL/SHM del archivo anterior y promueve la nueva BD.
    limpiar_sidecars_sqlite(ruta_bd);
    if std::fs::rename(&ruta_tmp, ruta_bd).is_err() {
        limpiar_temporales_sqlite(&ruta_tmp);
        return Err(VXPMError::AlmacenIo);
    }
    limpiar_sidecars_sqlite(&ruta_tmp);

    Ok(ResultadoRespaldo {
        mensaje: format!("Respaldo importado: {nombre}"),
        bytes_totales: archivo.len(),
        cantidad_locales: instantanea.locales.len(),
        nombre_archivo: nombre,
        advertencias: Vec::new(),
    })
}

fn limpiar_sidecars_sqlite(ruta: &std::path::Path) {
    let base = ruta.as_os_str();
    let mut wal = base.to_os_string();
    wal.push("-wal");
    let _ = std::fs::remove_file(wal);
    let mut shm = base.to_os_string();
    shm.push("-shm");
    let _ = std::fs::remove_file(shm);
}

fn limpiar_temporales_sqlite(ruta: &std::path::Path) {
    let _ = std::fs::remove_file(ruta);
    limpiar_sidecars_sqlite(ruta);
}
