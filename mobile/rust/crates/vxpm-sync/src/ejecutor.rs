// SYN-07, SYN-08, SYN-13, SYN-14, USR-08
//! `EjecutorComandos`: aplica comandos idempotentemente con aislamiento multi-local y `SYN-13`.

use vxpm_core::{AppResult, EntidadId, Instante, LocalId, VXPMError, Rol};
use vxpm_crypto::hash_sha256;
use vxpm_data::BaseDatos;
use vxpm_domain::model::{
    AccionAuditoria, ClienteFijo, EstadoComandoSync, EstadoTurno, Insumo, Producto,
    RegistroAuditoria, Servicio,
};
use serde::{Deserialize, Serialize};

use crate::bandeja::BandejaComandos;
use crate::estado::PoliticaConflicto;
use crate::protocolo::{AcuseComando, EstadoAcuse, SobreComando, TipoComandoPayload};

/// Clave en `config_kv` donde persisten los conflictos mutables (`SYN-13`, esquema `v1`).
pub const CLAVE_CONFLICTOS_JSON: &str = "sync_conflictos_json";

/// Clave en `config_kv` con marcas de tiempo de última edición por entidad para `LWW`.
const CLAVE_TS_MUTABLES_JSON: &str = "sync_ts_mutables_json";

/// Decisión del usuario Principal al resolver un conflicto (`SYN-13`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResolucionConflicto {
    /// Mantiene la versión actualmente guardada en el dispositivo Principal.
    ConservarPrincipal,
    /// Acepta y aplica la versión propuesta por la Secundaria.
    AplicarSecundaria,
}

/// Conflicto detectado sobre una entidad mutable (`SYN-13`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConflictoSync {
    /// Identificador único del conflicto.
    pub id: String,
    /// Local al que pertenece la entidad.
    pub local_id: String,
    /// Huella `SHA-256` del comando en conflicto.
    pub huella_comando: String,
    /// Tipo de entidad (`producto`, `insumo`, `servicio`, `cliente`).
    pub tipo_entidad: String,
    /// Identificador de la entidad.
    pub entidad_id: String,
    /// Nombre legible para mostrar en la pantalla `MOD-14`.
    pub descripcion: String,
    /// Dispositivo secundario origen.
    pub origen_dispositivo_id: String,
    /// Resumen JSON de la versión local del Principal.
    pub valor_principal_json: String,
    /// Resumen JSON de la versión propuesta por la Secundaria.
    pub valor_secundaria_json: String,
    /// Sobre completo listo para aplicarse si el Principal elige `AplicarSecundaria`.
    pub sobre_secundaria_json: String,
    /// Instante de detección UTC (ms).
    pub detectado_en_ms: i64,
    /// Resolución aplicada (`None` si aún está pendiente).
    pub resolucion: Option<ResolucionConflicto>,
}

/// Calcula un hash `SHA-256` estable de una entidad mutable para detección de conflictos (`SYN-13`).
pub fn hash_entidad_mutable<T: Serialize>(valor: &T) -> AppResult<String> {
    let bytes = serde_json::to_vec(valor).map_err(|_| VXPMError::SyncComandoInvalido {
        detalle: "hash entidad".to_owned(),
    })?;
    Ok(hash_sha256(&bytes).a_hex())
}

/// Ejecutor idempotente de [`SobreComando`] (`SYN-07`, `SYN-08`, `SYN-13`, `SYN-14`).
pub struct EjecutorComandos<'a> {
    bd: &'a BaseDatos,
    politica: PoliticaConflicto,
}

impl<'a> EjecutorComandos<'a> {
    /// Construye un ejecutor con la política de conflictos configurada.
    #[must_use]
    pub const fn nuevo(bd: &'a BaseDatos, politica: PoliticaConflicto) -> Self {
        Self { bd, politica }
    }

    /// Aplica un sobre recibido desde `rol_emisor` restringido a `local_autorizado` (`SYN-14`).
    pub fn aplicar_sobre(
        &self,
        sobre: &SobreComando,
        rol_emisor: Rol,
        local_autorizado: Option<&LocalId>,
        clave_emisor_esperada_hex: Option<&str>,
        ahora: Instante,
    ) -> AppResult<AcuseComando> {
        let huella = sobre.calcular_huella_hex()?;
        let bandeja = BandejaComandos::nueva(self.bd);

        if bandeja.ya_aplicado(&huella)? {
            return Ok(AcuseComando {
                huella,
                estado: EstadoAcuse::Duplicado,
            });
        }

        if let Err(err) = sobre.verificar_firma(clave_emisor_esperada_hex) {
            let _ = bandeja.registrar_procesado(sobre, EstadoComandoSync::Rechazado);
            return Ok(acuse_rechazado(huella, &err));
        }

        let local_cmd = match LocalId::parsear(sobre.local_id.clone()) {
            Ok(id) => id,
            Err(err) => return Ok(acuse_rechazado(huella, &err)),
        };
        if let Some(permitido) = local_autorizado {
            if &local_cmd != permitido {
                let err = VXPMError::LocalNoAsignado;
                let _ = bandeja.registrar_procesado(sobre, EstadoComandoSync::Rechazado);
                return Ok(acuse_rechazado(huella, &err));
            }
        }
        if rol_emisor == Rol::Secundaria && sobre.payload.solo_principal() {
            let err = VXPMError::PermisoDenegado {
                rol: "Secundaria".to_owned(),
            };
            let _ = bandeja.registrar_procesado(sobre, EstadoComandoSync::Rechazado);
            return Ok(acuse_rechazado(huella, &err));
        }

        match self.ejecutar_payload(&local_cmd, &huella, sobre, rol_emisor, ahora) {
            Ok(EstadoAcuse::Aplicado) => {
                let _ = bandeja.registrar_procesado(sobre, EstadoComandoSync::Aplicado);
                Ok(AcuseComando {
                    huella,
                    estado: EstadoAcuse::Aplicado,
                })
            }
            Ok(EstadoAcuse::Duplicado) => {
                let _ = bandeja.registrar_procesado(sobre, EstadoComandoSync::Aplicado);
                Ok(AcuseComando {
                    huella,
                    estado: EstadoAcuse::Duplicado,
                })
            }
            Ok(EstadoAcuse::Conflicto { conflicto_id }) => {
                let _ = bandeja.registrar_procesado(sobre, EstadoComandoSync::Rechazado);
                Ok(AcuseComando {
                    huella,
                    estado: EstadoAcuse::Conflicto { conflicto_id },
                })
            }
            Ok(EstadoAcuse::Rechazado { codigo, motivo }) => {
                let _ = bandeja.registrar_procesado(sobre, EstadoComandoSync::Rechazado);
                Ok(AcuseComando {
                    huella,
                    estado: EstadoAcuse::Rechazado { codigo, motivo },
                })
            }
            Err(err) => {
                let _ = bandeja.registrar_procesado(sobre, EstadoComandoSync::Rechazado);
                Ok(acuse_rechazado(huella, &err))
            }
        }
    }

    #[allow(clippy::too_many_lines)]
    fn ejecutar_payload(
        &self,
        local_cmd: &LocalId,
        huella: &str,
        sobre: &SobreComando,
        rol_emisor: Rol,
        ahora: Instante,
    ) -> AppResult<EstadoAcuse> {
        match &sobre.payload {
            TipoComandoPayload::RegistrarVenta {
                venta,
                movimientos_stock,
            } => {
                if venta.local_id() != local_cmd {
                    return Err(VXPMError::LocalNoAsignado);
                }
                if self
                    .bd
                    .ventas()
                    .obtener_por_operacion(local_cmd, venta.operacion_id())?
                    .is_some()
                {
                    return Ok(EstadoAcuse::Duplicado);
                }
                match self.bd.ventas().registrar(venta) {
                    Ok(()) => {}
                    Err(VXPMError::RegistroDuplicado { .. }) => {
                        return Ok(EstadoAcuse::Duplicado);
                    }
                    Err(e) => return Err(e),
                }
                for mov in movimientos_stock {
                    if mov.local_id() != local_cmd {
                        return Err(VXPMError::LocalNoAsignado);
                    }
                    let res = self
                        .bd
                        .gestion()
                        .registrar_movimiento_y_actualizar_producto(mov);
                    match res {
                        Ok(_) => {
                            let _ = self.bd.gestion().marcar_sincronizado(
                                local_cmd,
                                mov.operacion_id(),
                                ahora,
                            );
                        }
                        Err(VXPMError::RegistroDuplicado { .. }) => {}
                        Err(VXPMError::NoEncontrado { .. }) => {
                            // Puede ser un servicio o insumo sin fila en `producto`.
                            match self.bd.gestion().registrar_movimiento_stock(mov) {
                                Ok(()) | Err(VXPMError::RegistroDuplicado { .. }) => {}
                                Err(e) => return Err(e),
                            }
                        }
                        Err(e) => return Err(e),
                    }
                }
                Ok(EstadoAcuse::Aplicado)
            }
            TipoComandoPayload::RegistrarMovimientoStock {
                movimiento,
                es_producto,
            } => {
                if movimiento.local_id() != local_cmd {
                    return Err(VXPMError::LocalNoAsignado);
                }
                let r = if *es_producto {
                    self.bd
                        .gestion()
                        .registrar_movimiento_y_actualizar_producto(movimiento)
                        .map(|_| ())
                } else {
                    self.bd.gestion().registrar_movimiento_stock(movimiento)
                };
                match r {
                    Ok(()) => {
                        let _ = self.bd.gestion().marcar_sincronizado(
                            local_cmd,
                            movimiento.operacion_id(),
                            ahora,
                        );
                        Ok(EstadoAcuse::Aplicado)
                    }
                    Err(VXPMError::RegistroDuplicado { .. }) => Ok(EstadoAcuse::Duplicado),
                    Err(e) => Err(e),
                }
            }
            TipoComandoPayload::AbrirTurno { turno } => {
                if turno.local_id() != local_cmd {
                    return Err(VXPMError::LocalNoAsignado);
                }
                if self.bd.turnos().obtener(local_cmd, turno.id())?.is_some() {
                    return Ok(EstadoAcuse::Duplicado);
                }
                self.bd.turnos().abrir(turno)?;
                Ok(EstadoAcuse::Aplicado)
            }
            TipoComandoPayload::SolicitarCierreTurno {
                turno_id,
                solicitado_en_ms,
                solicitado_por,
                resumen,
                conteo,
            } => {
                let tid = EntidadId::parsear(turno_id.clone())?;
                let turno_opt = self.bd.turnos().obtener(local_cmd, &tid)?;
                let turno = turno_opt.ok_or_else(|| VXPMError::NoEncontrado {
                    entidad: "turno".to_owned(),
                })?;
                if turno.estado() == EstadoTurno::PendienteConfirmacionCierre
                    || turno.estado() == EstadoTurno::Cerrado
                {
                    return Ok(EstadoAcuse::Duplicado);
                }
                let instante = Instante::desde_epoch_ms(*solicitado_en_ms)?;
                let actualizado = turno.solicitar_cierre_offline(
                    instante,
                    solicitado_por,
                    resumen.clone(),
                    conteo.clone(),
                )?;
                self.bd.turnos().solicitar_cierre_offline(&actualizado)?;
                Ok(EstadoAcuse::Aplicado)
            }
            TipoComandoPayload::ConfirmarCierreTurno {
                turno_id,
                cerrado_en_ms,
                confirmado_por,
            } => {
                let tid = EntidadId::parsear(turno_id.clone())?;
                let turno_opt = self.bd.turnos().obtener(local_cmd, &tid)?;
                let turno = turno_opt.ok_or_else(|| VXPMError::NoEncontrado {
                    entidad: "turno".to_owned(),
                })?;
                if turno.estado() == EstadoTurno::Cerrado {
                    return Ok(EstadoAcuse::Duplicado);
                }
                let cerrado_en = Instante::desde_epoch_ms(*cerrado_en_ms)?;
                let cerrado = turno.confirmar_cierre(cerrado_en, confirmado_por)?;
                self.bd.turnos().cerrar(&cerrado)?;
                Ok(EstadoAcuse::Aplicado)
            }
            TipoComandoPayload::RegistrarMovimientoCaja { movimiento } => {
                if movimiento.local_id() != local_cmd {
                    return Err(VXPMError::LocalNoAsignado);
                }
                match self.bd.turnos().registrar_movimiento(movimiento) {
                    Ok(()) => Ok(EstadoAcuse::Aplicado),
                    Err(VXPMError::RegistroDuplicado { .. }) => Ok(EstadoAcuse::Duplicado),
                    Err(e) => Err(e),
                }
            }
            TipoComandoPayload::UpsertProducto {
                producto,
                base_hash_hex,
            } => self.aplicar_upsert_producto(
                local_cmd,
                huella,
                sobre,
                rol_emisor,
                producto,
                base_hash_hex.as_deref(),
                ahora,
            ),
            TipoComandoPayload::UpsertInsumo {
                insumo,
                base_hash_hex,
            } => self.aplicar_upsert_insumo(
                local_cmd,
                huella,
                sobre,
                rol_emisor,
                insumo,
                base_hash_hex.as_deref(),
                ahora,
            ),
            TipoComandoPayload::UpsertServicio {
                servicio,
                base_hash_hex,
            } => self.aplicar_upsert_servicio(
                local_cmd,
                huella,
                sobre,
                rol_emisor,
                servicio,
                base_hash_hex.as_deref(),
                ahora,
            ),
            TipoComandoPayload::UpsertCliente {
                cliente,
                base_hash_hex,
            } => self.aplicar_upsert_cliente(
                local_cmd,
                huella,
                sobre,
                rol_emisor,
                cliente,
                base_hash_hex.as_deref(),
                ahora,
            ),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn aplicar_upsert_producto(
        &self,
        local_cmd: &LocalId,
        huella: &str,
        sobre: &SobreComando,
        rol_emisor: Rol,
        producto: &Producto,
        base_hash_hex: Option<&str>,
        ahora: Instante,
    ) -> AppResult<EstadoAcuse> {
        if producto.local_id() != local_cmd {
            return Err(VXPMError::LocalNoAsignado);
        }
        let clave_ts = format!("producto:{}:{}", local_cmd.as_str(), producto.id().as_str());
        if let Some(actual) = self.bd.productos().obtener(local_cmd, producto.id())? {
            if &actual == producto {
                return Ok(EstadoAcuse::Duplicado);
            }
            if let Some(acuse) = self.evaluar_conflicto_mutable(
                "producto",
                producto.id().as_str(),
                producto.nombre(),
                &clave_ts,
                &actual,
                producto,
                base_hash_hex,
                huella,
                sobre,
                rol_emisor,
                ahora,
            )? {
                return Ok(acuse);
            }
            self.bd.productos().actualizar(producto)?;
        } else {
            self.bd.productos().crear(producto)?;
        }
        guardar_ts_mutable(self.bd, &clave_ts, sobre.creado_en_ms)?;
        Ok(EstadoAcuse::Aplicado)
    }

    #[allow(clippy::too_many_arguments)]
    fn aplicar_upsert_insumo(
        &self,
        local_cmd: &LocalId,
        huella: &str,
        sobre: &SobreComando,
        rol_emisor: Rol,
        insumo: &Insumo,
        base_hash_hex: Option<&str>,
        ahora: Instante,
    ) -> AppResult<EstadoAcuse> {
        if insumo.local_id() != local_cmd {
            return Err(VXPMError::LocalNoAsignado);
        }
        let clave_ts = format!("insumo:{}:{}", local_cmd.as_str(), insumo.id().as_str());
        if let Some(actual) = self.bd.insumos().obtener(local_cmd, insumo.id())? {
            if &actual == insumo {
                return Ok(EstadoAcuse::Duplicado);
            }
            if let Some(acuse) = self.evaluar_conflicto_mutable(
                "insumo",
                insumo.id().as_str(),
                insumo.nombre(),
                &clave_ts,
                &actual,
                insumo,
                base_hash_hex,
                huella,
                sobre,
                rol_emisor,
                ahora,
            )? {
                return Ok(acuse);
            }
            self.bd.insumos().actualizar(insumo)?;
        } else {
            self.bd.insumos().crear(insumo)?;
        }
        guardar_ts_mutable(self.bd, &clave_ts, sobre.creado_en_ms)?;
        Ok(EstadoAcuse::Aplicado)
    }

    #[allow(clippy::too_many_arguments)]
    fn aplicar_upsert_servicio(
        &self,
        local_cmd: &LocalId,
        huella: &str,
        sobre: &SobreComando,
        rol_emisor: Rol,
        servicio: &Servicio,
        base_hash_hex: Option<&str>,
        ahora: Instante,
    ) -> AppResult<EstadoAcuse> {
        if servicio.local_id() != local_cmd {
            return Err(VXPMError::LocalNoAsignado);
        }
        let clave_ts = format!("servicio:{}:{}", local_cmd.as_str(), servicio.id().as_str());
        if let Some(actual) = self.bd.servicios().obtener(local_cmd, servicio.id())? {
            if &actual == servicio {
                return Ok(EstadoAcuse::Duplicado);
            }
            if let Some(acuse) = self.evaluar_conflicto_mutable(
                "servicio",
                servicio.id().as_str(),
                servicio.nombre(),
                &clave_ts,
                &actual,
                servicio,
                base_hash_hex,
                huella,
                sobre,
                rol_emisor,
                ahora,
            )? {
                return Ok(acuse);
            }
            self.bd.servicios().actualizar(servicio)?;
        } else {
            self.bd.servicios().crear(servicio)?;
        }
        guardar_ts_mutable(self.bd, &clave_ts, sobre.creado_en_ms)?;
        Ok(EstadoAcuse::Aplicado)
    }

    #[allow(clippy::too_many_arguments)]
    fn aplicar_upsert_cliente(
        &self,
        local_cmd: &LocalId,
        huella: &str,
        sobre: &SobreComando,
        rol_emisor: Rol,
        cliente: &ClienteFijo,
        base_hash_hex: Option<&str>,
        ahora: Instante,
    ) -> AppResult<EstadoAcuse> {
        if cliente.local_id() != local_cmd {
            return Err(VXPMError::LocalNoAsignado);
        }
        let clave_ts = format!("cliente:{}:{}", local_cmd.as_str(), cliente.id().as_str());
        if let Some(actual) = self.bd.clientes().obtener(local_cmd, cliente.id())? {
            if &actual == cliente {
                return Ok(EstadoAcuse::Duplicado);
            }
            if let Some(acuse) = self.evaluar_conflicto_mutable(
                "cliente",
                cliente.id().as_str(),
                cliente.nombre(),
                &clave_ts,
                &actual,
                cliente,
                base_hash_hex,
                huella,
                sobre,
                rol_emisor,
                ahora,
            )? {
                return Ok(acuse);
            }
            self.bd.clientes().actualizar(cliente)?;
        } else {
            self.bd.clientes().crear(cliente)?;
        }
        guardar_ts_mutable(self.bd, &clave_ts, sobre.creado_en_ms)?;
        Ok(EstadoAcuse::Aplicado)
    }

    #[allow(clippy::too_many_arguments)]
    fn evaluar_conflicto_mutable<T: Serialize>(
        &self,
        tipo_entidad: &str,
        entidad_id: &str,
        descripcion: &str,
        clave_ts: &str,
        actual: &T,
        propuesto: &T,
        base_hash_hex: Option<&str>,
        huella: &str,
        sobre: &SobreComando,
        rol_emisor: Rol,
        ahora: Instante,
    ) -> AppResult<Option<EstadoAcuse>> {
        // El Principal es la autoridad cuando replica hacia una Secundaria (`SYN-13`).
        if rol_emisor == Rol::Principal {
            return Ok(None);
        }
        let hash_actual = hash_entidad_mutable(actual)?;
        let hay_divergencia = match base_hash_hex {
            Some(base) => !base.eq_ignore_ascii_case(&hash_actual),
            None => true,
        };
        if !hay_divergencia {
            return Ok(None);
        }

        match self.politica {
            PoliticaConflicto::LastWriteWins => {
                let ts_local = obtener_ts_mutable(self.bd, clave_ts)?.unwrap_or(0);
                if sobre.creado_en_ms > ts_local {
                    // Gana la escritura más reciente (Secundaria).
                    Ok(None)
                } else {
                    // Empate o Principal más reciente: conserva Principal.
                    Ok(Some(EstadoAcuse::Duplicado))
                }
            }
            PoliticaConflicto::PrincipalDecide => {
                let conflicto_id = EntidadId::nuevo().as_str().to_owned();
                let valor_principal_json =
                    serde_json::to_string(actual).unwrap_or_else(|_| "{}".to_owned());
                let valor_secundaria_json =
                    serde_json::to_string(propuesto).unwrap_or_else(|_| "{}".to_owned());
                let conflicto = ConflictoSync {
                    id: conflicto_id.clone(),
                    local_id: sobre.local_id.clone(),
                    huella_comando: huella.to_owned(),
                    tipo_entidad: tipo_entidad.to_owned(),
                    entidad_id: entidad_id.to_owned(),
                    descripcion: descripcion.to_owned(),
                    origen_dispositivo_id: sobre.origen_dispositivo_id.clone(),
                    valor_principal_json,
                    valor_secundaria_json,
                    sobre_secundaria_json: sobre.a_json()?,
                    detectado_en_ms: ahora.epoch_ms(),
                    resolucion: None,
                };
                agregar_conflicto(self.bd, conflicto)?;
                Ok(Some(EstadoAcuse::Conflicto { conflicto_id }))
            }
        }
    }
}

/// Lista los conflictos registrados en `config_kv` (`SYN-13`).
pub fn listar_conflictos(bd: &BaseDatos, solo_pendientes: bool) -> AppResult<Vec<ConflictoSync>> {
    let raw = bd.config().obtener(CLAVE_CONFLICTOS_JSON)?;
    let todos: Vec<ConflictoSync> = raw
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    if solo_pendientes {
        Ok(todos
            .into_iter()
            .filter(|c| c.resolucion.is_none())
            .collect())
    } else {
        Ok(todos)
    }
}

/// Resuelve un conflicto pendiente desde la app Principal dejando rastro en auditoría (`SYN-13`).
pub fn resolver_conflicto(
    bd: &BaseDatos,
    conflicto_id: &str,
    resolucion: ResolucionConflicto,
    autor: &str,
    ahora: Instante,
) -> AppResult<ConflictoSync> {
    let mut todos = listar_conflictos(bd, false)?;
    let idx = todos
        .iter()
        .position(|c| c.id == conflicto_id)
        .ok_or_else(|| VXPMError::NoEncontrado {
            entidad: "conflicto_sync".to_owned(),
        })?;
    if todos[idx].resolucion.is_some() {
        return Ok(todos[idx].clone());
    }
    let local_id = LocalId::parsear(todos[idx].local_id.clone())?;
    let entidad_id = EntidadId::parsear(todos[idx].entidad_id.clone())?;

    if resolucion == ResolucionConflicto::AplicarSecundaria {
        let sobre = SobreComando::desde_json(&todos[idx].sobre_secundaria_json)?;
        let clave_ts = format!(
            "{}:{}:{}",
            todos[idx].tipo_entidad,
            local_id.as_str(),
            entidad_id.as_str()
        );
        match &sobre.payload {
            TipoComandoPayload::UpsertProducto { producto, .. } => {
                if bd.productos().obtener(&local_id, producto.id())?.is_some() {
                    bd.productos().actualizar(producto)?;
                } else {
                    bd.productos().crear(producto)?;
                }
            }
            TipoComandoPayload::UpsertInsumo { insumo, .. } => {
                if bd.insumos().obtener(&local_id, insumo.id())?.is_some() {
                    bd.insumos().actualizar(insumo)?;
                } else {
                    bd.insumos().crear(insumo)?;
                }
            }
            TipoComandoPayload::UpsertServicio { servicio, .. } => {
                if bd.servicios().obtener(&local_id, servicio.id())?.is_some() {
                    bd.servicios().actualizar(servicio)?;
                } else {
                    bd.servicios().crear(servicio)?;
                }
            }
            TipoComandoPayload::UpsertCliente { cliente, .. } => {
                if bd.clientes().obtener(&local_id, cliente.id())?.is_some() {
                    bd.clientes().actualizar(cliente)?;
                } else {
                    bd.clientes().crear(cliente)?;
                }
            }
            _ => {}
        }
        guardar_ts_mutable(bd, &clave_ts, ahora.epoch_ms())?;
        let _ = BandejaComandos::nueva(bd).actualizar_por_huella(
            &todos[idx].huella_comando,
            EstadoComandoSync::Aplicado,
            false,
        );
    }

    let despues = match resolucion {
        ResolucionConflicto::ConservarPrincipal => todos[idx].valor_principal_json.as_str(),
        ResolucionConflicto::AplicarSecundaria => todos[idx].valor_secundaria_json.as_str(),
    };
    let audit = RegistroAuditoria::nuevo(
        EntidadId::nuevo(),
        &todos[idx].tipo_entidad,
        entidad_id,
        local_id,
        AccionAuditoria::Corregir,
        Some(&todos[idx].valor_principal_json),
        Some(despues),
        ahora,
        autor,
    )?;
    bd.auditoria().registrar(&audit)?;

    todos[idx].resolucion = Some(resolucion);
    let resuelto = todos[idx].clone();
    guardar_conflictos(bd, &todos)?;
    Ok(resuelto)
}

/// Registra el instante de una edición local en el Principal para comparación `LWW` (`SYN-13`).
pub fn registrar_edicion_local_mutable(
    bd: &BaseDatos,
    tipo_entidad: &str,
    local_id: &LocalId,
    entidad_id: &EntidadId,
    cuando: Instante,
) -> AppResult<()> {
    let lid = local_id.as_str();
    let eid = entidad_id.as_str();
    let clave = format!("{tipo_entidad}:{lid}:{eid}");
    guardar_ts_mutable(bd, &clave, cuando.epoch_ms())
}

fn agregar_conflicto(bd: &BaseDatos, conflicto: ConflictoSync) -> AppResult<()> {
    let mut todos = listar_conflictos(bd, false)?;
    todos.push(conflicto);
    guardar_conflictos(bd, &todos)
}

fn guardar_conflictos(bd: &BaseDatos, conflictos: &[ConflictoSync]) -> AppResult<()> {
    let json = serde_json::to_string(conflictos).map_err(|_| VXPMError::BaseDatosError)?;
    bd.config().establecer(CLAVE_CONFLICTOS_JSON, &json)
}

fn obtener_ts_mutable(bd: &BaseDatos, clave: &str) -> AppResult<Option<i64>> {
    let raw = bd.config().obtener(CLAVE_TS_MUTABLES_JSON)?;
    let mapa: std::collections::BTreeMap<String, i64> = raw
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    Ok(mapa.get(clave).copied())
}

fn guardar_ts_mutable(bd: &BaseDatos, clave: &str, ts_ms: i64) -> AppResult<()> {
    let raw = bd.config().obtener(CLAVE_TS_MUTABLES_JSON)?;
    let mut mapa: std::collections::BTreeMap<String, i64> = raw
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    mapa.insert(clave.to_owned(), ts_ms);
    let json = serde_json::to_string(&mapa).map_err(|_| VXPMError::BaseDatosError)?;
    bd.config().establecer(CLAVE_TS_MUTABLES_JSON, &json)
}

fn acuse_rechazado(huella: String, err: &VXPMError) -> AcuseComando {
    AcuseComando {
        huella,
        estado: EstadoAcuse::Rechazado {
            codigo: err.codigo().to_owned(),
            motivo: err.mensaje_usuario(),
        },
    }
}
