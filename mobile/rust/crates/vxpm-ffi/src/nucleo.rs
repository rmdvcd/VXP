// RUST-09, ARQ-02, ARQ-11, FFI-01..10, SEC-10, USR-05, USR-08
//! Objeto único de fachada [`VXPMCore`] y funciones utilitarias exportadas por `UniFFI`.

use std::collections::BTreeMap;
use std::net::{TcpListener, UdpSocket};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use vxpm_core::{
    normalizar_permisos, permiso_habilitado, permisos_por_rol, AppResult, Cantidad, Clock, Cup,
    DispositivoId, EntidadId, FixedClock, Hex, Instante, LocalId, ModoUso, OperacionId,
    PermisoOperativo, Rol, SystemClock, VXPMError, ZONA_HORARIA_CUBA,
};
use vxpm_crypto::{llenar_aleatorio, ClavePublicaEd25519, ParametrosKdf};
use vxpm_data::{BaseDatos, ClaveBaseDatos, LONGITUD_CLAVE_BD, VERSION_ESQUEMA_ACTUAL};
use vxpm_domain::model::{
    AccionAuditoria, ClienteFijo, ComandoSync, ConteoCaja, DatosTransferencia, DenominacionCup,
    DetalleVenta, EstadoComandoSync, EstadoTurno, Insumo, Local, MetodoPago, MovimientoStock,
    Perfil, PrecioHistorico, Producto, RegistroAuditoria, ResumenTurno, Servicio, TarjetaCobro,
    TelefonoCobro, TipoLicencia, TipoMovimientoCaja, TipoMovimientoStock, Turno, UnidadMedida,
    Venta, Vinculacion,
};
use vxpm_domain::usecase::AdvertenciaDominio;
use vxpm_licencia::{
    extraer_codigo_desde_entrada, modo_desarrollo_disponible, DestinoRaiz, DeviceId,
    LicenseManager, LicenseState, MotivoRechazo, RegistroTrial, SubToken, TrustDirectory,
    VerificadorPermisoSecundaria,
};
use vxpm_multilocal::{Consolidado, ContextoDispositivo, LocalActivo, LocalManager, ResumenLocal};
use vxpm_respaldo::{
    exportar_base_datos, importar_base_datos_en_memoria, importar_en_archivo_sqlcipher,
    restaurar_negocio_en_archivo_sqlcipher, restaurar_negocio_en_memoria, OpcionesExportacion,
    PoliticaContrasena, RespaldoPrevio, ResultadoRespaldo, TAMANO_CHUNK_POR_DEFECTO,
};
use vxpm_sync::{
    atender_sesion_principal, conectar_tcp, construir_estado_snapshot, descubrir_principales_lan,
    detectar_ip_local_probable, ejecutar_sesion_secundaria, guardar_config_sync,
    guardar_emparejamiento_desde_qr, leer_revocaciones_entregadas, leer_transporte_preferido,
    listar_conflictos, obtener_emparejamiento, obtener_o_crear_identidad, preparar_config_hotspot,
    programar_cierre_remoto, registrar_edicion_local_mutable, registrar_error_sync,
    registrar_token_qr_activo, resolver_conflicto, responder_si_consulta, AnuncioPrincipal,
    AvisoSync, BandejaComandos, CapacidadHotspot, ConfigHotspot, ConflictoSync, EstadoSyncSnapshot,
    ModoTransporte, ParametrosQrVinculacion, PoliticaConflicto, QrVinculacion, ReintentoConexion,
    ResolucionConflicto, ResultadoCicloSync, SobreComando, TipoComandoPayload,
    PUERTO_DESCUBRIMIENTO_UDP, VERSION_PROTOCOLO_SYNC,
};

use crate::dto::{
    AbrirTurnoEntrada, AnuncioPrincipalDto, AplicarSubTokenEntrada, AvisoSyncDto,
    CerrarTurnoEntrada, ClienteFijoDto, ComandoSyncDto, ConfigCoreDto, ConfigHotspotDto,
    ConfigurarSyncEntrada, ConflictoSyncDto, ConsolidadoDto, CrearClienteEntrada,
    CrearInsumoEntrada, CrearProductoEntrada, CrearServicioEntrada, DenominacionConteoDto,
    DestinoRaizDto, DetalleVentaDto, EstadoComandoSyncDto, EstadoLicenciaDto, EstadoSyncDto,
    EstadoTurnoDto, InfoNucleoDto, InsumoDto, LocalActivoDto, LocalDto, MetodoPagoDto,
    ModoTransporteDto, ModoUsoDto, PerfilDto, PoliticaConflictoDto, PrecioHistoricoDto,
    ProductoDto, QrVinculacionDto, RegistrarVentaEntrada, RegistroAuditoriaDto,
    ResolucionConflictoDto, RespaldoExportadoDto, ResultadoProductoDto, ResultadoRespaldoDto,
    ResultadoSyncDto, ResumenLocalDto, RevincularEntrada, RolDto, ServicioDto, TarjetaCobroDto,
    TelefonoCobroDto, TipoLicenciaDto, TurnoDto, VentaDto, VinculacionDto,
    VincularSecundariaEntrada, MAX_BYTES_RESPALDO_FFI,
};
use crate::dto::{EstadoActualizacionDto, InfoActualizacionDto};
use crate::error::{ejecutar_async, ejecutar_seguro, FfiResult};

const VERSION_APP: &str = env!("CARGO_PKG_VERSION");
const CLAVE_CFG_TRIAL: &str = "licencia_trial_json";
const CLAVE_CFG_CODIGO_LIC: &str = "licencia_codigo_gl1";
const CLAVE_CFG_ROL: &str = "dispositivo_rol";
const CLAVE_CFG_MODO: &str = "dispositivo_modo_uso";
const CLAVE_CFG_LOCAL_ASIG: &str = "dispositivo_local_asignado_id";
const CLAVE_CFG_REVOCADO_EN: &str = "dispositivo_acceso_revocado_en_ms";
const CLAVE_CFG_PERMISOS: &str = "dispositivo_permisos_operativos_json";
const CLAVE_CFG_NOMBRES_VINC: &str = "vinculacion_nombres_json";
const MAX_NOMBRE_EMPLEADO: usize = 80;

enum RelojNucleo {
    Sistema(SystemClock),
    Fijo(FixedClock),
}

impl RelojNucleo {
    fn como_clock(&self) -> &dyn Clock {
        match self {
            Self::Sistema(r) => r,
            Self::Fijo(r) => r,
        }
    }
}

struct EstadoInterno {
    bd: BaseDatos,
    ruta_bd: Option<PathBuf>,
    clave_bd: ClaveBaseDatos,
    contexto: ContextoDispositivo,
    modo_uso: ModoUso,
    rol_persistido: bool,
    acceso_revocado_en: Option<Instante>,
    reloj: RelojNucleo,
    licencias: LicenseManager,
    parametros_kdf_respaldo: ParametrosKdf,
    actualizacion: InfoActualizacionDto,
}

struct EntradaAuditoria<'a> {
    entidad: &'a str,
    entidad_id: &'a EntidadId,
    local_id: &'a LocalId,
    accion: AccionAuditoria,
    antes_json: Option<&'a str>,
    despues_json: Option<&'a str>,
    autor: &'a str,
}

impl EstadoInterno {
    fn gestor_locales(&self) -> LocalManager<'_> {
        LocalManager::nuevo(&self.bd, self.contexto.clone())
    }

    const fn local_asignado_id(&self) -> Option<&LocalId> {
        match &self.contexto {
            ContextoDispositivo::Principal => None,
            ContextoDispositivo::Secundaria { local_asignado } => Some(local_asignado),
        }
    }

    fn exigir_no_revocado(&self) -> AppResult<()> {
        if self.contexto.rol() == Rol::Secundaria && self.acceso_revocado_en.is_some() {
            return Err(VXPMError::AccesoRevocado);
        }
        Ok(())
    }

    fn encolar_sync_si_multiusuario(
        &self,
        local_id: &LocalId,
        operacion_id: &OperacionId,
        payload: TipoComandoPayload,
    ) -> AppResult<()> {
        if self.modo_uso != ModoUso::Multiusuario {
            return Ok(());
        }
        let identidad = obtener_o_crear_identidad(&self.bd)?;
        let ahora = self.reloj.como_clock().ahora();
        let disp_id = self.licencias.device_id().as_str();
        let sobre = SobreComando::crear_y_firmar(
            &identidad,
            operacion_id,
            local_id,
            disp_id,
            ahora,
            payload,
        )?;
        let bandeja = BandejaComandos::nueva(&self.bd);
        match self.contexto.rol() {
            Rol::Secundaria => {
                let _ = bandeja.encolar_sobre(&sobre, None)?;
            }
            Rol::Principal => {
                let _ = bandeja.registrar_procesado(&sobre, EstadoComandoSync::Aplicado)?;
            }
        }
        Ok(())
    }

    fn permisos_estado(&self) -> (Vec<String>, Option<String>) {
        let rol = self.contexto.rol();
        let raw = match self.bd.config().obtener(CLAVE_CFG_PERMISOS) {
            Ok(Some(raw)) => raw,
            Ok(None) => return (permisos_por_rol(rol), None),
            Err(_) => {
                return (
                    Vec::new(),
                    Some("No se pudieron leer los permisos del dispositivo.".to_owned()),
                )
            }
        };
        let normalizados = serde_json::from_str::<Vec<String>>(&raw)
            .map_err(|_| VXPMError::Interno)
            .and_then(|valores| normalizar_permisos(&valores));
        match normalizados {
            Ok(permisos) => (permisos, None),
            Err(_) => (
                Vec::new(),
                Some(
                    "La asignación de permisos está dañada; vuelve a vincular el dispositivo."
                        .to_owned(),
                ),
            ),
        }
    }

    fn permisos_efectivos(&self) -> Vec<String> {
        self.permisos_estado().0
    }

    fn guardar_permisos_verificados(&self, valores: &[String]) -> AppResult<()> {
        let normalizados = normalizar_permisos(valores)?;
        let json = serde_json::to_string(&normalizados).map_err(|_| VXPMError::Interno)?;
        self.bd.config().establecer(CLAVE_CFG_PERMISOS, &json)
    }

    fn aplicar_subtoken_verificado(&self, entrada: AplicarSubTokenEntrada) -> AppResult<()> {
        if self.contexto.rol() != Rol::Secundaria {
            return Err(VXPMError::PermisoDenegado {
                rol: self.contexto.rol().etiqueta().to_owned(),
            });
        }
        let token = SubToken::decodificar(&entrada.subtoken)?;
        let bytes: [u8; 32] = Hex::decodificar_fijo(&entrada.clave_publica_principal_hex)?;
        let clave_principal = ClavePublicaEd25519::desde_bytes(bytes)?;
        let ContextoDispositivo::Secundaria { local_asignado } = &self.contexto else {
            return Err(VXPMError::LocalNoAsignado);
        };
        let verificado = VerificadorPermisoSecundaria::verificar(
            &token,
            &clave_principal,
            self.licencias.device_id(),
            local_asignado,
            self.licencias.directorio(),
            self.reloj.como_clock(),
        )?;
        self.guardar_permisos_verificados(&verificado.permisos)
    }

    fn exigir_alguno(&self, permitidos: &[PermisoOperativo]) -> AppResult<()> {
        let efectivos = self.permisos_efectivos();
        if permitidos
            .iter()
            .any(|permiso| permiso_habilitado(self.contexto.rol(), &efectivos, *permiso))
        {
            Ok(())
        } else {
            Err(VXPMError::PermisoDenegado {
                rol: self.contexto.rol().etiqueta().to_owned(),
            })
        }
    }

    fn exigir_permiso(&self, permiso: PermisoOperativo) -> AppResult<()> {
        self.exigir_alguno(&[permiso])
    }

    /// Autoriza la administración del dispositivo por el rol del dueño.
    /// `administration` nunca convierte una Secundaria en un administrador:
    /// las operaciones exclusivas del Principal exigen este guard.
    fn exigir_administracion_dispositivo(&self) -> AppResult<()> {
        self.contexto.exigir_principal()
    }

    /// Auditoría es una lectura local. Principal se autoriza por rol; una
    /// Secundaria necesita un override explícito y el wrapper de contexto la
    /// limita además a `local_asignado`.
    fn exigir_auditoria_local(&self) -> AppResult<()> {
        match self.contexto.rol() {
            Rol::Principal => self.contexto.exigir_principal(),
            Rol::Secundaria => self.exigir_permiso(PermisoOperativo::Administration),
        }
    }

    /// La configuración y el estado global de sincronización pertenecen al
    /// Principal. No se utiliza `administration` como sustituto de ese rol.
    fn exigir_sync_global(&self) -> AppResult<()> {
        self.contexto.exigir_principal()
    }

    /// Lecturas y ciclos de sincronización locales admiten una Secundaria;
    /// `local_asignado_id` sigue siendo el filtro efectivo en cada consulta.
    fn exigir_sync_local(&self) -> AppResult<()> {
        match self.contexto.rol() {
            Rol::Principal => self.contexto.exigir_principal(),
            Rol::Secundaria => Ok(()),
        }
    }

    fn etiqueta_licencia(&mut self) -> &'static str {
        match self.licencias.estado_actual(self.reloj.como_clock()) {
            LicenseState::Trial { .. } => "prueba",
            LicenseState::TrialExpired { .. } => "prueba_expirada",
            LicenseState::Active { .. } => "activa",
            LicenseState::Expired { .. } => "expirada",
            LicenseState::Perpetual { .. } => "perpetua",
            LicenseState::Rejected { .. } => "rechazada",
            LicenseState::None => "sin_licencia",
        }
    }

    fn info_dto(&self, cerrado: bool) -> InfoNucleoDto {
        let (permisos, permisos_error) = self.permisos_estado();
        InfoNucleoDto {
            version: VERSION_APP.to_owned(),
            version_esquema: VERSION_ESQUEMA_ACTUAL,
            rol: convertir_rol_a_dto(self.contexto.rol()),
            modo_uso: convertir_modo_a_dto(self.modo_uso),
            cerrado,
            zona_horaria: ZONA_HORARIA_CUBA.to_owned(),
            modo_desarrollo_disponible: modo_desarrollo_disponible(),
            resumen_dispositivo: self.licencias.device_id().resumen_soporte(),
            local_asignado_id: self.local_asignado_id().map(|id| id.as_str().to_owned()),
            rol_persistido: self.rol_persistido,
            acceso_revocado: self.contexto.rol() == Rol::Secundaria
                && self.acceso_revocado_en.is_some(),
            acceso_revocado_en_ms: if self.contexto.rol() == Rol::Secundaria {
                self.acceso_revocado_en.map(Instante::epoch_ms)
            } else {
                None
            },
            permisos,
            permisos_error,
        }
    }

    /// Restaura rol, modo, local asignado y revocación persistidos en `SQLCipher` (`ARQ-12`, `USR-07`).
    fn restaurar_estado_dispositivo(&mut self) -> AppResult<()> {
        let Some(rol_raw) = self.bd.config().obtener(CLAVE_CFG_ROL)? else {
            return Ok(());
        };
        let modo_raw = self.bd.config().obtener(CLAVE_CFG_MODO)?;
        let modo = match modo_raw.as_deref() {
            Some("MULTIUSUARIO") => ModoUso::Multiusuario,
            Some("MONO_USUARIO") | None => ModoUso::MonoUsuario,
            Some(_) => return Err(VXPMError::BaseDatosError),
        };
        let contexto = match rol_raw.as_str() {
            "PRINCIPAL" => ContextoDispositivo::Principal,
            "SECUNDARIA" => {
                if modo == ModoUso::MonoUsuario {
                    return Err(VXPMError::ModoMonoSoloPrincipal);
                }
                let loc_raw = self
                    .bd
                    .config()
                    .obtener(CLAVE_CFG_LOCAL_ASIG)?
                    .filter(|s| !s.trim().is_empty())
                    .ok_or(VXPMError::LocalNoAsignado)?;
                ContextoDispositivo::Secundaria {
                    local_asignado: LocalId::parsear(loc_raw)?,
                }
            }
            _ => return Err(VXPMError::BaseDatosError),
        };
        let revocado = match self.bd.config().obtener(CLAVE_CFG_REVOCADO_EN)? {
            Some(ms_str) if !ms_str.trim().is_empty() => {
                let ms = ms_str
                    .trim()
                    .parse::<i64>()
                    .map_err(|_| VXPMError::BaseDatosError)?;
                Some(Instante::desde_epoch_ms(ms)?)
            }
            _ => None,
        };
        self.contexto = contexto;
        self.modo_uso = modo;
        self.rol_persistido = true;
        self.acceso_revocado_en = if self.contexto.rol() == Rol::Secundaria {
            revocado
        } else {
            None
        };
        Ok(())
    }

    /// Persiste rol, modo, local asignado y marca de revocación en `SQLCipher` (`ARQ-12`).
    fn persistir_estado_dispositivo(&self) -> AppResult<()> {
        let rol_str = match self.contexto.rol() {
            Rol::Principal => "PRINCIPAL",
            Rol::Secundaria => "SECUNDARIA",
        };
        let modo_str = match self.modo_uso {
            ModoUso::MonoUsuario => "MONO_USUARIO",
            ModoUso::Multiusuario => "MULTIUSUARIO",
        };
        self.bd.config().establecer(CLAVE_CFG_ROL, rol_str)?;
        self.bd.config().establecer(CLAVE_CFG_MODO, modo_str)?;
        match self.local_asignado_id() {
            Some(loc_id) => {
                self.bd
                    .config()
                    .establecer(CLAVE_CFG_LOCAL_ASIG, loc_id.as_str())?;
                self.bd.config().establecer_local_activo(loc_id)?;
            }
            None => {
                self.bd.config().eliminar(CLAVE_CFG_LOCAL_ASIG)?;
            }
        }
        match self.acceso_revocado_en {
            Some(en) if self.contexto.rol() == Rol::Secundaria => {
                self.bd
                    .config()
                    .establecer(CLAVE_CFG_REVOCADO_EN, &en.epoch_ms().to_string())?;
            }
            _ => {
                self.bd.config().eliminar(CLAVE_CFG_REVOCADO_EN)?;
            }
        }
        Ok(())
    }

    fn sincronizar_perfil_rol_modo(&self) -> AppResult<()> {
        if let Some(perfil) = self.bd.perfil().obtener_perfil()? {
            let es_multi_principal =
                self.modo_uso == ModoUso::Multiusuario && self.contexto.rol() == Rol::Principal;
            let actualizado = if es_multi_principal {
                perfil.migrar_a_multiusuario_principal()
            } else {
                Perfil::nuevo(
                    perfil.nombre(),
                    perfil.apellidos(),
                    perfil.ci(),
                    perfil.telefono(),
                    perfil.nombre_negocio(),
                    perfil.logo_path(),
                    perfil.tarjeta_pago_id().cloned(),
                    perfil.telefono_pago_id().cloned(),
                    self.contexto.rol(),
                    self.modo_uso,
                )?
            };
            self.bd.perfil().guardar_perfil(&actualizado)?;
        }
        Ok(())
    }

    fn resolver_contexto_destino(
        &self,
        nuevo_modo: ModoUsoDto,
        nuevo_rol: RolDto,
        local_asignado_id: Option<String>,
        nombre_local_inicial: Option<String>,
    ) -> AppResult<(ContextoDispositivo, ModoUso)> {
        if nuevo_modo == ModoUsoDto::MonoUsuario && nuevo_rol == RolDto::Secundaria {
            return Err(VXPMError::ModoMonoSoloPrincipal);
        }
        // Un dispositivo secundaria no puede autoascenderse ni salir de su
        // local asignado mediante la re-vinculación local. El alta inicial se
        // hace desde Principal; la reasignación posterior pertenece al Principal.
        if self.contexto.rol() == Rol::Secundaria {
            if nuevo_rol == RolDto::Principal {
                return Err(VXPMError::PermisoDenegado {
                    rol: self.contexto.rol().etiqueta().to_owned(),
                });
            }
            let solicitado = local_asignado_id
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty());
            let misma_asignacion = match (self.local_asignado_id(), solicitado) {
                (Some(actual), Some(raw)) => actual.as_str() == raw,
                _ => false,
            };
            let nuevo_local = nombre_local_inicial
                .as_deref()
                .is_some_and(|value| !value.trim().is_empty());
            if !misma_asignacion || nuevo_local {
                return Err(VXPMError::LocalNoAsignado);
            }
        }
        let modo = convertir_modo_desde_dto(nuevo_modo);
        let ctx = match nuevo_rol {
            RolDto::Principal => ContextoDispositivo::Principal,
            RolDto::Secundaria => {
                if let Some(raw) = local_asignado_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    let id = LocalId::parsear(raw.to_owned())?;
                    if self.bd.locales().obtener(&id)?.is_none() {
                        if let Some(nombre) = nombre_local_inicial
                            .as_deref()
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                        {
                            let loc = Local::nuevo(
                                id.clone(),
                                nombre,
                                None,
                                true,
                                self.reloj.como_clock().ahora(),
                            )?;
                            self.bd.locales().crear(&loc)?;
                        } else {
                            return Err(VXPMError::NoEncontrado {
                                entidad: "local".to_owned(),
                            });
                        }
                    }
                    ContextoDispositivo::Secundaria { local_asignado: id }
                } else if let Some(nombre) = nombre_local_inicial
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    let id = LocalId::nuevo();
                    let loc = Local::nuevo(
                        id.clone(),
                        nombre,
                        None,
                        true,
                        self.reloj.como_clock().ahora(),
                    )?;
                    self.bd.locales().crear(&loc)?;
                    ContextoDispositivo::Secundaria { local_asignado: id }
                } else {
                    return Err(VXPMError::LocalNoAsignado);
                }
            }
        };
        Ok((ctx, modo))
    }

    fn registrar_auditoria_si_hay_local(
        &self,
        entidad: &str,
        entidad_id: &EntidadId,
        accion: AccionAuditoria,
        antes_json: Option<&str>,
        despues_json: Option<&str>,
        local_preferido: Option<&LocalId>,
    ) -> AppResult<()> {
        let local_destino = if let Some(pref) = local_preferido {
            Some(pref.clone())
        } else if let Some(asig) = self.local_asignado_id() {
            Some(asig.clone())
        } else {
            let locales = self.bd.locales().listar()?;
            locales.first().map(|l| l.id().clone())
        };
        if let Some(loc_id) = local_destino {
            self.registrar_auditoria(EntradaAuditoria {
                entidad,
                entidad_id,
                local_id: &loc_id,
                accion,
                antes_json,
                despues_json,
                autor: self.contexto.rol().etiqueta(),
            })?;
        }
        Ok(())
    }

    fn cargar_nombres_vinculacion(&self) -> AppResult<BTreeMap<String, String>> {
        match self.bd.config().obtener(CLAVE_CFG_NOMBRES_VINC)? {
            Some(raw) if !raw.trim().is_empty() => {
                Ok(serde_json::from_str(&raw).unwrap_or_default())
            }
            _ => Ok(BTreeMap::new()),
        }
    }

    fn guardar_nombre_vinculacion(&self, dispositivo_id: &str, nombre: &str) -> AppResult<()> {
        let mut mapa = self.cargar_nombres_vinculacion()?;
        mapa.insert(dispositivo_id.to_owned(), nombre.to_owned());
        let json = serde_json::to_string(&mapa).map_err(|_| VXPMError::Interno)?;
        self.bd.config().establecer(CLAVE_CFG_NOMBRES_VINC, &json)
    }

    fn mapa_nombres_locales(&self) -> AppResult<BTreeMap<String, String>> {
        let mut mapa = BTreeMap::new();
        for loc in self.bd.locales().listar()? {
            mapa.insert(loc.id().as_str().to_owned(), loc.nombre().to_owned());
        }
        Ok(mapa)
    }

    fn exigir_local_activo(&self, local_id: &LocalId) -> AppResult<()> {
        let Some(local) = self.bd.locales().obtener(local_id)? else {
            return Err(VXPMError::NoEncontrado {
                entidad: "local".to_owned(),
            });
        };
        local.exigir_activo()
    }

    fn registrar_auditoria(&self, entrada: EntradaAuditoria<'_>) -> AppResult<()> {
        let reg = RegistroAuditoria::nuevo(
            EntidadId::nuevo(),
            entrada.entidad,
            entrada.entidad_id.clone(),
            entrada.local_id.clone(),
            entrada.accion,
            entrada.antes_json,
            entrada.despues_json,
            self.reloj.como_clock().ahora(),
            entrada.autor,
        )?;
        self.bd.auditoria().registrar(&reg)
    }

    fn restaurar_estado_licencia(&mut self) -> AppResult<()> {
        if let Some(trial_json) = self.bd.config().obtener(CLAVE_CFG_TRIAL)? {
            if let Ok(trial) = serde_json::from_str::<RegistroTrial>(&trial_json) {
                let _ = self.licencias.restaurar_trial(trial);
            }
        }
        if let Some(codigo_raw) = self.bd.config().obtener(CLAVE_CFG_CODIGO_LIC)? {
            let reloj = self.reloj.como_clock();
            let _ = self.licencias.activar_desde_entrada(&codigo_raw, reloj);
        }
        Ok(())
    }

    fn persistir_registro_licencia(&self, estado: &LicenseState) -> AppResult<()> {
        let reg = estado.a_registro_local(self.reloj.como_clock().ahora())?;
        self.bd.licencias().registrar_estado(&reg)
    }
}

struct ServidorSyncHandle {
    activo: Arc<AtomicBool>,
    direccion_tcp: String,
    puerto_tcp: u16,
}

impl ServidorSyncHandle {
    fn detener(&self) {
        self.activo.store(false, Ordering::SeqCst);
    }
}

/// Fachada única de `VXPM` (`ARQ-02`, `FFI-01..10`, `SEC-10`).
///
/// Debe instanciarse una vez por proceso. Todos los métodos `async` ejecutan `SQLCipher` y
/// criptografía fuera del hilo de UI mediante `spawn_blocking` con aislamiento `catch_unwind`.
/// [`Self::close`] es idempotente y nunca entra en pánico.
#[derive(uniffi::Object)]
#[uniffi(name = "VXPMCore")]
pub struct VXPMCore {
    estado: Arc<Mutex<Option<EstadoInterno>>>,
    servidor_sync: Arc<Mutex<Option<ServidorSyncHandle>>>,
    rol_cache: Arc<Mutex<RolDto>>,
    modo_cache: Arc<Mutex<ModoUsoDto>>,
    cerrado: Arc<AtomicBool>,
}

impl VXPMCore {
    async fn con_estado<T, F>(&self, op: F) -> FfiResult<T>
    where
        T: Send + 'static,
        F: FnOnce(&mut EstadoInterno) -> AppResult<T> + Send + 'static,
    {
        if self.cerrado.load(Ordering::SeqCst) {
            return Err(VXPMError::InstanciaCerrada.into());
        }
        let estado_arc = Arc::clone(&self.estado);
        ejecutar_async(move || {
            let mut guard = estado_arc.lock().map_err(|_| VXPMError::PanicoInterno)?;
            let interno = guard.as_mut().ok_or(VXPMError::InstanciaCerrada)?;
            op(interno)
        })
        .await
    }

    async fn con_estado_operativo<T, F>(&self, op: F) -> FfiResult<T>
    where
        T: Send + 'static,
        F: FnOnce(&mut EstadoInterno) -> AppResult<T> + Send + 'static,
    {
        self.con_estado(move |st| {
            st.exigir_no_revocado()?;
            st.exigir_alguno(&PermisoOperativo::ALL)?;
            op(st)
        })
        .await
    }

    async fn con_estado_administrativo<T, F>(&self, op: F) -> FfiResult<T>
    where
        T: Send + 'static,
        F: FnOnce(&mut EstadoInterno) -> AppResult<T> + Send + 'static,
    {
        self.con_estado(move |st| {
            st.exigir_no_revocado()?;
            // El rol decide quién administra el dispositivo. Un override de
            // `administration` no puede ascender a una Secundaria; para el
            // Principal, un override vacío sigue revocando el acceso operativo.
            st.exigir_administracion_dispositivo()?;
            st.exigir_alguno(&PermisoOperativo::ALL)?;
            op(st)
        })
        .await
    }

    /// Solo para pruebas de integración rápidas en Rust (usa `ParametrosKdf::minimo_seguro`).
    #[doc(hidden)]
    pub async fn usar_kdf_minimo_para_pruebas(&self) -> FfiResult<()> {
        self.con_estado(|st| {
            st.parametros_kdf_respaldo = ParametrosKdf::minimo_seguro();
            Ok(())
        })
        .await
    }

    /// Construye el núcleo desde un volcado cifrado para pruebas de integración local.
    ///
    /// No se exporta por `UniFFI` para no alterar el contrato de las apps nativas.
    pub fn nuevo_desde_bytes(config: ConfigCoreDto, bytes_bd: &[u8]) -> FfiResult<Arc<Self>> {
        Self::construir(config, Some(bytes_bd))
    }

    /// Exporta la base cifrada completa para persistencia local externa.
    ///
    /// No se exporta por `UniFFI`; conserva el cifrado autenticado del volcado.
    pub async fn exportar_bd_cifrada(&self) -> FfiResult<Vec<u8>> {
        self.con_estado(|st| st.bd.exportar_bytes_cifrados(&st.clave_bd))
            .await
    }

    fn construir(config: ConfigCoreDto, bytes_bd: Option<&[u8]>) -> FfiResult<Arc<Self>> {
        ejecutar_seguro(move || {
            let clave_bytes: [u8; LONGITUD_CLAVE_BD] = Hex::decodificar_fijo(&config.clave_bd_hex)?;
            let clave_bd = ClaveBaseDatos::desde_bytes(clave_bytes);

            if config.modo_uso == ModoUsoDto::MonoUsuario && config.rol == RolDto::Secundaria {
                return Err(VXPMError::ModoMonoSoloPrincipal);
            }
            let contexto = match config.rol {
                RolDto::Principal => ContextoDispositivo::Principal,
                RolDto::Secundaria => {
                    let raw = config
                        .local_asignado_id
                        .as_deref()
                        .ok_or(VXPMError::LocalNoAsignado)?;
                    ContextoDispositivo::Secundaria {
                        local_asignado: LocalId::parsear(raw.to_owned())?,
                    }
                }
            };

            let reloj = match config.epoch_ms_fijo {
                Some(ms) => RelojNucleo::Fijo(FixedClock::desde_epoch_ms(ms)?),
                None => RelojNucleo::Sistema(SystemClock),
            };

            let (bd, ruta_bd) = if let Some(bytes) = bytes_bd {
                (
                    BaseDatos::abrir_desde_bytes_cifrados(&clave_bd, bytes, reloj.como_clock())?,
                    None,
                )
            } else {
                match config
                    .ruta_bd
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    Some(ruta_str) => {
                        let ruta = PathBuf::from(ruta_str);
                        let db = BaseDatos::abrir_archivo_con_reloj(
                            &ruta,
                            &clave_bd,
                            reloj.como_clock(),
                        )?;
                        (db, Some(ruta))
                    }
                    None => (
                        BaseDatos::abrir_en_memoria_con_reloj(&clave_bd, reloj.como_clock())?,
                        None,
                    ),
                }
            };

            let device_id = parsear_o_derivar_device_id(&config.device_id)?;
            let directorio = match config.directorio_trust_json.as_deref() {
                Some(json) => TrustDirectory::desde_json(json)?,
                None => TrustDirectory::bootstrap()?,
            };
            let licencias = LicenseManager::nuevo(device_id, directorio);

            let mut interno = EstadoInterno {
                bd,
                ruta_bd,
                clave_bd,
                contexto,
                modo_uso: convertir_modo_desde_dto(config.modo_uso),
                rol_persistido: false,
                acceso_revocado_en: None,
                reloj,
                licencias,
                parametros_kdf_respaldo: ParametrosKdf::por_defecto(),
                actualizacion: InfoActualizacionDto {
                    version_actual: env!("CARGO_PKG_VERSION").to_owned(),
                    version_disponible: None,
                    obligatoria: false,
                    notas_lanzamiento: None,
                    estado: EstadoActualizacionDto::AlDia,
                    progreso_pct: 0,
                    respaldo_previo_ruta: None,
                    requiere_reinicio: false,
                },
            };
            interno.restaurar_estado_dispositivo()?;
            // BP-02: asignar identidad a instalaciones Principal heredadas con sucursales,
            // pero no a una instalación nueva vacía que debe poder restaurar su primer respaldo.
            if interno.contexto.rol() == Rol::Principal
                && interno.bd.config().obtener_id_negocio()?.is_none()
                && !interno.bd.locales().listar()?.is_empty()
            {
                interno.bd.config().obtener_o_crear_id_negocio()?;
            }
            interno.restaurar_estado_licencia()?;
            let rol_inicial = convertir_rol_a_dto(interno.contexto.rol());
            let modo_inicial = convertir_modo_a_dto(interno.modo_uso);

            Ok(Arc::new(Self {
                estado: Arc::new(Mutex::new(Some(interno))),
                servidor_sync: Arc::new(Mutex::new(None)),
                rol_cache: Arc::new(Mutex::new(rol_inicial)),
                modo_cache: Arc::new(Mutex::new(modo_inicial)),
                cerrado: Arc::new(AtomicBool::new(false)),
            }))
        })
    }
}

#[uniffi::export(name = "VXPMCore")]
impl VXPMCore {
    /// Inicializa una instancia única de `VXPMCore` abriendo `SQLCipher` (`FFI-05`, `DB-20`).
    #[uniffi::constructor]
    pub fn new(config: ConfigCoreDto) -> FfiResult<Arc<Self>> {
        Self::construir(config, None)
    }

    /// Versión semántica del núcleo (`VERSION`).
    #[must_use]
    pub fn version(&self) -> String {
        VERSION_APP.to_owned()
    }

    /// Rol actual en tiempo de ejecución (`Principal` o `Secundaria`, `FFI-10`, `ARQ-11`).
    #[must_use]
    pub fn rol(&self) -> RolDto {
        self.rol_cache
            .lock()
            .map_or(RolDto::Secundaria, |guard| *guard)
    }

    /// Modo de uso actual (`MonoUsuario` o `Multiusuario`, `USR-01`, `USR-02`).
    #[must_use]
    pub fn modo_uso(&self) -> ModoUsoDto {
        self.modo_cache
            .lock()
            .map_or(ModoUsoDto::MonoUsuario, |guard| *guard)
    }

    /// Indica si la instancia ya fue cerrada con [`Self::close`].
    #[must_use]
    pub fn esta_cerrado(&self) -> bool {
        self.cerrado.load(Ordering::SeqCst)
    }

    /// Cierra la base de datos y libera recursos. **Idempotente**: doble `close()` no hace *panic* (`FFI-05`).
    pub fn close(&self) -> FfiResult<()> {
        ejecutar_seguro(|| {
            self.cerrado.store(true, Ordering::SeqCst);
            if let Ok(mut srv) = self.servidor_sync.lock() {
                if let Some(handle) = srv.take() {
                    handle.detener();
                }
            }
            if let Ok(mut guard) = self.estado.lock() {
                drop(guard.take());
            }
            Ok(())
        })
    }
}

#[uniffi::export(async_runtime = "tokio", name = "VXPMCore")]
impl VXPMCore {
    /// Devuelve metadatos seguros de diagnóstico del núcleo.
    pub async fn info_nucleo(&self) -> FfiResult<InfoNucleoDto> {
        let cerrado = self.cerrado.load(Ordering::SeqCst);
        self.con_estado(move |st| Ok(st.info_dto(cerrado))).await
    }

    /// Verifica y persiste los módulos concedidos por un `SubToken` del principal.
    /// Ninguna lista de permisos enviada por la UI se acepta como autorización.
    pub async fn aplicar_subtoken(
        &self,
        entrada: AplicarSubTokenEntrada,
    ) -> FfiResult<InfoNucleoDto> {
        self.con_estado(move |st| {
            st.exigir_no_revocado()?;
            // Esta es la vía de reparación: se permite aunque el override
            // almacenado esté vacío o dañado, pero el token debe verificar.
            st.aplicar_subtoken_verificado(entrada)?;
            Ok(st.info_dto(false))
        })
        .await
    }

    /// Configura y persiste el rol/modo en el primer arranque o actualiza el modo del `Principal`
    /// (`ARQ-11`, `ARQ-12`, `ARQ-13`, `USR-05`).
    ///
    /// Si el rol ya fue persistido y se intenta cambiar (`Principal` ↔ `Secundaria`) o reasignar
    /// el local de una `Secundaria`, devuelve `MVX-ROL-002` exigiendo [`Self::revincular_dispositivo`].
    pub async fn cambiar_rol_y_modo(
        &self,
        nuevo_modo: ModoUsoDto,
        nuevo_rol: RolDto,
        local_asignado_id: Option<String>,
    ) -> FfiResult<InfoNucleoDto> {
        let rol_cache = Arc::clone(&self.rol_cache);
        let modo_cache = Arc::clone(&self.modo_cache);
        self.con_estado(move |st| {
            if nuevo_modo == ModoUsoDto::MonoUsuario && nuevo_rol == RolDto::Secundaria {
                return Err(VXPMError::ModoMonoSoloPrincipal);
            }
            let rol_destino = convertir_rol_desde_dto(nuevo_rol);
            if st.rol_persistido {
                if st.contexto.rol() != rol_destino {
                    return Err(VXPMError::RevincularRequerida);
                }
                if st.contexto.rol() == Rol::Secundaria {
                    let actual_loc = st.local_asignado_id().map(LocalId::as_str);
                    let nuevo_loc = local_asignado_id
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty());
                    if actual_loc != nuevo_loc || nuevo_modo != ModoUsoDto::Multiusuario {
                        return Err(VXPMError::RevincularRequerida);
                    }
                }
            }
            if st.contexto.rol() == Rol::Principal
                && nuevo_modo == ModoUsoDto::MonoUsuario
                && !st.bd.sync().listar_todas_vinculaciones(true)?.is_empty()
            {
                return Err(VXPMError::RevincularRequerida);
            }
            let contexto_previo = st.contexto.clone();
            let modo_previo = st.modo_uso;
            let (nuevo_ctx, modo) =
                st.resolver_contexto_destino(nuevo_modo, nuevo_rol, local_asignado_id, None)?;
            st.contexto = nuevo_ctx;
            st.modo_uso = modo;
            if st.contexto != contexto_previo || st.modo_uso != modo_previo {
                st.bd.config().eliminar(CLAVE_CFG_PERMISOS)?;
            }
            st.rol_persistido = true;
            if st.contexto.rol() == Rol::Principal {
                st.acceso_revocado_en = None;
            }
            st.persistir_estado_dispositivo()?;
            st.sincronizar_perfil_rol_modo()?;
            if let Ok(mut g) = rol_cache.lock() {
                *g = nuevo_rol;
            }
            if let Ok(mut g) = modo_cache.lock() {
                *g = nuevo_modo;
            }
            Ok(st.info_dto(false))
        })
        .await
    }

    /// Migra un dispositivo `Principal` de `MonoUsuario` a `Multiusuario` sin perder datos
    /// (**solo `Principal`**, `USR-05`, `RISK-06`). Idempotente si ya está en `Multiusuario`.
    pub async fn migrar_a_multiusuario(&self) -> FfiResult<InfoNucleoDto> {
        let rol_cache = Arc::clone(&self.rol_cache);
        let modo_cache = Arc::clone(&self.modo_cache);
        self.con_estado_administrativo(move |st| {
            st.contexto.exigir_principal()?;
            let antes = if st.modo_uso == ModoUso::MonoUsuario {
                "{\"modo\":\"MONO_USUARIO\",\"rol\":\"PRINCIPAL\"}"
            } else {
                "{\"modo\":\"MULTIUSUARIO\",\"rol\":\"PRINCIPAL\"}"
            };
            let ya_multi = st.modo_uso == ModoUso::Multiusuario;
            st.modo_uso = ModoUso::Multiusuario;
            st.rol_persistido = true;
            st.acceso_revocado_en = None;
            st.persistir_estado_dispositivo()?;
            st.sincronizar_perfil_rol_modo()?;
            if !ya_multi {
                let ent_id = EntidadId::nuevo();
                st.registrar_auditoria_si_hay_local(
                    "dispositivo",
                    &ent_id,
                    AccionAuditoria::Actualizar,
                    Some(antes),
                    Some("{\"modo\":\"MULTIUSUARIO\",\"rol\":\"PRINCIPAL\"}"),
                    None,
                )?;
            }
            if let Ok(mut g) = rol_cache.lock() {
                *g = RolDto::Principal;
            }
            if let Ok(mut g) = modo_cache.lock() {
                *g = ModoUsoDto::Multiusuario;
            }
            Ok(st.info_dto(false))
        })
        .await
    }

    /// Re-vincula explícitamente este dispositivo para cambiar su rol/modo/local persistido sin
    /// reinstalar la aplicación (`ARQ-12`, `USR-01..04`). Limpia el estado de revocación previa.
    pub async fn revincular_dispositivo(
        &self,
        entrada: RevincularEntrada,
    ) -> FfiResult<InfoNucleoDto> {
        let rol_cache = Arc::clone(&self.rol_cache);
        let modo_cache = Arc::clone(&self.modo_cache);
        self.con_estado(move |st| {
            if !entrada.confirmar_cambio_rol {
                return Err(VXPMError::RevincularRequerida);
            }
            let rol_previo = st.contexto.rol().etiqueta().to_owned();
            let (nuevo_ctx, modo) = st.resolver_contexto_destino(
                entrada.nuevo_modo,
                entrada.nuevo_rol,
                entrada.local_asignado_id,
                entrada.nombre_local_inicial,
            )?;
            st.contexto = nuevo_ctx;
            st.modo_uso = modo;
            st.rol_persistido = true;
            st.acceso_revocado_en = None;
            st.bd.config().eliminar(CLAVE_CFG_PERMISOS)?;
            st.persistir_estado_dispositivo()?;
            st.sincronizar_perfil_rol_modo()?;
            let ent_id = EntidadId::nuevo();
            let antes = format!("{{\"rol\":\"{rol_previo}\"}}");
            let despues = format!("{{\"rol\":\"{}\"}}", st.contexto.rol().etiqueta());
            st.registrar_auditoria_si_hay_local(
                "dispositivo",
                &ent_id,
                AccionAuditoria::Actualizar,
                Some(&antes),
                Some(&despues),
                None,
            )?;
            if let Ok(mut g) = rol_cache.lock() {
                *g = entrada.nuevo_rol;
            }
            if let Ok(mut g) = modo_cache.lock() {
                *g = entrada.nuevo_modo;
            }
            Ok(st.info_dto(false))
        })
        .await
    }

    // ────────────── EMPLEADOS / VINCULACIONES (`DB-18`, `USR-02`, `USR-06`, `USR-07`, `UI-11`) ──────────────

    /// Vincula un dispositivo secundario a un local activo (**solo `Principal` en `Multiusuario`**).
    pub async fn vincular_secundaria(
        &self,
        entrada: VincularSecundariaEntrada,
    ) -> FfiResult<VinculacionDto> {
        self.con_estado_administrativo(move |st| {
            st.contexto.exigir_principal()?;
            if st.modo_uso != ModoUso::Multiusuario {
                return Err(VXPMError::ModoMultiusuarioRequerido);
            }
            let nombre = entrada.nombre_empleado.trim();
            if nombre.is_empty() {
                return Err(VXPMError::CampoVacio {
                    campo: "nombre del empleado".to_owned(),
                });
            }
            if nombre.chars().count() > MAX_NOMBRE_EMPLEADO {
                return Err(VXPMError::CampoDemasiadoLargo {
                    campo: "nombre del empleado".to_owned(),
                    maximo: MAX_NOMBRE_EMPLEADO,
                });
            }
            let loc_id = LocalId::parsear(entrada.local_id)?;
            st.exigir_local_activo(&loc_id)?;
            let disp_id = DispositivoId::parsear(entrada.dispositivo_id)?;
            let clave_raw = entrada.clave_publica_hex.as_deref().map(str::trim);
            let clave_hex = if let Some(raw) = clave_raw.filter(|s| !s.is_empty()) {
                raw.to_owned()
            } else {
                let mut buf = [0_u8; 32];
                llenar_aleatorio(&mut buf)?;
                Hex::codificar(&buf)
            };
            let ahora = st.reloj.como_clock().ahora();
            let vinc = Vinculacion::nueva(
                EntidadId::nuevo(),
                Rol::Secundaria,
                loc_id.clone(),
                disp_id.clone(),
                &clave_hex,
                ahora,
            )?;
            st.bd.sync().guardar_vinculacion(&vinc)?;
            st.guardar_nombre_vinculacion(disp_id.as_str(), nombre)?;
            let despues = format!(
                "{{\"dispositivo_id\":\"{}\",\"local_id\":\"{}\"}}",
                disp_id.as_str(),
                loc_id.as_str()
            );
            st.registrar_auditoria(EntradaAuditoria {
                entidad: "vinculacion",
                entidad_id: vinc.id(),
                local_id: &loc_id,
                accion: AccionAuditoria::Crear,
                antes_json: None,
                despues_json: Some(&despues),
                autor: st.contexto.rol().etiqueta(),
            })?;
            let nombres = st.cargar_nombres_vinculacion()?;
            let locales = st.mapa_nombres_locales()?;
            let conf = leer_revocaciones_entregadas(&st.bd)?;
            Ok(vinculacion_a_dto(&vinc, &nombres, &locales, &conf))
        })
        .await
    }

    /// Lista los dispositivos secundarios vinculados (**solo `Principal`**, `DB-18`, `UI-11`).
    pub async fn listar_vinculaciones(
        &self,
        local_id: Option<String>,
        solo_activas: bool,
    ) -> FfiResult<Vec<VinculacionDto>> {
        self.con_estado_administrativo(move |st| {
            st.contexto.exigir_principal()?;
            let recortado = local_id.as_deref().map(str::trim);
            let filtro = recortado.filter(|s| !s.is_empty());
            let lista = match filtro {
                Some(raw) => {
                    let loc = LocalId::parsear(raw.to_owned())?;
                    st.bd.sync().listar_vinculaciones(&loc, solo_activas)?
                }
                None => st.bd.sync().listar_todas_vinculaciones(solo_activas)?,
            };
            let nombres = st.cargar_nombres_vinculacion()?;
            let locales = st.mapa_nombres_locales()?;
            let conf = leer_revocaciones_entregadas(&st.bd)?;
            Ok(lista
                .iter()
                .map(|v| vinculacion_a_dto(v, &nombres, &locales, &conf))
                .collect())
        })
        .await
    }

    /// Reasigna una secundaria activa a otro local activo (**solo `Principal`**, `USR-06`).
    pub async fn reasignar_local_secundaria(
        &self,
        dispositivo_id: String,
        nuevo_local_id: String,
    ) -> FfiResult<VinculacionDto> {
        self.con_estado_administrativo(move |st| {
            st.contexto.exigir_principal()?;
            if st.modo_uso != ModoUso::Multiusuario {
                return Err(VXPMError::ModoMultiusuarioRequerido);
            }
            let disp_id = DispositivoId::parsear(dispositivo_id)?;
            let nuevo_loc = LocalId::parsear(nuevo_local_id)?;
            st.exigir_local_activo(&nuevo_loc)?;
            let previa = st
                .bd
                .sync()
                .obtener_vinculacion_por_dispositivo(&disp_id)?
                .ok_or_else(|| VXPMError::NoEncontrado {
                    entidad: "vinculacion".to_owned(),
                })?;
            let antes = format!("{{\"local_id\":\"{}\"}}", previa.local_id().as_str());
            let actualizada = st
                .bd
                .sync()
                .reasignar_local_vinculacion(&disp_id, &nuevo_loc)?;
            let despues = format!("{{\"local_id\":\"{}\"}}", nuevo_loc.as_str());
            st.registrar_auditoria(EntradaAuditoria {
                entidad: "vinculacion",
                entidad_id: actualizada.id(),
                local_id: &nuevo_loc,
                accion: AccionAuditoria::Actualizar,
                antes_json: Some(&antes),
                despues_json: Some(&despues),
                autor: st.contexto.rol().etiqueta(),
            })?;
            let nombres = st.cargar_nombres_vinculacion()?;
            let locales = st.mapa_nombres_locales()?;
            let conf = leer_revocaciones_entregadas(&st.bd)?;
            Ok(vinculacion_a_dto(&actualizada, &nombres, &locales, &conf))
        })
        .await
    }

    /// Revoca el acceso de un dispositivo secundario (**solo `Principal`**, `USR-07`, `SEC-11`).
    pub async fn revocar_secundaria(
        &self,
        local_id: String,
        dispositivo_id: String,
    ) -> FfiResult<VinculacionDto> {
        self.con_estado_administrativo(move |st| {
            st.contexto.exigir_principal()?;
            let loc_id = LocalId::parsear(local_id)?;
            let disp_id = DispositivoId::parsear(dispositivo_id)?;
            let ahora = st.reloj.como_clock().ahora();
            st.bd.sync().revocar_vinculacion(&loc_id, &disp_id, ahora)?;
            programar_cierre_remoto(
                &st.bd,
                disp_id.as_str(),
                "Acceso revocado por el dispositivo principal.",
                true,
            )?;
            let revocada = st
                .bd
                .sync()
                .obtener_vinculacion_por_dispositivo(&disp_id)?
                .ok_or_else(|| VXPMError::NoEncontrado {
                    entidad: "vinculacion".to_owned(),
                })?;
            let despues = format!(
                "{{\"dispositivo_id\":\"{}\",\"revocada_en_ms\":{}}}",
                disp_id.as_str(),
                ahora.epoch_ms()
            );
            st.registrar_auditoria(EntradaAuditoria {
                entidad: "vinculacion",
                entidad_id: revocada.id(),
                local_id: &loc_id,
                accion: AccionAuditoria::Revocar,
                antes_json: Some("{\"activa\":true}"),
                despues_json: Some(&despues),
                autor: st.contexto.rol().etiqueta(),
            })?;
            let nombres = st.cargar_nombres_vinculacion()?;
            let locales = st.mapa_nombres_locales()?;
            let conf = leer_revocaciones_entregadas(&st.bd)?;
            Ok(vinculacion_a_dto(&revocada, &nombres, &locales, &conf))
        })
        .await
    }

    /// Marca localmente una `Secundaria` como revocada por el `Principal` y bloquea sus
    /// operaciones con `MVX-ROL-003` hasta una nueva re-vinculación (`USR-07`).
    pub async fn aplicar_revocacion_local(
        &self,
        motivo: Option<String>,
    ) -> FfiResult<InfoNucleoDto> {
        self.con_estado(move |st| {
            if st.contexto.rol() != Rol::Secundaria {
                return Err(VXPMError::PermisoDenegado {
                    rol: st.contexto.rol().etiqueta().to_owned(),
                });
            }
            let ahora = st.reloj.como_clock().ahora();
            st.acceso_revocado_en = Some(ahora);
            st.rol_persistido = true;
            st.persistir_estado_dispositivo()?;
            let ent_id = EntidadId::nuevo();
            let detalle = motivo
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("revocada_por_principal");
            let despues = format!(
                "{{\"acceso_revocado\":true,\"motivo\":{}}}",
                serde_json::to_string(detalle).unwrap_or_else(|_| "\"revocada\"".to_owned())
            );
            st.registrar_auditoria_si_hay_local(
                "dispositivo",
                &ent_id,
                AccionAuditoria::Revocar,
                Some("{\"acceso_revocado\":false}"),
                Some(&despues),
                None,
            )?;
            Ok(st.info_dto(false))
        })
        .await
    }

    // ────────────────────────── LOCALES (`MOD-20`, `LOC-01..07`) ──────────────────────────

    /// Crea un nuevo local (**solo `Principal`**, `LOC-01`).
    pub async fn crear_local(
        &self,
        nombre: String,
        direccion: Option<String>,
    ) -> FfiResult<LocalDto> {
        self.con_estado_administrativo(move |st| {
            st.contexto.exigir_principal()?;
            let loc = st.gestor_locales().crear_local(
                &nombre,
                direccion.as_deref(),
                st.reloj.como_clock(),
            )?;
            Ok(local_a_dto(&loc))
        })
        .await
    }

    /// Edita nombre y dirección de un local (**solo `Principal`**, `LOC-01`).
    pub async fn editar_local(
        &self,
        local_id: String,
        nuevo_nombre: String,
        nueva_direccion: Option<String>,
    ) -> FfiResult<LocalDto> {
        self.con_estado_administrativo(move |st| {
            st.contexto.exigir_principal()?;
            let id = LocalId::parsear(local_id)?;
            let loc =
                st.gestor_locales()
                    .editar_local(&id, &nuevo_nombre, nueva_direccion.as_deref())?;
            Ok(local_a_dto(&loc))
        })
        .await
    }

    /// Desactiva un local garantizando mínimo 1 activo (**solo `Principal`**, `LOC-01`).
    pub async fn desactivar_local(&self, local_id: String) -> FfiResult<()> {
        self.con_estado_administrativo(move |st| {
            st.contexto.exigir_principal()?;
            let id = LocalId::parsear(local_id)?;
            st.gestor_locales().desactivar_local(&id)
        })
        .await
    }

    /// Lista los locales visibles según el rol del dispositivo (`LOC-02`, `LOC-05`).
    pub async fn listar_locales(&self, solo_activos: bool) -> FfiResult<Vec<LocalDto>> {
        self.con_estado_operativo(move |st| {
            let lista = st.gestor_locales().listar_visibles(solo_activos)?;
            Ok(lista.iter().map(local_a_dto).collect())
        })
        .await
    }

    /// Obtiene el [`LocalActivoDto`] persistido (`LOC-03`, `LOC-05`).
    pub async fn obtener_local_activo(&self) -> FfiResult<LocalActivoDto> {
        self.con_estado_operativo(|st| {
            let sel = st.gestor_locales().obtener_local_activo()?;
            Ok(match sel {
                LocalActivo::Unico(id) => LocalActivoDto::Unico {
                    local_id: id.as_str().to_owned(),
                },
                LocalActivo::TodosLosLocales => LocalActivoDto::TodosLosLocales,
            })
        })
        .await
    }

    /// Cambia y persiste el [`LocalActivoDto`] (**solo `Principal`**, `LOC-03`).
    pub async fn seleccionar_local_activo(&self, seleccion: LocalActivoDto) -> FfiResult<()> {
        self.con_estado_operativo(move |st| {
            let sel = match seleccion {
                LocalActivoDto::Unico { local_id } => {
                    LocalActivo::Unico(LocalId::parsear(local_id)?)
                }
                LocalActivoDto::TodosLosLocales => LocalActivo::TodosLosLocales,
            };
            st.gestor_locales().seleccionar_local_activo(&sel)
        })
        .await
    }

    /// Calcula el resumen exacto de un local en `[desde_ms, hasta_ms]` (`LOC-02`, `LOC-04`).
    pub async fn resumen_local(
        &self,
        local_id: String,
        desde_ms: i64,
        hasta_ms: i64,
    ) -> FfiResult<ResumenLocalDto> {
        self.con_estado_operativo(move |st| {
            st.exigir_alguno(&[PermisoOperativo::Sales, PermisoOperativo::Monitoring])?;
            let id = LocalId::parsear(local_id)?;
            let desde = Instante::desde_epoch_ms(desde_ms)?;
            let hasta = Instante::desde_epoch_ms(hasta_ms)?;
            let r = st.gestor_locales().resumen_local(&id, desde, hasta)?;
            Ok(resumen_local_a_dto(&r))
        })
        .await
    }

    /// Calcula la vista consolidada `"Todos los locales"` (**solo `Principal`**, `LOC-04`).
    pub async fn consolidado(
        &self,
        desde_ms: i64,
        hasta_ms: i64,
        solo_activos: bool,
    ) -> FfiResult<ConsolidadoDto> {
        self.con_estado_operativo(move |st| {
            st.exigir_permiso(PermisoOperativo::Monitoring)?;
            let desde = Instante::desde_epoch_ms(desde_ms)?;
            let hasta = Instante::desde_epoch_ms(hasta_ms)?;
            let c = st
                .gestor_locales()
                .consolidado(desde, hasta, solo_activos)?;
            Ok(consolidado_a_dto(&c))
        })
        .await
    }

    // ────────────────────────── CATÁLOGO Y PRECIOS (`MOD-04..08`) ──────────────────────────

    /// Crea un producto en `entrada.local_id` y devuelve advertencias no bloqueantes.
    pub async fn crear_producto(
        &self,
        entrada: CrearProductoEntrada,
    ) -> FfiResult<ResultadoProductoDto> {
        self.con_estado_operativo(move |st| {
            st.exigir_permiso(PermisoOperativo::Management)?;
            let loc_id = LocalId::parsear(entrada.local_id)?;
            st.contexto.exigir_acceso_local(&loc_id)?;
            let res = Producto::nuevo_con_sku(
                EntidadId::nuevo(),
                loc_id.clone(),
                &entrada.categoria,
                &entrada.nombre,
                entrada.sku.as_deref(),
                entrada.codigo_barras.as_deref(),
                Cup::desde_centavos(entrada.precio_costo_centavos),
                Cup::desde_centavos(entrada.precio_venta_centavos),
                Cantidad::desde_milesimas(entrada.cantidad_milesimas),
                true,
                st.reloj.como_clock().ahora(),
            )?;
            st.bd.productos().crear(&res.valor)?;
            let despues = serde_json::to_string(&res.valor).unwrap_or_default();
            st.registrar_auditoria(EntradaAuditoria {
                entidad: "producto",
                entidad_id: res.valor.id(),
                local_id: &loc_id,
                accion: AccionAuditoria::Crear,
                antes_json: None,
                despues_json: Some(&despues),
                autor: st.contexto.rol().etiqueta(),
            })?;
            let op = OperacionId::nuevo();
            st.encolar_sync_si_multiusuario(
                &loc_id,
                &op,
                TipoComandoPayload::UpsertProducto {
                    producto: res.valor.clone(),
                    base_hash_hex: None,
                },
            )?;
            let _ = registrar_edicion_local_mutable(
                &st.bd,
                "producto",
                &loc_id,
                res.valor.id(),
                st.reloj.como_clock().ahora(),
            );
            Ok(ResultadoProductoDto {
                producto: producto_a_dto(&res.valor),
                advertencias: res.advertencias.iter().map(formatear_advertencia).collect(),
            })
        })
        .await
    }

    /// Lista los productos de `local_id` (aislado por rol y local).
    pub async fn listar_productos(
        &self,
        local_id: String,
        solo_activos: bool,
    ) -> FfiResult<Vec<ProductoDto>> {
        self.con_estado_operativo(move |st| {
            st.exigir_alguno(&[
                PermisoOperativo::Management,
                PermisoOperativo::Sales,
                PermisoOperativo::Monitoring,
            ])?;
            let loc_id = LocalId::parsear(local_id)?;
            st.contexto.exigir_acceso_local(&loc_id)?;
            let lista = st.bd.productos().listar(&loc_id, solo_activos)?;
            Ok(lista.iter().map(producto_a_dto).collect())
        })
        .await
    }

    /// Cambia el precio de un producto únicamente en `local_id` y registra histórico (**solo `Principal`**, `LOC-06`).
    pub async fn cambiar_precio_producto(
        &self,
        local_id: String,
        producto_id: String,
        nuevo_precio_centavos: i64,
    ) -> FfiResult<ResultadoProductoDto> {
        self.con_estado_operativo(move |st| {
            st.exigir_permiso(PermisoOperativo::Management)?;
            let loc_id = LocalId::parsear(local_id)?;
            st.contexto.exigir_acceso_local(&loc_id)?;
            let prod_id = EntidadId::parsear(producto_id)?;
            let (prod, adv) = st.gestor_locales().cambiar_precio_en_local(
                &loc_id,
                &prod_id,
                Cup::desde_centavos(nuevo_precio_centavos),
                st.reloj.como_clock(),
            )?;
            let op = OperacionId::nuevo();
            st.encolar_sync_si_multiusuario(
                &loc_id,
                &op,
                TipoComandoPayload::UpsertProducto {
                    producto: prod.clone(),
                    base_hash_hex: None,
                },
            )?;
            let _ = registrar_edicion_local_mutable(
                &st.bd,
                "producto",
                &loc_id,
                prod.id(),
                st.reloj.como_clock().ahora(),
            );
            Ok(ResultadoProductoDto {
                producto: producto_a_dto(&prod),
                advertencias: adv.iter().map(formatear_advertencia).collect(),
            })
        })
        .await
    }

    /// Lista el histórico de precios de un producto en `local_id` (`MOD-08`).
    pub async fn listar_historial_precios(
        &self,
        local_id: String,
        producto_id: String,
    ) -> FfiResult<Vec<PrecioHistoricoDto>> {
        self.con_estado_operativo(move |st| {
            st.exigir_alguno(&[
                PermisoOperativo::Management,
                PermisoOperativo::Sales,
                PermisoOperativo::Monitoring,
            ])?;
            let loc_id = LocalId::parsear(local_id)?;
            st.contexto.exigir_acceso_local(&loc_id)?;
            let prod_id = EntidadId::parsear(producto_id)?;
            let hist = st.bd.precios().listar_historial(&loc_id, &prod_id)?;
            Ok(hist.iter().map(precio_a_dto).collect())
        })
        .await
    }

    /// Crea un insumo (`MOD-05`).
    pub async fn crear_insumo(&self, entrada: CrearInsumoEntrada) -> FfiResult<InsumoDto> {
        self.con_estado_operativo(move |st| {
            st.exigir_permiso(PermisoOperativo::Management)?;
            let loc_id = LocalId::parsear(entrada.local_id)?;
            st.contexto.exigir_acceso_local(&loc_id)?;
            let unidad = parsear_unidad(&entrada.unidad)?;
            let ins = Insumo::nuevo(
                EntidadId::nuevo(),
                loc_id,
                &entrada.nombre,
                unidad,
                Cup::desde_centavos(entrada.costo_centavos),
                Cantidad::desde_milesimas(entrada.cantidad_milesimas),
                true,
            )?;
            st.bd.insumos().crear(&ins)?;
            let op = OperacionId::nuevo();
            st.encolar_sync_si_multiusuario(
                ins.local_id(),
                &op,
                TipoComandoPayload::UpsertInsumo {
                    insumo: ins.clone(),
                    base_hash_hex: None,
                },
            )?;
            Ok(insumo_a_dto(&ins))
        })
        .await
    }

    /// Lista insumos de `local_id` (`MOD-05`).
    pub async fn listar_insumos(
        &self,
        local_id: String,
        solo_activos: bool,
    ) -> FfiResult<Vec<InsumoDto>> {
        self.con_estado_operativo(move |st| {
            st.exigir_alguno(&[
                PermisoOperativo::Management,
                PermisoOperativo::Sales,
                PermisoOperativo::Monitoring,
            ])?;
            let loc_id = LocalId::parsear(local_id)?;
            st.contexto.exigir_acceso_local(&loc_id)?;
            let lista = st.bd.insumos().listar(&loc_id, solo_activos)?;
            Ok(lista.iter().map(insumo_a_dto).collect())
        })
        .await
    }

    /// Crea un servicio (`MOD-06`).
    pub async fn crear_servicio(&self, entrada: CrearServicioEntrada) -> FfiResult<ServicioDto> {
        self.con_estado_operativo(move |st| {
            st.exigir_permiso(PermisoOperativo::Management)?;
            let loc_id = LocalId::parsear(entrada.local_id)?;
            st.contexto.exigir_acceso_local(&loc_id)?;
            let srv = Servicio::nuevo(
                EntidadId::nuevo(),
                loc_id,
                &entrada.nombre,
                Cup::desde_centavos(entrada.precio_centavos),
                true,
            )?;
            st.bd.servicios().crear(&srv)?;
            let op = OperacionId::nuevo();
            st.encolar_sync_si_multiusuario(
                srv.local_id(),
                &op,
                TipoComandoPayload::UpsertServicio {
                    servicio: srv.clone(),
                    base_hash_hex: None,
                },
            )?;
            Ok(servicio_a_dto(&srv))
        })
        .await
    }

    /// Lista servicios de `local_id` (`MOD-06`).
    pub async fn listar_servicios(
        &self,
        local_id: String,
        solo_activos: bool,
    ) -> FfiResult<Vec<ServicioDto>> {
        self.con_estado_operativo(move |st| {
            st.exigir_alguno(&[
                PermisoOperativo::Management,
                PermisoOperativo::Sales,
                PermisoOperativo::Monitoring,
            ])?;
            let loc_id = LocalId::parsear(local_id)?;
            st.contexto.exigir_acceso_local(&loc_id)?;
            let lista = st.bd.servicios().listar(&loc_id, solo_activos)?;
            Ok(lista.iter().map(servicio_a_dto).collect())
        })
        .await
    }

    // ────────────────────────── TURNOS / CAJA (`MOD-03`, `LOC-07`, `USR-08`) ──────────────────────────

    /// Abre un turno independiente en `entrada.local_id` (permitido a `Principal` y `Secundaria` en su local).
    pub async fn abrir_turno(&self, entrada: AbrirTurnoEntrada) -> FfiResult<TurnoDto> {
        self.con_estado_operativo(move |st| {
            st.exigir_permiso(PermisoOperativo::Sales)?;
            let loc_id = LocalId::parsear(entrada.local_id)?;
            st.contexto.exigir_acceso_local(&loc_id)?;
            let turno = Turno::abrir(
                EntidadId::nuevo(),
                loc_id.clone(),
                st.reloj.como_clock().ahora(),
                &entrada.abierto_por,
                Cup::desde_centavos(entrada.fondo_inicial_centavos),
            )?;
            st.bd.turnos().abrir(&turno)?;
            st.registrar_auditoria(EntradaAuditoria {
                entidad: "turno",
                entidad_id: turno.id(),
                local_id: &loc_id,
                accion: AccionAuditoria::Crear,
                antes_json: None,
                despues_json: None,
                autor: &entrada.abierto_por,
            })?;
            let op = OperacionId::nuevo();
            st.encolar_sync_si_multiusuario(
                &loc_id,
                &op,
                TipoComandoPayload::AbrirTurno {
                    turno: turno.clone(),
                },
            )?;
            turno_a_dto(&turno)
        })
        .await
    }

    /// Obtiene el turno abierto o pendiente de confirmación de `local_id`.
    pub async fn obtener_turno_abierto(&self, local_id: String) -> FfiResult<Option<TurnoDto>> {
        self.con_estado_operativo(move |st| {
            st.exigir_alguno(&[PermisoOperativo::Sales, PermisoOperativo::Monitoring])?;
            let loc_id = LocalId::parsear(local_id)?;
            st.contexto.exigir_acceso_local(&loc_id)?;
            st.bd
                .turnos()
                .obtener_abierto(&loc_id)?
                .as_ref()
                .map(turno_a_dto)
                .transpose()
        })
        .await
    }

    /// Lista los turnos de `local_id`.
    pub async fn listar_turnos(&self, local_id: String) -> FfiResult<Vec<TurnoDto>> {
        self.con_estado_operativo(move |st| {
            st.exigir_alguno(&[PermisoOperativo::Sales, PermisoOperativo::Monitoring])?;
            let loc_id = LocalId::parsear(local_id)?;
            st.contexto.exigir_acceso_local(&loc_id)?;
            let turnos = st.bd.turnos().listar(&loc_id)?;
            turnos.iter().map(turno_a_dto).collect()
        })
        .await
    }

    /// Cierra un turno (`Principal`) o solicita cierre *offline* pendiente de confirmación (`Secundaria`, `USR-08`).
    pub async fn cerrar_turno(&self, entrada: CerrarTurnoEntrada) -> FfiResult<TurnoDto> {
        self.con_estado_operativo(move |st| {
            st.exigir_permiso(PermisoOperativo::Sales)?;
            let loc_id = LocalId::parsear(entrada.local_id)?;
            st.contexto.exigir_acceso_local(&loc_id)?;
            let turno_id = EntidadId::parsear(entrada.turno_id)?;
            let existente = st.bd.turnos().obtener(&loc_id, &turno_id)?.ok_or_else(|| {
                VXPMError::NoEncontrado {
                    entidad: "turno".to_owned(),
                }
            })?;
            let resumen = calcular_resumen_turno(&st.bd, &loc_id, &existente)?;
            let conteo = parsear_conteo(&entrada.billetes, entrada.monedas_centavos)?;
            let ahora = st.reloj.como_clock().ahora();

            let resultado = match st.contexto.rol() {
                Rol::Principal => {
                    let cerrado = existente.cerrar(ahora, &entrada.cerrado_por, resumen, conteo)?;
                    st.bd.turnos().cerrar(&cerrado)?;
                    cerrado
                }
                Rol::Secundaria => {
                    let pendiente = existente.solicitar_cierre_offline(
                        ahora,
                        &entrada.cerrado_por,
                        resumen.clone(),
                        conteo.clone(),
                    )?;
                    st.bd.turnos().solicitar_cierre_offline(&pendiente)?;
                    let op = OperacionId::nuevo();
                    st.encolar_sync_si_multiusuario(
                        &loc_id,
                        &op,
                        TipoComandoPayload::SolicitarCierreTurno {
                            turno_id: pendiente.id().as_str().to_owned(),
                            solicitado_en_ms: ahora.epoch_ms(),
                            solicitado_por: entrada.cerrado_por.clone(),
                            resumen,
                            conteo,
                        },
                    )?;
                    pendiente
                }
            };
            st.registrar_auditoria(EntradaAuditoria {
                entidad: "turno",
                entidad_id: resultado.id(),
                local_id: &loc_id,
                accion: AccionAuditoria::Cerrar,
                antes_json: None,
                despues_json: None,
                autor: &entrada.cerrado_por,
            })?;
            turno_a_dto(&resultado)
        })
        .await
    }

    // ────────────────────────── VENTAS (`MOD-02`, `DB-06`) ──────────────────────────

    /// Registra una venta de forma **idempotente** por `operacion_id` descontando stock atómicamente.
    #[allow(clippy::too_many_lines)]
    pub async fn registrar_venta(&self, entrada: RegistrarVentaEntrada) -> FfiResult<VentaDto> {
        self.con_estado_operativo(move |st| {
            st.exigir_permiso(PermisoOperativo::Sales)?;
            let loc_id = LocalId::parsear(entrada.local_id)?;
            st.contexto.exigir_acceso_local(&loc_id)?;
            let op_id = OperacionId::parsear(entrada.operacion_id)?;

            // Idempotencia: si ya fue registrada la misma operación, devolver la venta original.
            if let Some(previa) = st.bd.ventas().obtener_por_operacion(&loc_id, &op_id)? {
                return venta_a_dto(&previa);
            }

            let turno_id = EntidadId::parsear(entrada.turno_id)?;
            let cliente_id = entrada
                .cliente_fijo_id
                .map(EntidadId::parsear)
                .transpose()?;
            let metodo = convertir_metodo_desde_dto(entrada.metodo_pago)?;
            let ahora = st.reloj.como_clock().ahora();
            let vendedor = entrada.vendedor;
            let lineas = entrada.lineas;

            let venta = st.bd.transaccion(|tx| {
                let turno = tx.turnos().obtener(&loc_id, &turno_id)?.ok_or_else(|| {
                    VXPMError::NoEncontrado {
                        entidad: "turno".to_owned(),
                    }
                })?;
                if !turno.esta_abierto() {
                    return Err(VXPMError::TurnoYaCerrado);
                }
                let mut detalles = Vec::with_capacity(lineas.len());
                for linea in &lineas {
                    let prod_id = EntidadId::parsear(linea.producto_id.clone())?;
                    let prod = tx.productos().obtener(&loc_id, &prod_id)?.ok_or_else(|| {
                        VXPMError::NoEncontrado {
                            entidad: "producto".to_owned(),
                        }
                    })?;
                    let cant =
                        Cantidad::desde_milesimas(linea.cantidad_milesimas).exigir_positiva()?;
                    let nueva_cant = prod.cantidad().restar(cant)?;
                    if nueva_cant.es_negativa() {
                        return Err(VXPMError::StockInsuficiente {
                            producto: prod.nombre().to_owned(),
                            disponible: prod.cantidad().formatear(),
                        });
                    }
                    let precio_u = linea
                        .precio_unitario_centavos
                        .map_or(prod.precio_venta(), Cup::desde_centavos);
                    detalles.push(DetalleVenta::nuevo(
                        prod.id().clone(),
                        prod.nombre(),
                        prod.categoria(),
                        cant,
                        prod.precio_venta(),
                        precio_u,
                        prod.precio_costo(),
                    )?);
                    let prod_act = Producto::nuevo_con_sku(
                        prod.id().clone(),
                        prod.local_id().clone(),
                        prod.categoria(),
                        prod.nombre(),
                        prod.sku(),
                        prod.codigo_barras(),
                        prod.precio_costo(),
                        prod.precio_venta(),
                        nueva_cant,
                        prod.esta_activo(),
                        prod.creado_en(),
                    )?
                    .valor;
                    tx.productos().actualizar(&prod_act)?;
                }

                let venta = Venta::nueva(
                    EntidadId::nuevo(),
                    op_id,
                    loc_id.clone(),
                    turno_id,
                    ahora,
                    metodo,
                    detalles,
                    cliente_id,
                    &vendedor,
                )?;
                tx.ventas().registrar(&venta)?;
                let reg_aud = RegistroAuditoria::nuevo(
                    EntidadId::nuevo(),
                    "venta",
                    venta.id().clone(),
                    loc_id.clone(),
                    AccionAuditoria::Crear,
                    None,
                    None,
                    ahora,
                    &vendedor,
                )?;
                tx.auditoria().registrar(&reg_aud)?;
                Ok(venta)
            })?;

            if st.modo_uso == ModoUso::Multiusuario {
                let disp = DispositivoId::parsear(st.licencias.device_id().as_str())?;
                let mut movs = Vec::with_capacity(venta.detalles().len());
                for det in venta.detalles() {
                    movs.push(MovimientoStock::nuevo(
                        EntidadId::nuevo(),
                        OperacionId::nuevo(),
                        venta.local_id().clone(),
                        det.producto_id().clone(),
                        det.cantidad().negar()?,
                        TipoMovimientoStock::Venta,
                        None,
                        disp.clone(),
                        venta.fecha(),
                        None,
                    )?);
                }
                st.encolar_sync_si_multiusuario(
                    venta.local_id(),
                    venta.operacion_id(),
                    TipoComandoPayload::RegistrarVenta {
                        venta: venta.clone(),
                        movimientos_stock: movs,
                    },
                )?;
            }

            venta_a_dto(&venta)
        })
        .await
    }

    /// Lista ventas de `local_id` en `[desde_ms, hasta_ms]`.
    pub async fn listar_ventas_rango(
        &self,
        local_id: String,
        desde_ms: i64,
        hasta_ms: i64,
    ) -> FfiResult<Vec<VentaDto>> {
        self.con_estado_operativo(move |st| {
            st.exigir_alguno(&[PermisoOperativo::Sales, PermisoOperativo::Monitoring])?;
            let loc_id = LocalId::parsear(local_id)?;
            st.contexto.exigir_acceso_local(&loc_id)?;
            let desde = Instante::desde_epoch_ms(desde_ms)?;
            let hasta = Instante::desde_epoch_ms(hasta_ms)?;
            let ventas = st.bd.ventas().listar_por_rango(&loc_id, desde, hasta)?;
            ventas.iter().map(venta_a_dto).collect()
        })
        .await
    }

    // ────────────────────────── CLIENTES (`MOD-09`, `DB-10`) ──────────────────────────

    /// Crea un cliente fijo validando carné de identidad cubano de 11 dígitos.
    pub async fn crear_cliente(&self, entrada: CrearClienteEntrada) -> FfiResult<ClienteFijoDto> {
        self.con_estado_operativo(move |st| {
            st.exigir_permiso(PermisoOperativo::Management)?;
            let loc_id = LocalId::parsear(entrada.local_id)?;
            st.contexto.exigir_acceso_local(&loc_id)?;
            let cli = ClienteFijo::nuevo(
                EntidadId::nuevo(),
                loc_id,
                &entrada.nombre,
                &entrada.ci,
                entrada.telefono.as_deref(),
                true,
            )?;
            st.bd.clientes().crear(&cli)?;
            let op = OperacionId::nuevo();
            st.encolar_sync_si_multiusuario(
                cli.local_id(),
                &op,
                TipoComandoPayload::UpsertCliente {
                    cliente: cli.clone(),
                    base_hash_hex: None,
                },
            )?;
            Ok(cliente_a_dto(&cli))
        })
        .await
    }

    /// Lista clientes fijos de `local_id`.
    pub async fn listar_clientes(
        &self,
        local_id: String,
        solo_activos: bool,
    ) -> FfiResult<Vec<ClienteFijoDto>> {
        self.con_estado_operativo(move |st| {
            st.exigir_alguno(&[
                PermisoOperativo::Management,
                PermisoOperativo::Sales,
                PermisoOperativo::Monitoring,
            ])?;
            let loc_id = LocalId::parsear(local_id)?;
            st.contexto.exigir_acceso_local(&loc_id)?;
            let lista = st.bd.clientes().listar(&loc_id, solo_activos)?;
            Ok(lista.iter().map(cliente_a_dto).collect())
        })
        .await
    }

    // ────────────────────────── PERFIL Y COBRO (`MOD-10`, `MOD-11`) ──────────────────────────

    /// Obtiene el perfil único del dispositivo.
    pub async fn obtener_perfil(&self) -> FfiResult<Option<PerfilDto>> {
        self.con_estado_operativo(|st| {
            Ok(st.bd.perfil().obtener_perfil()?.as_ref().map(perfil_a_dto))
        })
        .await
    }

    /// Guarda o actualiza el perfil del negocio (**solo `Principal`**).
    pub async fn guardar_perfil(&self, entrada: PerfilDto) -> FfiResult<PerfilDto> {
        self.con_estado_administrativo(move |st| {
            st.contexto.exigir_principal()?;
            let perfil = Perfil::nuevo(
                &entrada.nombre,
                &entrada.apellidos,
                entrada.ci.as_deref(),
                entrada.telefono.as_deref(),
                &entrada.nombre_negocio,
                entrada.logo_path.as_deref(),
                entrada
                    .tarjeta_pago_id
                    .map(EntidadId::parsear)
                    .transpose()?,
                entrada
                    .telefono_pago_id
                    .map(EntidadId::parsear)
                    .transpose()?,
                st.contexto.rol(),
                st.modo_uso,
            )?;
            st.bd.perfil().guardar_perfil(&perfil)?;
            Ok(perfil_a_dto(&perfil))
        })
        .await
    }

    /// Guarda una tarjeta de cobro electrónico para `local_id` (**solo `Principal`**).
    pub async fn guardar_tarjeta_cobro(
        &self,
        local_id: String,
        numero: String,
        etiqueta: String,
    ) -> FfiResult<TarjetaCobroDto> {
        self.con_estado_administrativo(move |st| {
            st.contexto.exigir_principal()?;
            let loc_id = LocalId::parsear(local_id)?;
            let t = TarjetaCobro::nuevo(EntidadId::nuevo(), loc_id, &numero, &etiqueta)?;
            st.bd.perfil().guardar_tarjeta(&t)?;
            Ok(TarjetaCobroDto {
                id: t.id().as_str().to_owned(),
                local_id: t.local_id().as_str().to_owned(),
                numero_enmascarado: t.enmascarada(),
                etiqueta: t.etiqueta().to_owned(),
            })
        })
        .await
    }

    /// Lista tarjetas de cobro de `local_id` (enmascaradas).
    pub async fn listar_tarjetas_cobro(&self, local_id: String) -> FfiResult<Vec<TarjetaCobroDto>> {
        self.con_estado_operativo(move |st| {
            st.exigir_alguno(&[PermisoOperativo::Management, PermisoOperativo::Sales])?;
            let loc_id = LocalId::parsear(local_id)?;
            st.contexto.exigir_acceso_local(&loc_id)?;
            let lista = st.bd.perfil().listar_tarjetas(&loc_id)?;
            Ok(lista
                .iter()
                .map(|t| TarjetaCobroDto {
                    id: t.id().as_str().to_owned(),
                    local_id: t.local_id().as_str().to_owned(),
                    numero_enmascarado: t.enmascarada(),
                    etiqueta: t.etiqueta().to_owned(),
                })
                .collect())
        })
        .await
    }

    /// Guarda un teléfono de cobro electrónico para `local_id` (**solo `Principal`**).
    pub async fn guardar_telefono_cobro(
        &self,
        local_id: String,
        numero: String,
        etiqueta: String,
    ) -> FfiResult<TelefonoCobroDto> {
        self.con_estado_administrativo(move |st| {
            st.contexto.exigir_principal()?;
            let loc_id = LocalId::parsear(local_id)?;
            let tel = TelefonoCobro::nuevo(EntidadId::nuevo(), loc_id, &numero, &etiqueta)?;
            st.bd.perfil().guardar_telefono(&tel)?;
            Ok(TelefonoCobroDto {
                id: tel.id().as_str().to_owned(),
                local_id: tel.local_id().as_str().to_owned(),
                numero: tel.numero().to_owned(),
                etiqueta: tel.etiqueta().to_owned(),
            })
        })
        .await
    }

    /// Lista teléfonos de cobro de `local_id`.
    pub async fn listar_telefonos_cobro(
        &self,
        local_id: String,
    ) -> FfiResult<Vec<TelefonoCobroDto>> {
        self.con_estado_operativo(move |st| {
            st.exigir_alguno(&[PermisoOperativo::Management, PermisoOperativo::Sales])?;
            let loc_id = LocalId::parsear(local_id)?;
            st.contexto.exigir_acceso_local(&loc_id)?;
            let lista = st.bd.perfil().listar_telefonos(&loc_id)?;
            Ok(lista
                .iter()
                .map(|t| TelefonoCobroDto {
                    id: t.id().as_str().to_owned(),
                    local_id: t.local_id().as_str().to_owned(),
                    numero: t.numero().to_owned(),
                    etiqueta: t.etiqueta().to_owned(),
                })
                .collect())
        })
        .await
    }

    // ────────────────────────── LICENCIA (`MOD-12`, `LIC-01..16`, `USR-04`) ──────────────────────────

    /// Evalúa en caliente el estado actual de la licencia y la puerta `Main` / `Bloqueo` (`LIC-11`).
    pub async fn estado_licencia(&self) -> FfiResult<EstadoLicenciaDto> {
        self.con_estado(|st| {
            let estado = st.licencias.estado_actual(st.reloj.como_clock());
            Ok(licencia_a_dto(&estado))
        })
        .await
    }

    /// Inicia el período de prueba de 15 días (**solo `Principal`**, `LIC-04`, `LIC-12`).
    pub async fn iniciar_trial(&self) -> FfiResult<EstadoLicenciaDto> {
        self.con_estado_administrativo(|st| {
            st.contexto.exigir_principal()?;
            let trial_clon = st.licencias.iniciar_trial(st.reloj.como_clock())?.clone();
            let json = serde_json::to_string(&trial_clon).map_err(|_| VXPMError::Interno)?;
            st.bd.config().establecer(CLAVE_CFG_TRIAL, &json)?;
            let estado = st.licencias.estado_actual(st.reloj.como_clock());
            st.persistir_registro_licencia(&estado)?;
            Ok(licencia_a_dto(&estado))
        })
        .await
    }

    /// Activa una licencia desde texto pegado, enlace o código QR (`GL1`/`GLS1`, **solo `Principal`**, `LIC-15`).
    pub async fn activar_licencia(&self, entrada: String) -> FfiResult<EstadoLicenciaDto> {
        self.con_estado_administrativo(move |st| {
            st.contexto.exigir_principal()?;
            let estado = st
                .licencias
                .activar_desde_entrada(&entrada, st.reloj.como_clock())?;
            let cod = extraer_codigo_desde_entrada(&entrada)?;
            st.bd
                .config()
                .establecer(CLAVE_CFG_CODIGO_LIC, &cod.codificar()?)?;
            st.persistir_registro_licencia(&estado)?;
            Ok(licencia_a_dto(&estado))
        })
        .await
    }

    /// Extrae y normaliza un código `GL1` desde un mensaje pegado, QR o enlace (`LIC-15`).
    pub async fn extraer_codigo_licencia(&self, entrada: String) -> FfiResult<String> {
        ejecutar_async(move || extraer_codigo_desde_entrada(&entrada)?.codificar()).await
    }

    // ────────────────────────── RESPALDO `.vxpm` (`MOD-13`, `BKP-01..11`) ──────────────────────────

    /// Exporta todos los locales a bytes `.vxpm` cifrados (**solo `Principal`**, `BKP-10`, `BKP-11`).
    pub async fn exportar_respaldo_bytes(
        &self,
        nombre_sugerido: String,
        contrasena: String,
    ) -> FfiResult<RespaldoExportadoDto> {
        self.con_estado_administrativo(move |st| {
            st.contexto.exigir_principal()?;
            let opciones = OpcionesExportacion {
                politica: PoliticaContrasena::con_contrasena(contrasena),
                parametros_kdf: st.parametros_kdf_respaldo,
                tamano_chunk: TAMANO_CHUNK_POR_DEFECTO,
                version_app: VERSION_APP.to_owned(),
                creado_en: st.reloj.como_clock().ahora(),
            };
            let (bytes, res) = exportar_base_datos(
                &st.bd,
                st.contexto.rol(),
                &nombre_sugerido,
                &opciones,
                None,
                |_| {},
            )?;
            if bytes.len() > MAX_BYTES_RESPALDO_FFI {
                return Err(VXPMError::BufferFfiExcedido {
                    max_bytes: MAX_BYTES_RESPALDO_FFI,
                });
            }
            Ok(RespaldoExportadoDto {
                resultado: respaldo_a_dto(&res),
                bytes,
            })
        })
        .await
    }

    /// Importa y reemplaza atómicamente todos los locales desde bytes `.vxpm` (**solo `Principal`**, `BKP-06`).
    pub async fn importar_respaldo_bytes(
        &self,
        bytes: Vec<u8>,
        nombre_archivo: String,
        contrasena: Option<String>,
    ) -> FfiResult<ResultadoRespaldoDto> {
        if bytes.len() > MAX_BYTES_RESPALDO_FFI {
            return Err(VXPMError::BufferFfiExcedido {
                max_bytes: MAX_BYTES_RESPALDO_FFI,
            }
            .into());
        }
        self.con_estado_administrativo(move |st| {
            st.contexto.exigir_principal()?;
            let negocio_esperado = st.bd.config().obtener_id_negocio()?;
            let res = if let Some(ruta) = st.ruta_bd.clone() {
                let r = match negocio_esperado.as_ref() {
                    Some(id) => restaurar_negocio_en_archivo_sqlcipher(
                        &ruta,
                        &st.clave_bd,
                        &bytes,
                        &nombre_archivo,
                        contrasena.as_deref(),
                        st.reloj.como_clock(),
                        None,
                        id,
                        |_| {},
                    )?,
                    None => importar_en_archivo_sqlcipher(
                        &ruta,
                        &st.clave_bd,
                        &bytes,
                        &nombre_archivo,
                        contrasena.as_deref(),
                        st.reloj.como_clock(),
                        None,
                        |_| {},
                    )?,
                };
                let reabierta =
                    BaseDatos::abrir_archivo_con_reloj(&ruta, &st.clave_bd, st.reloj.como_clock())?;
                st.bd.reemplazar_desde(reabierta);
                r
            } else {
                match negocio_esperado.as_ref() {
                    Some(id) => restaurar_negocio_en_memoria(
                        &mut st.bd,
                        &st.clave_bd,
                        &bytes,
                        &nombre_archivo,
                        contrasena.as_deref(),
                        st.reloj.como_clock(),
                        None,
                        id,
                        |_| {},
                    )?,
                    None => importar_base_datos_en_memoria(
                        &mut st.bd,
                        &st.clave_bd,
                        &bytes,
                        &nombre_archivo,
                        contrasena.as_deref(),
                        st.reloj.como_clock(),
                        None,
                        |_| {},
                    )?,
                }
            };
            if st.rol_persistido {
                st.persistir_estado_dispositivo()?;
            }
            st.restaurar_estado_licencia()?;
            Ok(respaldo_a_dto(&res))
        })
        .await
    }

    /// Exporta todos los locales directamente a un archivo `.vxpm` en disco (**solo `Principal`**).
    pub async fn exportar_respaldo_archivo(
        &self,
        ruta_destino: String,
        contrasena: String,
    ) -> FfiResult<ResultadoRespaldoDto> {
        self.con_estado_administrativo(move |st| {
            st.contexto.exigir_principal()?;
            let destino = PathBuf::from(ruta_destino.trim());
            let nombre = destino
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| VXPMError::CampoVacio {
                    campo: "ruta de respaldo".to_owned(),
                })?;
            let opciones = OpcionesExportacion {
                politica: PoliticaContrasena::con_contrasena(contrasena),
                parametros_kdf: st.parametros_kdf_respaldo,
                tamano_chunk: TAMANO_CHUNK_POR_DEFECTO,
                version_app: VERSION_APP.to_owned(),
                creado_en: st.reloj.como_clock().ahora(),
            };
            let (bytes, res) =
                exportar_base_datos(&st.bd, st.contexto.rol(), nombre, &opciones, None, |_| {})?;
            let ruta_final = destino.with_file_name(&res.nombre_archivo);
            std::fs::write(&ruta_final, &bytes).map_err(|_| VXPMError::AlmacenIo)?;
            Ok(respaldo_a_dto(&res))
        })
        .await
    }

    /// Importa un archivo `.vxpm` desde disco validando integridad antes de tocar la BD (**solo `Principal`**).
    pub async fn importar_respaldo_archivo(
        &self,
        ruta_origen: String,
        contrasena: Option<String>,
    ) -> FfiResult<ResultadoRespaldoDto> {
        // Autoriza antes de leer un archivo externo; la importación repite el
        // guard dentro de la transacción para cerrar la comprobación final.
        self.con_estado_administrativo(|st| st.contexto.exigir_principal())
            .await?;
        let ruta = PathBuf::from(ruta_origen.trim());
        let nombre = ruta
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| VXPMError::CampoVacio {
                campo: "ruta de respaldo".to_owned(),
            })?
            .to_owned();
        let bytes = ejecutar_async(move || {
            let meta = std::fs::metadata(&ruta).map_err(|_| VXPMError::AlmacenIo)?;
            if usize::try_from(meta.len()).unwrap_or(usize::MAX) > MAX_BYTES_RESPALDO_FFI {
                return Err(VXPMError::BufferFfiExcedido {
                    max_bytes: MAX_BYTES_RESPALDO_FFI,
                });
            }
            std::fs::read(&ruta).map_err(|_| VXPMError::AlmacenIo)
        })
        .await?;
        self.importar_respaldo_bytes(bytes, nombre, contrasena)
            .await
    }

    // ────────────────────────── AUDITORÍA (`DB-17`) ──────────────────────────

    /// Lista registros inmutables de auditoría del local (`DB-17`).
    pub async fn listar_auditoria(&self, local_id: String) -> FfiResult<Vec<RegistroAuditoriaDto>> {
        self.con_estado_operativo(move |st| {
            st.exigir_auditoria_local()?;
            let loc_id = LocalId::parsear(local_id)?;
            st.contexto.exigir_acceso_local(&loc_id)?;
            let regs = st.bd.auditoria().listar_por_local(&loc_id, 500)?;
            Ok(regs.iter().map(auditoria_a_dto).collect())
        })
        .await
    }

    // ────────────────────────── SINCRONIZACIÓN (`MOD-14`, `SYN-01..15`, `USR-08`) ──────────────────────────

    /// Confirma definitivamente un turno en `PendienteConfirmacionCierre` (**solo `Principal`**, `USR-08`).
    pub async fn confirmar_cierre_turno(
        &self,
        local_id: String,
        turno_id: String,
        confirmado_por: String,
    ) -> FfiResult<TurnoDto> {
        self.con_estado_operativo(move |st| {
            st.exigir_permiso(PermisoOperativo::Sales)?;
            st.contexto.exigir_principal()?;
            let loc_id = LocalId::parsear(local_id)?;
            let tid = EntidadId::parsear(turno_id)?;
            let existente =
                st.bd
                    .turnos()
                    .obtener(&loc_id, &tid)?
                    .ok_or_else(|| VXPMError::NoEncontrado {
                        entidad: "turno".to_owned(),
                    })?;
            let ahora = st.reloj.como_clock().ahora();
            let cerrado = existente.confirmar_cierre(ahora, &confirmado_por)?;
            st.bd.turnos().cerrar(&cerrado)?;
            st.registrar_auditoria(EntradaAuditoria {
                entidad: "turno",
                entidad_id: cerrado.id(),
                local_id: &loc_id,
                accion: AccionAuditoria::Cerrar,
                antes_json: Some("{\"estado\":\"PENDIENTE_CIERRE\"}"),
                despues_json: Some("{\"estado\":\"CERRADO\"}"),
                autor: &confirmado_por,
            })?;
            let op = OperacionId::nuevo();
            st.encolar_sync_si_multiusuario(
                &loc_id,
                &op,
                TipoComandoPayload::ConfirmarCierreTurno {
                    turno_id: cerrado.id().as_str().to_owned(),
                    cerrado_en_ms: ahora.epoch_ms(),
                    confirmado_por,
                },
            )?;
            turno_a_dto(&cerrado)
        })
        .await
    }

    /// Devuelve la instantánea actual de sincronización (`AvisoSync`, bandeja, transporte, `SYN-12`).
    pub async fn estado_sync(&self) -> FfiResult<EstadoSyncDto> {
        let srv_info = self
            .servidor_sync
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|h| h.direccion_tcp.clone()));
        self.con_estado_operativo(move |st| {
            st.exigir_sync_local()?;
            let filtro = st.local_asignado_id().cloned();
            let snap = construir_estado_snapshot(
                &st.bd,
                filtro.as_ref(),
                srv_info.is_some(),
                srv_info,
                None,
            )?;
            Ok(estado_sync_a_dto(&snap))
        })
        .await
    }

    /// Configura transporte LAN/hotspot y política (`SYN-13`); rechaza relay heredado.
    pub async fn configurar_sync(
        &self,
        entrada: ConfigurarSyncEntrada,
    ) -> FfiResult<EstadoSyncDto> {
        let srv_info = self
            .servidor_sync
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|h| h.direccion_tcp.clone()));
        self.con_estado_operativo(move |st| {
            st.exigir_sync_global()?;
            if entrada.transporte_preferido == ModoTransporteDto::RelayE2ee
                || entrada
                    .relay_url
                    .as_deref()
                    .is_some_and(|v| !v.trim().is_empty())
                || entrada
                    .relay_sala
                    .as_deref()
                    .is_some_and(|v| !v.trim().is_empty())
            {
                return Err(vxpm_sync::relay_no_habilitado().into());
            }
            guardar_config_sync(
                &st.bd,
                transporte_desde_dto(entrada.transporte_preferido),
                politica_desde_dto(entrada.politica_conflicto),
                None,
                None,
            )?;
            let filtro = st.local_asignado_id().cloned();
            let snap = construir_estado_snapshot(
                &st.bd,
                filtro.as_ref(),
                srv_info.is_some(),
                srv_info,
                None,
            )?;
            Ok(estado_sync_a_dto(&snap))
        })
        .await
    }

    /// Arranca el receptor TCP cifrado y la baliza UDP de descubrimiento (**solo `Principal`**, `SYN-01..06`).
    ///
    /// Usa `puerto_tcp = 0` para puerto efímero automático (útil en pruebas). Si `puerto_udp = 0`,
    /// intenta no bloquear si el puerto por defecto está ocupado.
    #[allow(clippy::too_many_lines)]
    pub async fn iniciar_servidor_sync(
        &self,
        puerto_tcp: u16,
        puerto_udp: u16,
    ) -> FfiResult<EstadoSyncDto> {
        if self.cerrado.load(Ordering::SeqCst) {
            return Err(VXPMError::InstanciaCerrada.into());
        }
        let estado_arc = Arc::clone(&self.estado);
        let srv_arc = Arc::clone(&self.servidor_sync);
        ejecutar_async(move || {
            let (negocio, prin_id, transporte, ahora_ms) = {
                let guard = estado_arc.lock().map_err(|_| VXPMError::PanicoInterno)?;
                let st = guard.as_ref().ok_or(VXPMError::InstanciaCerrada)?;
                st.contexto.exigir_principal()?;
                // El rol del Principal autoriza el servidor; un override
                // `administration` no es necesario ni concede escalamiento.
                st.exigir_alguno(&PermisoOperativo::ALL)?;
                if st.modo_uso != ModoUso::Multiusuario {
                    return Err(VXPMError::ModoMultiusuarioRequerido);
                }
                let negocio = st
                    .bd
                    .perfil()
                    .obtener_perfil()?
                    .map_or_else(|| "VXPM".to_owned(), |p| p.nombre_negocio().to_owned());
                let prin_id = st.licencias.device_id().as_str().to_owned();
                let transporte = leer_transporte_preferido(&st.bd)?;
                if transporte == ModoTransporte::RelayE2ee {
                    return Err(vxpm_sync::relay_no_habilitado().into());
                }
                let ahora_ms = st.reloj.como_clock().ahora().epoch_ms();
                let _ = obtener_o_crear_identidad(&st.bd)?;
                (negocio, prin_id, transporte, ahora_ms)
            };

            if let Ok(mut g) = srv_arc.lock() {
                if let Some(prev) = g.take() {
                    prev.detener();
                }
            }

            let bind_tcp = format!("0.0.0.0:{puerto_tcp}");
            let listener = TcpListener::bind(&bind_tcp).map_err(|e| VXPMError::SyncTransporte {
                detalle: e.kind().to_string(),
            })?;
            let _ = listener.set_nonblocking(true);
            let local_addr = listener
                .local_addr()
                .map_err(|e| VXPMError::SyncTransporte {
                    detalle: e.kind().to_string(),
                })?;
            let ip_anuncio = if puerto_tcp == 0 {
                "127.0.0.1".to_owned()
            } else {
                detectar_ip_local_probable()
            };
            let direccion_visible = format!("{ip_anuncio}:{}", local_addr.port());
            let activo = Arc::new(AtomicBool::new(true));

            // Hilo receptor TCP (`CanalCifrado`).
            let activo_tcp = Arc::clone(&activo);
            let estado_tcp = Arc::clone(&estado_arc);
            let prin_tcp = prin_id.clone();
            std::thread::spawn(move || {
                while activo_tcp.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let _ = stream.set_nonblocking(false);
                            let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
                            let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
                            if let Ok(mut guard) = estado_tcp.lock() {
                                if let Some(st) = guard.as_mut() {
                                    let ahora = st.reloj.como_clock().ahora();
                                    let lic = st.etiqueta_licencia();
                                    let res = atender_sesion_principal(
                                        &st.bd, stream, &prin_tcp, lic, ahora,
                                    );
                                    if let Err(err) = res {
                                        registrar_error_sync(&st.bd, &err.mensaje_usuario());
                                    }
                                }
                            }
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(15));
                        }
                        Err(_) => break,
                    }
                }
            });

            // Hilo opcional de baliza UDP (`SYN-01`, `SYN-03`).
            let puerto_baliza = if puerto_udp == 0 {
                PUERTO_DESCUBRIMIENTO_UDP
            } else {
                puerto_udp
            };
            if let Ok(udp) = UdpSocket::bind(format!("0.0.0.0:{puerto_baliza}")) {
                let _ = udp.set_read_timeout(Some(Duration::from_millis(100)));
                let anuncio = AnuncioPrincipal {
                    negocio_nombre: negocio,
                    principal_device_id: prin_id,
                    host_ip: ip_anuncio,
                    puerto_tcp: local_addr.port(),
                    transporte,
                    version_protocolo: VERSION_PROTOCOLO_SYNC,
                    emitido_en_ms: ahora_ms,
                };
                let activo_udp = Arc::clone(&activo);
                std::thread::spawn(move || {
                    while activo_udp.load(Ordering::Relaxed) {
                        let _ = responder_si_consulta(&udp, &anuncio);
                    }
                });
            }

            if let Ok(mut g) = srv_arc.lock() {
                *g = Some(ServidorSyncHandle {
                    activo,
                    direccion_tcp: direccion_visible.clone(),
                    puerto_tcp: local_addr.port(),
                });
            }

            let guard = estado_arc.lock().map_err(|_| VXPMError::PanicoInterno)?;
            let st = guard.as_ref().ok_or(VXPMError::InstanciaCerrada)?;
            let snap =
                construir_estado_snapshot(&st.bd, None, true, Some(direccion_visible), None)?;
            Ok(estado_sync_a_dto(&snap))
        })
        .await
    }

    /// Detiene el receptor TCP/UDP de sincronización si estaba activo (**idempotente**).
    pub async fn detener_servidor_sync(&self) -> FfiResult<EstadoSyncDto> {
        self.con_estado_administrativo(|st| st.contexto.exigir_principal())
            .await?;
        if let Ok(mut g) = self.servidor_sync.lock() {
            if let Some(h) = g.take() {
                h.detener();
            }
        }
        self.estado_sync().await
    }

    /// Genera y firma un código QR efímero de vinculación (**solo `Principal`**, `SYN-05`).
    pub async fn generar_qr_vinculacion(
        &self,
        local_id: String,
        ttl_segundos: u32,
    ) -> FfiResult<QrVinculacionDto> {
        let srv_ep = self
            .servidor_sync
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|h| (h.direccion_tcp.clone(), h.puerto_tcp)));
        self.con_estado_administrativo(move |st| {
            st.contexto.exigir_principal()?;
            if st.modo_uso != ModoUso::Multiusuario {
                return Err(VXPMError::ModoMultiusuarioRequerido);
            }
            let loc_id = LocalId::parsear(local_id)?;
            let local_opt = st.bd.locales().obtener(&loc_id)?;
            let local = local_opt.ok_or_else(|| VXPMError::NoEncontrado {
                entidad: "local".to_owned(),
            })?;
            let negocio = st
                .bd
                .perfil()
                .obtener_perfil()?
                .map_or_else(|| "VXPM".to_owned(), |p| p.nombre_negocio().to_owned());
            let mut endpoints = Vec::new();
            if let Some((dir, port)) = srv_ep {
                endpoints.push(dir.clone());
                let ip_local = detectar_ip_local_probable();
                let endpoint_lan = format!("{ip_local}:{port}");
                if endpoint_lan != dir {
                    endpoints.push(endpoint_lan);
                }
            }
            let identidad = obtener_o_crear_identidad(&st.bd)?;
            let ahora = st.reloj.como_clock().ahora();
            let ttl_ms = i64::from(ttl_segundos).saturating_mul(1_000);
            let qr = QrVinculacion::generar(
                &identidad,
                ParametrosQrVinculacion {
                    negocio_nombre: negocio,
                    local_id: loc_id,
                    local_nombre: local.nombre().to_owned(),
                    principal_device_id: st.licencias.device_id().as_str().to_owned(),
                    endpoints,
                    relay_url: None,
                    relay_sala: None,
                    ttl_ms,
                },
                ahora,
            )?;
            registrar_token_qr_activo(&st.bd, &qr, ahora)?;
            let qr_texto = qr.codificar()?;
            Ok(QrVinculacionDto {
                qr_texto,
                local_id: qr.local_id.clone(),
                local_nombre: qr.local_nombre.clone(),
                token_resumen: qr.token_resumen(),
                endpoints: qr.endpoints,
                relay_url: qr.relay_url,
                relay_sala: qr.relay_sala,
                emitido_en_ms: qr.emitido_en_ms,
                expira_en_ms: qr.expira_en_ms,
            })
        })
        .await
    }

    /// Verifica un QR `MVXSYNC1:...` y configura esta app como `Secundaria` vinculada (`SYN-05`).
    pub async fn vincular_con_qr(
        &self,
        qr_texto: String,
        nombre_empleado: Option<String>,
    ) -> FfiResult<EstadoSyncDto> {
        let rol_cache = Arc::clone(&self.rol_cache);
        let modo_cache = Arc::clone(&self.modo_cache);
        self.con_estado(move |st| {
            let ahora = st.reloj.como_clock().ahora();
            let qr = QrVinculacion::decodificar(&qr_texto)?;
            let emp =
                guardar_emparejamiento_desde_qr(&st.bd, &qr, nombre_empleado.as_deref(), ahora)?;
            let loc_id = LocalId::parsear(emp.local_id.clone())?;
            st.contexto = ContextoDispositivo::Secundaria {
                local_asignado: loc_id.clone(),
            };
            st.modo_uso = ModoUso::Multiusuario;
            st.rol_persistido = true;
            st.acceso_revocado_en = None;
            let _ = st.bd.config().eliminar(CLAVE_CFG_REVOCADO_EN);
            st.bd.config().eliminar(CLAVE_CFG_PERMISOS)?;
            st.persistir_estado_dispositivo()?;
            if let Ok(mut g) = rol_cache.lock() {
                *g = RolDto::Secundaria;
            }
            if let Ok(mut g) = modo_cache.lock() {
                *g = ModoUsoDto::Multiusuario;
            }
            let snap = construir_estado_snapshot(&st.bd, Some(&loc_id), false, None, None)?;
            Ok(estado_sync_a_dto(&snap))
        })
        .await
    }

    /// Ejecuta un ciclo completo de sincronización desde la `Secundaria` (`SYN-06..11`).
    ///
    /// Soporta TCP LAN/hotspot con reintento exponencial entero (`SYN-09`).
    /// El variant relay heredado se rechaza sin abrir conexiones.
    #[allow(clippy::too_many_lines)]
    pub async fn sincronizar_ahora(
        &self,
        direccion_opcional: Option<String>,
        forzar_copia_base: bool,
    ) -> FfiResult<ResultadoSyncDto> {
        self.con_estado_operativo(move |st| {
            st.exigir_no_revocado()?;
            st.exigir_sync_local()?;
            if st.contexto.rol() != Rol::Secundaria {
                return Err(VXPMError::PermisoDenegado {
                    rol: st.contexto.rol().etiqueta().to_owned(),
                });
            }
            let emp_opt = obtener_emparejamiento(&st.bd)?;
            let emp = emp_opt.ok_or(VXPMError::SyncHandshakeFallido)?;
            let transporte = leer_transporte_preferido(&st.bd)?;
            let ahora = st.reloj.como_clock().ahora();
            let disp_id = st.licencias.device_id().as_str().to_owned();

            if transporte == ModoTransporte::RelayE2ee
                || emp
                    .relay_url
                    .as_deref()
                    .is_some_and(|v| !v.trim().is_empty())
                || emp
                    .relay_sala
                    .as_deref()
                    .is_some_and(|v| !v.trim().is_empty())
            {
                return Err(vxpm_sync::relay_no_habilitado().into());
            }
            let mut destinos = Vec::new();
            if let Some(dir) = direccion_opcional
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
            {
                destinos.push(dir);
            }
            destinos.extend(emp.endpoints.iter().cloned());
            let stream = conectar_con_reintento(&destinos);

            let sock = match stream {
                Ok(s) => s,
                Err(err) => {
                    registrar_error_sync(&st.bd, &err.mensaje_usuario());
                    return Err(err);
                }
            };

            match ejecutar_sesion_secundaria(&st.bd, sock, &disp_id, forzar_copia_base, ahora) {
                Ok(res) => {
                    if res.cierre_remoto_aplicado {
                        st.acceso_revocado_en = Some(ahora);
                        st.rol_persistido = true;
                        st.persistir_estado_dispositivo()?;
                        let ent_id = EntidadId::nuevo();
                        let _ = st.registrar_auditoria_si_hay_local(
                            "dispositivo",
                            &ent_id,
                            AccionAuditoria::Revocar,
                            Some("{\"acceso_revocado\":false}"),
                            Some("{\"acceso_revocado\":true,\"origen\":\"sync_cierre_remoto\"}"),
                            None,
                        );
                    } else if let Ok(loc_act) = LocalId::parsear(res.local_id.clone()) {
                        let previo = st.local_asignado_id().cloned();
                        st.contexto = ContextoDispositivo::Secundaria {
                            local_asignado: loc_act.clone(),
                        };
                        if previo.as_ref() != Some(&loc_act) {
                            st.rol_persistido = true;
                            st.bd.config().eliminar(CLAVE_CFG_PERMISOS)?;
                            st.persistir_estado_dispositivo()?;
                            let ent_id = EntidadId::nuevo();
                            let prev_id = previo.map(|p| p.as_str().to_owned());
                            let antes = prev_id.map(|s| format!("{{\"local_id\":\"{s}\"}}"));
                            let despues = format!("{{\"local_id\":\"{}\"}}", loc_act.as_str());
                            let _ = st.registrar_auditoria_si_hay_local(
                                "dispositivo",
                                &ent_id,
                                AccionAuditoria::Actualizar,
                                antes.as_deref(),
                                Some(&despues),
                                None,
                            );
                        }
                    }
                    Ok(resultado_sync_a_dto(&res))
                }
                Err(err) => {
                    registrar_error_sync(&st.bd, &err.mensaje_usuario());
                    Err(err)
                }
            }
        })
        .await
    }

    /// API relay heredada: rechaza la operación sin abrir conexiones (`SYN-04`).
    pub async fn atender_relay_una_vez(
        &self,
        relay_url: String,
        sala_hex: String,
        timeout_ms: u32,
    ) -> FfiResult<ResultadoSyncDto> {
        let _ = (relay_url, sala_hex, timeout_ms);
        Err(vxpm_sync::relay_no_habilitado().into())
    }

    /// Descubre principales anunciándose en hotspot o misma `Wi-Fi` vía UDP/`mDNS` (`SYN-01`, `SYN-03`).
    pub async fn descubrir_principales_sync(
        &self,
        puerto_udp: u16,
        timeout_ms: u32,
    ) -> FfiResult<Vec<AnuncioPrincipalDto>> {
        self.con_estado_operativo(|_| Ok(())).await?;
        if self.cerrado.load(Ordering::SeqCst) {
            return Err(VXPMError::InstanciaCerrada.into());
        }
        ejecutar_async(move || {
            let puerto = if puerto_udp == 0 {
                PUERTO_DESCUBRIMIENTO_UDP
            } else {
                puerto_udp
            };
            let lista = descubrir_principales_lan(puerto, u64::from(timeout_ms))?;
            Ok(lista.iter().map(anuncio_a_dto).collect())
        })
        .await
    }

    /// Genera credenciales y guía de hotspot adaptadas al SO (**solo `Principal`**, `SYN-02`, `ARQ-17`).
    pub async fn preparar_hotspot_sync(
        &self,
        ssid_opcional: Option<String>,
    ) -> FfiResult<ConfigHotspotDto> {
        self.con_estado_administrativo(move |st| {
            st.contexto.exigir_principal()?;
            let negocio = st
                .bd
                .perfil()
                .obtener_perfil()?
                .map_or_else(|| "VXPM".to_owned(), |p| p.nombre_negocio().to_owned());
            let ahora = st.reloj.como_clock().ahora();
            let cfg = preparar_config_hotspot(&negocio, ssid_opcional.as_deref(), ahora)?;
            Ok(hotspot_a_dto(&cfg))
        })
        .await
    }

    /// Lista comandos persistidos en la bandeja `sync_comando` (`SYN-07`, `SYN-15`, `MOD-14`).
    pub async fn listar_bandeja_sync(
        &self,
        local_id: Option<String>,
        estado: Option<EstadoComandoSyncDto>,
    ) -> FfiResult<Vec<ComandoSyncDto>> {
        self.con_estado_operativo(move |st| {
            st.exigir_sync_local()?;
            let loc_filtro = match (st.local_asignado_id(), local_id) {
                (Some(asig), _) => Some(asig.clone()),
                (None, Some(raw)) => Some(LocalId::parsear(raw)?),
                (None, None) => None,
            };
            let est_filtro = estado.map(estado_cmd_desde_dto);
            let cmds = BandejaComandos::nueva(&st.bd).listar(loc_filtro.as_ref(), est_filtro)?;
            Ok(cmds.iter().map(comando_sync_a_dto).collect())
        })
        .await
    }

    /// Lista conflictos de entidades mutables (**solo `Principal`**, `SYN-13`, `MOD-14`, `USR-04`).
    pub async fn listar_conflictos_sync(
        &self,
        solo_pendientes: bool,
    ) -> FfiResult<Vec<ConflictoSyncDto>> {
        self.con_estado_administrativo(move |st| {
            st.contexto.exigir_principal()?;
            let lista = listar_conflictos(&st.bd, solo_pendientes)?;
            Ok(lista.iter().map(conflicto_a_dto).collect())
        })
        .await
    }

    /// Resuelve un conflicto mutable (**solo `Principal`**, `SYN-13`).
    pub async fn resolver_conflicto_sync(
        &self,
        conflicto_id: String,
        resolucion: ResolucionConflictoDto,
        autor: String,
    ) -> FfiResult<ConflictoSyncDto> {
        self.con_estado_administrativo(move |st| {
            st.contexto.exigir_principal()?;
            let ahora = st.reloj.como_clock().ahora();
            let res = resolver_conflicto(
                &st.bd,
                &conflicto_id,
                resolucion_desde_dto(resolucion),
                &autor,
                ahora,
            )?;
            Ok(conflicto_a_dto(&res))
        })
        .await
    }

    /// Programa una orden firmada `CierreRemoto` para una secundaria (**solo `Principal`**, `SYN-11`).
    pub async fn enviar_cierre_remoto(
        &self,
        dispositivo_id: String,
        motivo: String,
        revocar_acceso: bool,
    ) -> FfiResult<()> {
        self.con_estado_administrativo(move |st| {
            st.contexto.exigir_principal()?;
            let _ = DispositivoId::parsear(dispositivo_id.clone())?;
            programar_cierre_remoto(&st.bd, &dispositivo_id, &motivo, revocar_acceso)
        })
        .await
    }

    // ────────────────────────── ACTUALIZACIÓN (`MOD-19`, `SEC-09`) ──────────────────────────

    /// Comprueba si existe una actualización según `manifiesto_json` (`MOD-19`).
    pub async fn comprobar_actualizacion(
        &self,
        manifiesto_json: Option<String>,
    ) -> FfiResult<InfoActualizacionDto> {
        self.con_estado_operativo(move |st| {
            if let Some(raw) = manifiesto_json.as_deref() {
                let valor: serde_json::Value =
                    serde_json::from_str(raw).map_err(|_| VXPMError::Interno)?;
                let nueva = valor
                    .get("version")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or(VXPMError::Interno)?;
                let obligatoria = valor
                    .get("obligatoria")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(false);
                let notas = valor
                    .get("notas")
                    .and_then(|v| v.as_str())
                    .map(str::to_owned);
                if version_es_mayor(nueva, &st.actualizacion.version_actual) {
                    st.actualizacion.version_disponible = Some(nueva.to_owned());
                    st.actualizacion.obligatoria = obligatoria;
                    st.actualizacion.notas_lanzamiento = notas;
                    st.actualizacion.estado = if obligatoria {
                        EstadoActualizacionDto::BloqueadaObligatoria
                    } else {
                        EstadoActualizacionDto::Disponible
                    };
                    st.actualizacion.progreso_pct = 0;
                    st.actualizacion.requiere_reinicio = false;
                } else {
                    st.actualizacion.version_disponible = None;
                    st.actualizacion.obligatoria = false;
                    st.actualizacion.notas_lanzamiento = None;
                    st.actualizacion.estado = EstadoActualizacionDto::AlDia;
                    st.actualizacion.progreso_pct = 0;
                    st.actualizacion.requiere_reinicio = false;
                }
            }
            Ok(st.actualizacion.clone())
        })
        .await
    }

    /// Crea `RespaldoPrevio` automático (`SEC-09`) y prepara la actualización para reiniciar (`MOD-19`).
    pub async fn instalar_actualizacion(&self) -> FfiResult<InfoActualizacionDto> {
        self.con_estado_administrativo(move |st| {
            st.contexto.exigir_principal()?;
            if !matches!(
                st.actualizacion.estado,
                EstadoActualizacionDto::Disponible | EstadoActualizacionDto::BloqueadaObligatoria
            ) {
                return Err(VXPMError::Interno);
            }
            let ruta_previo = if let Some(ruta) = st.ruta_bd.as_deref() {
                let dir = ruta
                    .parent()
                    .unwrap_or_else(|| std::path::Path::new("."))
                    .join("respaldos_previos");
                let previo = RespaldoPrevio::crear_antes_de_actualizar(
                    &st.bd,
                    &dir,
                    &st.actualizacion.version_actual,
                    "respaldo-previo-sec09",
                    st.parametros_kdf_respaldo,
                    st.reloj.como_clock(),
                )?;
                previo.ruta_archivo.to_string_lossy().into_owned()
            } else {
                format!(
                    "memoria://respaldo-previo-{}.db",
                    st.actualizacion.version_actual
                )
            };
            st.actualizacion.respaldo_previo_ruta = Some(ruta_previo);
            st.actualizacion.estado = EstadoActualizacionDto::ListoParaReiniciar;
            st.actualizacion.progreso_pct = 100;
            st.actualizacion.requiere_reinicio = true;
            Ok(st.actualizacion.clone())
        })
        .await
    }

    /// Completa `ReinicioTrasActualizar` aplicando la nueva versión (`MOD-19`).
    pub async fn reiniciar_tras_actualizar(&self) -> FfiResult<InfoActualizacionDto> {
        self.con_estado_administrativo(move |st| {
            st.contexto.exigir_principal()?;
            if st.actualizacion.estado != EstadoActualizacionDto::ListoParaReiniciar {
                return Err(VXPMError::Interno);
            }
            if let Some(nueva) = st.actualizacion.version_disponible.take() {
                st.actualizacion.version_actual = nueva;
            }
            st.actualizacion.obligatoria = false;
            st.actualizacion.notas_lanzamiento = None;
            st.actualizacion.estado = EstadoActualizacionDto::AlDia;
            st.actualizacion.progreso_pct = 0;
            st.actualizacion.requiere_reinicio = false;
            Ok(st.actualizacion.clone())
        })
        .await
    }
}

fn version_es_mayor(nueva: &str, actual: &str) -> bool {
    let parsear = |s: &str| -> (u64, u64, u64) {
        let mut partes = s.trim_start_matches('v').split('.');
        let may = partes.next().and_then(|p| p.parse().ok()).unwrap_or(0);
        let men = partes.next().and_then(|p| p.parse().ok()).unwrap_or(0);
        let par = partes.next().and_then(|p| p.parse().ok()).unwrap_or(0);
        (may, men, par)
    };
    parsear(nueva) > parsear(actual)
}

// ────────────────────────── FUNCIONES LIBRES EXPORTADAS (`FFI-01`) ──────────────────────────

/// Devuelve la versión semántica del núcleo compartido `VXPM` (`VERSION`).
#[uniffi::export]
#[must_use]
pub fn version_nucleo() -> String {
    VERSION_APP.to_owned()
}

/// Formatea un importe entero en centavos a cadena legible `es-CU` (`"$1 250.50"`, `ARQ-06`/`G4`).
#[uniffi::export]
#[must_use]
pub fn formatear_cup(centavos: i64) -> String {
    Cup::desde_centavos(centavos).formatear()
}

/// Parsea una entrada humana en CUP (`"$125.50"` o `"125.50 CUP"`) a centavos exactos `i64` (`ARQ-06`).
#[uniffi::export]
pub fn parsear_cup(entrada: String) -> FfiResult<i64> {
    ejecutar_seguro(|| Ok(Cup::parsear(&entrada)?.centavos()))
}

/// Genera una clave `AES-256` aleatoria de 32 bytes (64 hex) para guardar en Keystore/Keychain/DPAPI (`DB-20`).
#[uniffi::export]
pub fn generar_clave_bd_hex() -> FfiResult<String> {
    ejecutar_seguro(|| {
        let mut bytes = [0_u8; LONGITUD_CLAVE_BD];
        llenar_aleatorio(&mut bytes)?;
        let hex = Hex::codificar(&bytes);
        bytes.fill(0);
        Ok(hex)
    })
}

/// Verifica en vivo a través de la frontera FFI que un pánico en Rust queda atrapado por
/// `catch_unwind` y se convierte en `MVX-FFI-002` sin tumbar la app (`FFI-09`, `SEC-10`, `TST-05`).
#[uniffi::export]
#[allow(clippy::panic)]
pub fn verificar_panic_safety(detonar: bool) -> FfiResult<String> {
    ejecutar_seguro(|| {
        assert!(!detonar, "pánico controlado de verificación FFI-09/SEC-10");
        Ok("ok".to_owned())
    })
}

// ────────────────────────── CONVERSORES INTERNOS (`pub(crate)` / privados) ──────────────────────────

fn parsear_o_derivar_device_id(entrada: &str) -> AppResult<DeviceId> {
    let limpio = entrada.trim();
    if limpio.is_empty() {
        return Err(VXPMError::CampoVacio {
            campo: "device_id".to_owned(),
        });
    }
    if limpio.len() == 64 && limpio.bytes().all(|b| b.is_ascii_hexdigit()) {
        DeviceId::parsear(limpio)
    } else {
        DeviceId::desde_material_plataforma(limpio.as_bytes())
    }
}

const fn convertir_rol_a_dto(rol: Rol) -> RolDto {
    match rol {
        Rol::Principal => RolDto::Principal,
        Rol::Secundaria => RolDto::Secundaria,
    }
}

const fn convertir_rol_desde_dto(rol: RolDto) -> Rol {
    match rol {
        RolDto::Principal => Rol::Principal,
        RolDto::Secundaria => Rol::Secundaria,
    }
}

fn vinculacion_a_dto(
    v: &Vinculacion,
    nombres: &BTreeMap<String, String>,
    locales: &BTreeMap<String, String>,
    confirmadas: &BTreeMap<String, i64>,
) -> VinculacionDto {
    let disp = v.dispositivo_id().as_str().to_owned();
    let loc_id = v.local_id().as_str().to_owned();
    let nom_ref = nombres.get(&disp).cloned();
    let nombre_empleado = nom_ref.unwrap_or_else(|| disp.clone());
    let loc_ref = locales.get(&loc_id).cloned();
    let local_nombre = loc_ref.unwrap_or_else(|| loc_id.clone());
    let revocada_en_ms = v.revocada_en().map(Instante::epoch_ms);
    let revocacion_confirmada_en_ms = revocada_en_ms.and_then(|_| confirmadas.get(&disp).copied());
    VinculacionDto {
        id: v.id().as_str().to_owned(),
        rol: convertir_rol_a_dto(v.rol()),
        nombre_empleado,
        local_id: loc_id,
        local_nombre,
        dispositivo_id: disp,
        clave_publica_hex: v.clave_publica_hex().to_owned(),
        creado_en_ms: v.creado_en().epoch_ms(),
        revocada_en_ms,
        revocacion_confirmada_en_ms,
        activa: v.esta_activa(),
    }
}

const fn convertir_modo_a_dto(modo: ModoUso) -> ModoUsoDto {
    match modo {
        ModoUso::MonoUsuario => ModoUsoDto::MonoUsuario,
        ModoUso::Multiusuario => ModoUsoDto::Multiusuario,
    }
}

const fn convertir_modo_desde_dto(modo: ModoUsoDto) -> ModoUso {
    match modo {
        ModoUsoDto::MonoUsuario => ModoUso::MonoUsuario,
        ModoUsoDto::Multiusuario => ModoUso::Multiusuario,
    }
}

fn local_a_dto(loc: &Local) -> LocalDto {
    LocalDto {
        id: loc.id().as_str().to_owned(),
        nombre: loc.nombre().to_owned(),
        direccion: loc.direccion().map(str::to_owned),
        activo: loc.esta_activo(),
        creado_en_ms: loc.creado_en().epoch_ms(),
    }
}

fn resumen_local_a_dto(r: &ResumenLocal) -> ResumenLocalDto {
    ResumenLocalDto {
        local_id: r.local_id.as_str().to_owned(),
        nombre: r.nombre.clone(),
        activo: r.activo,
        ventas_total_centavos: r.ventas_total.centavos(),
        ventas_efectivo_centavos: r.ventas_efectivo.centavos(),
        ventas_transferencia_centavos: r.ventas_transferencia.centavos(),
        cantidad_ventas: r.cantidad_ventas,
        productos_activos: r.productos_activos,
        stock_total_milesimas: r.stock_total.milesimas(),
        valor_inventario_costo_centavos: r.valor_inventario_costo.centavos(),
        valor_inventario_venta_centavos: r.valor_inventario_venta.centavos(),
        tiene_turno_abierto: r.tiene_turno_abierto,
    }
}

fn consolidado_a_dto(c: &Consolidado) -> ConsolidadoDto {
    ConsolidadoDto {
        ventas_total_centavos: c.ventas_total.centavos(),
        ventas_efectivo_centavos: c.ventas_efectivo.centavos(),
        ventas_transferencia_centavos: c.ventas_transferencia.centavos(),
        cantidad_ventas: c.cantidad_ventas,
        productos_activos: c.productos_activos,
        stock_total_milesimas: c.stock_total.milesimas(),
        valor_inventario_costo_centavos: c.valor_inventario_costo.centavos(),
        valor_inventario_venta_centavos: c.valor_inventario_venta.centavos(),
        turnos_abiertos: c.turnos_abiertos,
        por_local: c.por_local.iter().map(resumen_local_a_dto).collect(),
    }
}

fn producto_a_dto(p: &Producto) -> ProductoDto {
    ProductoDto {
        id: p.id().as_str().to_owned(),
        local_id: p.local_id().as_str().to_owned(),
        categoria: p.categoria().to_owned(),
        nombre: p.nombre().to_owned(),
        sku: p.sku().map(str::to_owned),
        codigo_barras: p.codigo_barras().map(str::to_owned),
        precio_costo_centavos: p.precio_costo().centavos(),
        precio_venta_centavos: p.precio_venta().centavos(),
        cantidad_milesimas: p.cantidad().milesimas(),
        activo: p.esta_activo(),
        creado_en_ms: p.creado_en().epoch_ms(),
    }
}

fn formatear_advertencia(adv: &AdvertenciaDominio) -> String {
    match adv {
        AdvertenciaDominio::PrecioVentaMenorQueCosto { costo, venta } => format!(
            "El precio de venta ({}) es menor que el precio de costo ({}).",
            venta.formatear(),
            costo.formatear()
        ),
    }
}

fn parsear_unidad(texto: &str) -> AppResult<UnidadMedida> {
    match texto.trim() {
        "u" | "U" | "unidad" => Ok(UnidadMedida::Unidad),
        "kg" | "KG" => Ok(UnidadMedida::Kilogramo),
        "g" | "G" => Ok(UnidadMedida::Gramo),
        "lb" | "LB" => Ok(UnidadMedida::Libra),
        "L" | "l" => Ok(UnidadMedida::Litro),
        "mL" | "ml" | "ML" => Ok(UnidadMedida::Mililitro),
        "m" | "M" => Ok(UnidadMedida::Metro),
        otra => UnidadMedida::otra(otra),
    }
}

fn insumo_a_dto(i: &Insumo) -> InsumoDto {
    InsumoDto {
        id: i.id().as_str().to_owned(),
        local_id: i.local_id().as_str().to_owned(),
        nombre: i.nombre().to_owned(),
        unidad: i.unidad().simbolo().to_owned(),
        costo_centavos: i.costo().centavos(),
        cantidad_milesimas: i.cantidad().milesimas(),
        activo: i.esta_activo(),
    }
}

fn servicio_a_dto(s: &Servicio) -> ServicioDto {
    ServicioDto {
        id: s.id().as_str().to_owned(),
        local_id: s.local_id().as_str().to_owned(),
        nombre: s.nombre().to_owned(),
        precio_centavos: s.precio().centavos(),
        activo: s.esta_activo(),
    }
}

fn precio_a_dto(h: &PrecioHistorico) -> PrecioHistoricoDto {
    PrecioHistoricoDto {
        id: h.id().as_str().to_owned(),
        local_id: h.local_id().as_str().to_owned(),
        producto_id: h.producto_id().as_str().to_owned(),
        precio_centavos: h.precio().centavos(),
        vigente_desde_ms: h.vigente_desde().epoch_ms(),
    }
}

fn parsear_conteo(
    billetes: &[DenominacionConteoDto],
    monedas_centavos: i64,
) -> AppResult<ConteoCaja> {
    let mut mapa = BTreeMap::new();
    for item in billetes {
        let denom = match item.pesos {
            1 => DenominacionCup::Uno,
            3 => DenominacionCup::Tres,
            5 => DenominacionCup::Cinco,
            10 => DenominacionCup::Diez,
            20 => DenominacionCup::Veinte,
            50 => DenominacionCup::Cincuenta,
            100 => DenominacionCup::Cien,
            200 => DenominacionCup::Doscientos,
            500 => DenominacionCup::Quinientos,
            1000 => DenominacionCup::Mil,
            otro => {
                return Err(VXPMError::ImporteInvalido {
                    entrada: format!("denominación CUP desconocida: {otro}"),
                });
            }
        };
        let entry = mapa.entry(denom).or_insert(0_u32);
        *entry = entry.saturating_add(item.cantidad);
    }
    ConteoCaja::nuevo(mapa, Cup::desde_centavos(monedas_centavos))
}

fn calcular_resumen_turno(
    bd: &BaseDatos,
    loc_id: &LocalId,
    turno: &Turno,
) -> AppResult<ResumenTurno> {
    let ventas = bd.ventas().listar_por_turno(loc_id, turno.id())?;
    let mut ventas_efectivo = Cup::CERO;
    let mut ventas_transferencia = Cup::CERO;
    for v in &ventas {
        match v.metodo_pago() {
            MetodoPago::Efectivo => ventas_efectivo = ventas_efectivo.sumar(v.total())?,
            MetodoPago::Transferencia(_) => {
                ventas_transferencia = ventas_transferencia.sumar(v.total())?;
            }
        }
    }
    let movs = bd.turnos().listar_movimientos(loc_id, turno.id())?;
    let mut entradas_caja = Cup::CERO;
    let mut salidas_caja = Cup::CERO;
    for m in &movs {
        match m.tipo() {
            TipoMovimientoCaja::Entrada => entradas_caja = entradas_caja.sumar(m.importe())?,
            TipoMovimientoCaja::Salida => salidas_caja = salidas_caja.sumar(m.importe())?,
            TipoMovimientoCaja::CorreccionVenta => {
                if m.importe().es_negativo() {
                    salidas_caja = salidas_caja.restar(m.importe())?;
                } else {
                    entradas_caja = entradas_caja.sumar(m.importe())?;
                }
            }
        }
    }
    Ok(ResumenTurno {
        fondo_inicial: turno.fondo_inicial(),
        ventas_efectivo,
        ventas_transferencia,
        entradas_caja,
        salidas_caja,
        cantidad_ventas: u64::try_from(ventas.len()).unwrap_or(u64::MAX),
    })
}

fn turno_a_dto(t: &Turno) -> AppResult<TurnoDto> {
    let estado = match t.estado() {
        EstadoTurno::Abierto => EstadoTurnoDto::Abierto,
        EstadoTurno::PendienteConfirmacionCierre => EstadoTurnoDto::PendienteConfirmacionCierre,
        EstadoTurno::Cerrado => EstadoTurnoDto::Cerrado,
    };
    let total_contado_centavos = t
        .conteo()
        .map(ConteoCaja::total)
        .transpose()?
        .map(Cup::centavos);
    let efectivo_esperado_centavos = t
        .resumen()
        .map(ResumenTurno::efectivo_esperado)
        .transpose()?
        .map(Cup::centavos);
    Ok(TurnoDto {
        id: t.id().as_str().to_owned(),
        local_id: t.local_id().as_str().to_owned(),
        estado,
        abierto_en_ms: t.abierto_en().epoch_ms(),
        abierto_por: t.abierto_por().to_owned(),
        cerrado_en_ms: t.cerrado_en().map(Instante::epoch_ms),
        cerrado_por: t.cerrado_por().map(str::to_owned),
        fondo_inicial_centavos: t.fondo_inicial().centavos(),
        total_contado_centavos,
        efectivo_esperado_centavos,
    })
}

fn convertir_metodo_desde_dto(dto: MetodoPagoDto) -> AppResult<MetodoPago> {
    match dto {
        MetodoPagoDto::Efectivo => Ok(MetodoPago::Efectivo),
        MetodoPagoDto::Transferencia {
            numero_transaccion,
            canal,
            telefono_origen,
        } => Ok(MetodoPago::Transferencia(DatosTransferencia::nuevo(
            &numero_transaccion,
            canal.as_deref(),
            telefono_origen.as_deref(),
        )?)),
    }
}

fn venta_a_dto(v: &Venta) -> AppResult<VentaDto> {
    let metodo_pago = match v.metodo_pago() {
        MetodoPago::Efectivo => MetodoPagoDto::Efectivo,
        MetodoPago::Transferencia(t) => MetodoPagoDto::Transferencia {
            numero_transaccion: t.numero_transaccion().to_owned(),
            canal: t.canal().map(str::to_owned),
            telefono_origen: t.telefono_origen().map(str::to_owned),
        },
    };
    let detalles = v
        .detalles()
        .iter()
        .map(|d| DetalleVentaDto {
            producto_id: d.producto_id().as_str().to_owned(),
            nombre: d.nombre().to_owned(),
            categoria: d.categoria().to_owned(),
            cantidad_milesimas: d.cantidad().milesimas(),
            precio_unitario_centavos: d.precio_unitario().centavos(),
            subtotal_centavos: d.subtotal().centavos(),
        })
        .collect();
    Ok(VentaDto {
        id: v.id().as_str().to_owned(),
        operacion_id: v.operacion_id().as_str().to_owned(),
        local_id: v.local_id().as_str().to_owned(),
        turno_id: v.turno_id().as_str().to_owned(),
        fecha_ms: v.fecha().epoch_ms(),
        metodo_pago,
        total_centavos: v.total().centavos(),
        ganancia_bruta_centavos: v.ganancia_bruta()?.centavos(),
        cliente_fijo_id: v.cliente_fijo_id().map(|id| id.as_str().to_owned()),
        vendedor: v.vendedor().to_owned(),
        detalles,
    })
}

fn cliente_a_dto(c: &ClienteFijo) -> ClienteFijoDto {
    ClienteFijoDto {
        id: c.id().as_str().to_owned(),
        local_id: c.local_id().as_str().to_owned(),
        nombre: c.nombre().to_owned(),
        ci: c.ci().to_owned(),
        telefono: c.telefono().map(str::to_owned),
        activo: c.esta_activo(),
    }
}

fn perfil_a_dto(p: &Perfil) -> PerfilDto {
    PerfilDto {
        nombre: p.nombre().to_owned(),
        apellidos: p.apellidos().to_owned(),
        ci: p.ci().map(str::to_owned),
        telefono: p.telefono().map(str::to_owned),
        nombre_negocio: p.nombre_negocio().to_owned(),
        logo_path: p.logo_path().map(str::to_owned),
        tarjeta_pago_id: p.tarjeta_pago_id().map(|id| id.as_str().to_owned()),
        telefono_pago_id: p.telefono_pago_id().map(|id| id.as_str().to_owned()),
        rol: convertir_rol_a_dto(p.rol()),
        modo_uso: convertir_modo_a_dto(p.modo_uso()),
    }
}

const fn tipo_licencia_a_dto(t: TipoLicencia) -> TipoLicenciaDto {
    match t {
        TipoLicencia::Mensual => TipoLicenciaDto::Mensual,
        TipoLicencia::Trimestral => TipoLicenciaDto::Trimestral,
        TipoLicencia::Anual => TipoLicenciaDto::Anual,
        TipoLicencia::Perpetua => TipoLicenciaDto::Perpetua,
    }
}

const fn destino_a_dto(d: DestinoRaiz) -> DestinoRaizDto {
    match d {
        DestinoRaiz::Main => DestinoRaizDto::Main,
        DestinoRaiz::Bloqueo => DestinoRaizDto::Bloqueo,
    }
}

fn licencia_a_dto(estado: &LicenseState) -> EstadoLicenciaDto {
    let destino = destino_a_dto(estado.destino_raiz());
    match estado {
        LicenseState::Trial {
            dias_restantes,
            vence,
        } => EstadoLicenciaDto::Trial {
            dias_restantes: *dias_restantes,
            vence_ms: vence.epoch_ms(),
            destino,
        },
        LicenseState::TrialExpired { vencio_en } => EstadoLicenciaDto::TrialExpired {
            vencio_en_ms: vencio_en.epoch_ms(),
            destino,
        },
        LicenseState::Active {
            tipo,
            vence,
            lic_id,
            huella_emisor,
        } => EstadoLicenciaDto::Active {
            tipo: tipo_licencia_a_dto(*tipo),
            vence_ms: vence.epoch_ms(),
            lic_id: lic_id.clone(),
            huella_emisor: huella_emisor.clone(),
            destino,
        },
        LicenseState::Expired {
            tipo,
            vencio_en,
            lic_id,
        } => EstadoLicenciaDto::Expired {
            tipo: tipo_licencia_a_dto(*tipo),
            vencio_en_ms: vencio_en.epoch_ms(),
            lic_id: lic_id.clone(),
            destino,
        },
        LicenseState::Perpetual {
            lic_id,
            huella_emisor,
        } => EstadoLicenciaDto::Perpetual {
            lic_id: lic_id.clone(),
            huella_emisor: huella_emisor.clone(),
            destino,
        },
        LicenseState::Rejected { motivo } => {
            let txt = match motivo {
                MotivoRechazo::FirmaInvalida => "Firma digital inválida.",
                MotivoRechazo::EmisorNoConfiable => "Emisor no reconocido en el directorio.",
                MotivoRechazo::Revocada => "Licencia o dispositivo revocado.",
                MotivoRechazo::OtroDispositivo => "Licencia emitida para otro dispositivo.",
                MotivoRechazo::FormatoInvalido => "Formato de licencia inválido.",
                MotivoRechazo::RelojAlterado => "Se detectó un retroceso anómalo del reloj.",
            };
            EstadoLicenciaDto::Rejected {
                motivo: txt.to_owned(),
                destino,
            }
        }
        LicenseState::None => EstadoLicenciaDto::None { destino },
    }
}

fn respaldo_a_dto(r: &ResultadoRespaldo) -> ResultadoRespaldoDto {
    ResultadoRespaldoDto {
        nombre_archivo: r.nombre_archivo.clone(),
        mensaje: r.mensaje.clone(),
        bytes_totales: u64::try_from(r.bytes_totales).unwrap_or(u64::MAX),
        cantidad_locales: u64::try_from(r.cantidad_locales).unwrap_or(u64::MAX),
        advertencias: r.advertencias.clone(),
    }
}

fn auditoria_a_dto(a: &RegistroAuditoria) -> RegistroAuditoriaDto {
    let accion = match a.accion() {
        AccionAuditoria::Crear => "crear",
        AccionAuditoria::Actualizar => "actualizar",
        AccionAuditoria::Corregir => "corregir",
        AccionAuditoria::Desactivar => "desactivar",
        AccionAuditoria::Cerrar => "cerrar",
        AccionAuditoria::Revocar => "revocar",
    };
    RegistroAuditoriaDto {
        id: a.id().as_str().to_owned(),
        entidad: a.entidad().to_owned(),
        entidad_id: a.entidad_id().as_str().to_owned(),
        local_id: a.local_id().as_str().to_owned(),
        accion: accion.to_owned(),
        antes_json: a.antes_json().map(str::to_owned),
        despues_json: a.despues_json().map(str::to_owned),
        fecha_ms: a.fecha().epoch_ms(),
        autor: a.autor().to_owned(),
    }
}

fn conectar_con_reintento(destinos: &[String]) -> AppResult<std::net::TcpStream> {
    if destinos.is_empty() {
        return Err(VXPMError::SyncTransporte {
            detalle: "sin dirección de destino".to_owned(),
        });
    }
    let mut backoff = ReintentoConexion::nuevo(150, 600, 20);
    let mut ultimo_err = VXPMError::SyncTransporte {
        detalle: "sin respuesta".to_owned(),
    };
    for intento in 0..2 {
        for dir in destinos {
            match conectar_tcp(dir, 2_500) {
                Ok(sock) => {
                    backoff.registrar_exito();
                    return Ok(sock);
                }
                Err(e) => ultimo_err = e,
            }
        }
        if intento == 0 {
            std::thread::sleep(backoff.siguiente_espera());
        }
    }
    Err(ultimo_err)
}

const fn transporte_a_dto(t: ModoTransporte) -> ModoTransporteDto {
    match t {
        ModoTransporte::Hotspot => ModoTransporteDto::Hotspot,
        ModoTransporte::WifiMdns => ModoTransporteDto::WifiMdns,
        ModoTransporte::RelayE2ee => ModoTransporteDto::RelayE2ee,
    }
}

const fn transporte_desde_dto(t: ModoTransporteDto) -> ModoTransporte {
    match t {
        ModoTransporteDto::Hotspot => ModoTransporte::Hotspot,
        ModoTransporteDto::WifiMdns => ModoTransporte::WifiMdns,
        ModoTransporteDto::RelayE2ee => ModoTransporte::RelayE2ee,
    }
}

const fn politica_a_dto(p: PoliticaConflicto) -> PoliticaConflictoDto {
    match p {
        PoliticaConflicto::PrincipalDecide => PoliticaConflictoDto::PrincipalDecide,
        PoliticaConflicto::LastWriteWins => PoliticaConflictoDto::LastWriteWins,
    }
}

const fn politica_desde_dto(p: PoliticaConflictoDto) -> PoliticaConflicto {
    match p {
        PoliticaConflictoDto::PrincipalDecide => PoliticaConflicto::PrincipalDecide,
        PoliticaConflictoDto::LastWriteWins => PoliticaConflicto::LastWriteWins,
    }
}

const fn aviso_a_dto(a: AvisoSync) -> AvisoSyncDto {
    match a {
        AvisoSync::SinConexion => AvisoSyncDto::SinConexion,
        AvisoSync::EsperandoPares => AvisoSyncDto::EsperandoPares,
        AvisoSync::Conectando => AvisoSyncDto::Conectando,
        AvisoSync::Sincronizando => AvisoSyncDto::Sincronizando,
        AvisoSync::AlDia => AvisoSyncDto::AlDia,
        AvisoSync::ConConflictos => AvisoSyncDto::ConConflictos,
        AvisoSync::Error => AvisoSyncDto::Error,
        AvisoSync::Revocado => AvisoSyncDto::Revocado,
    }
}

const fn estado_cmd_a_dto(e: EstadoComandoSync) -> EstadoComandoSyncDto {
    match e {
        EstadoComandoSync::Pendiente => EstadoComandoSyncDto::Pendiente,
        EstadoComandoSync::Enviado => EstadoComandoSyncDto::Enviado,
        EstadoComandoSync::Aplicado => EstadoComandoSyncDto::Aplicado,
        EstadoComandoSync::Rechazado => EstadoComandoSyncDto::Rechazado,
    }
}

const fn estado_cmd_desde_dto(e: EstadoComandoSyncDto) -> EstadoComandoSync {
    match e {
        EstadoComandoSyncDto::Pendiente => EstadoComandoSync::Pendiente,
        EstadoComandoSyncDto::Enviado => EstadoComandoSync::Enviado,
        EstadoComandoSyncDto::Aplicado => EstadoComandoSync::Aplicado,
        EstadoComandoSyncDto::Rechazado => EstadoComandoSync::Rechazado,
    }
}

const fn resolucion_a_dto(r: ResolucionConflicto) -> ResolucionConflictoDto {
    match r {
        ResolucionConflicto::ConservarPrincipal => ResolucionConflictoDto::ConservarPrincipal,
        ResolucionConflicto::AplicarSecundaria => ResolucionConflictoDto::AplicarSecundaria,
    }
}

const fn resolucion_desde_dto(r: ResolucionConflictoDto) -> ResolucionConflicto {
    match r {
        ResolucionConflictoDto::ConservarPrincipal => ResolucionConflicto::ConservarPrincipal,
        ResolucionConflictoDto::AplicarSecundaria => ResolucionConflicto::AplicarSecundaria,
    }
}

fn estado_sync_a_dto(s: &EstadoSyncSnapshot) -> EstadoSyncDto {
    EstadoSyncDto {
        aviso: aviso_a_dto(s.aviso),
        pendientes: s.operaciones.pendientes,
        enviados: s.operaciones.enviados,
        aplicados: s.operaciones.aplicados,
        rechazados: s.operaciones.rechazados,
        conflictos_pendientes: s.operaciones.conflictos_pendientes,
        turnos_por_confirmar: s.operaciones.turnos_por_confirmar,
        transporte_preferido: transporte_a_dto(s.transporte_preferido),
        politica_conflicto: politica_a_dto(s.politica_conflicto),
        servidor_activo: s.servidor_activo,
        direccion_servidor: s.direccion_servidor.clone(),
        direccion_remota: s.direccion_remota.clone(),
        relay_url: s.relay_url.clone(),
        relay_sala: s.relay_sala.clone(),
        clave_publica_local_hex: s.clave_publica_local_hex.clone(),
        ultimo_sync_en_ms: s.ultimo_sync_en_ms,
        ultimo_mensaje: s.ultimo_mensaje.clone(),
        emparejado: s.emparejado,
    }
}

fn resultado_sync_a_dto(r: &ResultadoCicloSync) -> ResultadoSyncDto {
    ResultadoSyncDto {
        enviados_aplicados: r.enviados_aplicados,
        enviados_duplicados: r.enviados_duplicados,
        conflictos_detectados: r.conflictos_detectados,
        enviados_rechazados: r.enviados_rechazados,
        recibidos_aplicados: r.recibidos_aplicados,
        copia_base_aplicada: r.copia_base_aplicada,
        cierre_remoto_aplicado: r.cierre_remoto_aplicado,
        peer_dispositivo_id: r.peer_dispositivo_id.clone(),
        local_id: r.local_id.clone(),
        finalizado_en_ms: r.finalizado_en_ms,
    }
}

fn anuncio_a_dto(a: &AnuncioPrincipal) -> AnuncioPrincipalDto {
    AnuncioPrincipalDto {
        negocio_nombre: a.negocio_nombre.clone(),
        principal_device_id: a.principal_device_id.clone(),
        endpoint: a.endpoint(),
        transporte: transporte_a_dto(a.transporte),
        emitido_en_ms: a.emitido_en_ms,
    }
}

fn hotspot_a_dto(c: &ConfigHotspot) -> ConfigHotspotDto {
    ConfigHotspotDto {
        plataforma: c.plataforma.clone(),
        es_programatico: c.capacidad == CapacidadHotspot::Programatico,
        ssid: c.ssid.clone(),
        clave_wpa2: c.clave_wpa2.clone(),
        mecanismo: c.mecanismo.clone(),
        pasos: c.pasos.clone(),
    }
}

fn comando_sync_a_dto(c: &ComandoSync) -> ComandoSyncDto {
    let (tipo, creado_en_ms) = SobreComando::desde_json(c.payload()).map_or_else(
        |_| ("desconocido".to_owned(), 0),
        |s| (s.payload.etiqueta_tipo().to_owned(), s.creado_en_ms),
    );
    ComandoSyncDto {
        id: c.id().as_str().to_owned(),
        huella: c.huella().as_str().to_owned(),
        local_id: c.local_id().as_str().to_owned(),
        origen: c.origen().as_str().to_owned(),
        tipo_comando: tipo,
        estado: estado_cmd_a_dto(c.estado()),
        intentos: c.intentos(),
        creado_en_ms,
    }
}

fn conflicto_a_dto(c: &ConflictoSync) -> ConflictoSyncDto {
    ConflictoSyncDto {
        id: c.id.clone(),
        local_id: c.local_id.clone(),
        huella_comando: c.huella_comando.clone(),
        tipo_entidad: c.tipo_entidad.clone(),
        entidad_id: c.entidad_id.clone(),
        descripcion: c.descripcion.clone(),
        origen_dispositivo_id: c.origen_dispositivo_id.clone(),
        valor_principal_json: c.valor_principal_json.clone(),
        valor_secundaria_json: c.valor_secundaria_json.clone(),
        detectado_en_ms: c.detectado_en_ms,
        resolucion: c.resolucion.map(resolucion_a_dto),
    }
}
