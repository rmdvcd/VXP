// SYN-01..15, SEC-04, SEC-11, LIC-17, USR-08
//! Sesiones end-to-end de sincronización (Principal ↔ Secundaria) y almacenamiento en `config_kv`.

use std::collections::BTreeMap;
use std::io::{Read, Write};

use vxpm_core::{
    AppResult, DispositivoId, EntidadId, Hex, Instante, LocalId, VXPMError, Rol,
};
use vxpm_crypto::{llenar_aleatorio, ClavePublicaEd25519};
use vxpm_data::BaseDatos;
use vxpm_domain::model::{EstadoComandoSync, EstadoTurno, Vinculacion};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::bandeja::BandejaComandos;
use crate::canal::CanalCifrado;
use crate::copia_base::CopiaBaseSync;
use crate::ejecutor::{listar_conflictos, EjecutorComandos};
use crate::estado::{AvisoSync, EstadoSyncSnapshot, ModoTransporte, PoliticaConflicto};
use crate::protocolo::{
    EntradaRevocado, EstadoAcuse, ListaRevocadosFirmada, MensajeProtocolo, OrdenCierreRemoto,
    VentanaGraciaLicencia,
};
use crate::qr::{IdentidadSync, QrVinculacion};

/// Ventana de gracia offline para secundarias ya vinculadas (`LIC-17`, 7 días).
pub const GRACIA_OFFLINE_SECUNDARIA_MS: i64 = 7 * 24 * 60 * 60 * 1_000;

/// Claves de persistencia en `config_kv` (dentro de `SQLCipher`, esquema `v1`).
pub const CLAVE_IDENTIDAD_SEMILLA_HEX: &str = "sync_identidad_semilla_hex";
const CLAVE_TOKENS_QR_JSON: &str = "sync_tokens_qr_json";
const CLAVE_SECRETOS_VINC_JSON: &str = "sync_secretos_vinc_json";
const CLAVE_EMPAREJAMIENTO_SEC_JSON: &str = "sync_emparejamiento_sec_json";
const CLAVE_VERSION_REVOCADOS: &str = "sync_version_revocados";
const CLAVE_ORDENES_CIERRE_JSON: &str = "sync_ordenes_cierre_json";
const CLAVE_REVOCACIONES_ENTREGADAS_JSON: &str = "sync_revocaciones_entregadas_json";
const CLAVE_TRANSPORTE_PREF: &str = "sync_transporte_preferido";
const CLAVE_POLITICA_CONFLICTO: &str = "sync_politica_conflicto";
const CLAVE_RELAY_URL: &str = "sync_relay_url";
const CLAVE_RELAY_SALA: &str = "sync_relay_sala";
const CLAVE_ULTIMO_SYNC_MS: &str = "sync_ultimo_en_ms";
const CLAVE_ULTIMO_MENSAJE: &str = "sync_ultimo_mensaje";
const CLAVE_GRACIA_HASTA_MS: &str = "sync_gracia_licencia_hasta_ms";
const CLAVE_NOMBRES_VINC_JSON: &str = "vinculacion_nombres_json";
const CLAVE_REVOCADO_LOCAL_MS: &str = "dispositivo_acceso_revocado_en_ms";
const CLAVE_LOCAL_ASIGNADO_ID: &str = "dispositivo_local_asignado_id";

/// Token QR efímero activo almacenado en el Principal (`SYN-05`).
#[derive(Clone, Serialize, Deserialize)]
struct TokenQrActivo {
    local_id: String,
    token_hex: String,
    expira_en_ms: i64,
}

/// Estado de emparejamiento guardado por la Secundaria tras escanear QR (`SYN-05`).
#[derive(Clone, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct EmparejamientoSecundaria {
    /// Identificador del dispositivo Principal.
    #[zeroize(skip)]
    pub principal_device_id: String,
    /// Clave pública `Ed25519` fijada del Principal (64 hex).
    #[zeroize(skip)]
    pub principal_pub_hex: String,
    /// Local asignado a esta secundaria.
    #[zeroize(skip)]
    pub local_id: String,
    /// Secreto compartido (64 hex: primero token QR, luego secreto persistente).
    pub secreto_hex: String,
    /// Endpoints `ip:puerto` conocidos del Principal.
    #[zeroize(skip)]
    pub endpoints: Vec<String>,
    /// Campo heredado; no se persiste al emparejar en VXP-M.
    #[zeroize(skip)]
    pub relay_url: Option<String>,
    /// Campo heredado; no se persiste al emparejar en VXP-M.
    #[zeroize(skip)]
    pub relay_sala: Option<String>,
    /// `true` si ya se recibió la copia inicial (`SYN-10`).
    #[zeroize(skip)]
    pub copia_inicial_recibida: bool,
    /// Nombre visible del empleado en esta caja.
    #[zeroize(skip)]
    pub nombre_empleado: Option<String>,
}

/// Resumen devuelto tras completar un ciclo de sincronización (`SYN-07..11`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ResultadoCicloSync {
    /// Comandos enviados por la secundaria y aplicados en el Principal.
    pub enviados_aplicados: u64,
    /// Comandos ya existentes (descartados por idempotencia).
    pub enviados_duplicados: u64,
    /// Comandos que generaron conflicto mutable (`SYN-13`).
    pub conflictos_detectados: u64,
    /// Comandos rechazados por permiso, firma o local (`SYN-14`).
    pub enviados_rechazados: u64,
    /// Deltas del Principal aplicados en la secundaria.
    pub recibidos_aplicados: u64,
    /// `true` si se descargó y aplicó [`CopiaBaseSync`] (`SYN-10`).
    pub copia_base_aplicada: bool,
    /// `true` si se recibió `CierreRemoto` o el dispositivo figuraba revocado (`SYN-11`).
    pub cierre_remoto_aplicado: bool,
    /// Dispositivo remoto autenticado en esta sesión.
    pub peer_dispositivo_id: String,
    /// Local sincronizado.
    pub local_id: String,
    /// Instante de finalización UTC (ms).
    pub finalizado_en_ms: i64,
}

/// Obtiene o genera y persiste la identidad `Ed25519` de sync dentro de `SQLCipher`.
pub fn obtener_o_crear_identidad(bd: &BaseDatos) -> AppResult<IdentidadSync> {
    if let Some(hex) = bd.config().obtener(CLAVE_IDENTIDAD_SEMILLA_HEX)? {
        if let Ok(id) = IdentidadSync::desde_hex(&hex) {
            return Ok(id);
        }
    }
    let nueva = IdentidadSync::generar()?;
    bd.config().establecer(
        CLAVE_IDENTIDAD_SEMILLA_HEX,
        &nueva.semilla_hex_para_almacen_cifrado(),
    )?;
    Ok(nueva)
}

/// Registra un token QR efímero activo en el Principal, purgando los expirados (`SYN-05`).
pub fn registrar_token_qr_activo(
    bd: &BaseDatos,
    qr: &QrVinculacion,
    ahora: Instante,
) -> AppResult<()> {
    let mut tokens = leer_tokens_qr(bd)?;
    tokens.retain(|t| t.expira_en_ms > ahora.epoch_ms());
    tokens.push(TokenQrActivo {
        local_id: qr.local_id.clone(),
        token_hex: qr.token_efimero_hex.clone(),
        expira_en_ms: qr.expira_en_ms,
    });
    guardar_tokens_qr(bd, &tokens)
}

/// Guarda el emparejamiento en la Secundaria tras verificar un [`QrVinculacion`].
pub fn guardar_emparejamiento_desde_qr(
    bd: &BaseDatos,
    qr: &QrVinculacion,
    nombre_empleado: Option<&str>,
    ahora: Instante,
) -> AppResult<EmparejamientoSecundaria> {
    let mut token = qr.verificar(ahora)?;
    let secreto_hex = Hex::codificar(&token);
    token.zeroize();
    let emp = EmparejamientoSecundaria {
        principal_device_id: qr.principal_device_id.clone(),
        principal_pub_hex: qr.principal_pub_hex.clone(),
        local_id: qr.local_id.clone(),
        secreto_hex,
        endpoints: qr.endpoints.clone(),
        relay_url: None,
        relay_sala: None,
        copia_inicial_recibida: false,
        nombre_empleado: nombre_empleado
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned),
    };
    guardar_emparejamiento(bd, &emp)?;
    Ok(emp)
}

/// Lee el emparejamiento guardado por la Secundaria, si existe.
pub fn obtener_emparejamiento(bd: &BaseDatos) -> AppResult<Option<EmparejamientoSecundaria>> {
    let Some(raw) = bd.config().obtener(CLAVE_EMPAREJAMIENTO_SEC_JSON)? else {
        return Ok(None);
    };
    serde_json::from_str(&raw)
        .map(Some)
        .map_err(|_| VXPMError::BaseDatosError)
}

/// Persiste el secreto compartido para una secundaria ya vinculada manualmente.
pub fn guardar_secreto_vinculacion(
    bd: &BaseDatos,
    dispositivo_id: &str,
    secreto: &[u8; 32],
) -> AppResult<()> {
    let mut mapa = leer_secretos_vinc(bd)?;
    mapa.insert(dispositivo_id.to_owned(), Hex::codificar(secreto));
    guardar_secretos_vinc(bd, &mapa)
}

/// Programa una orden `CierreRemoto` que se entregará al próximo contacto de la secundaria (`SYN-11`).
pub fn programar_cierre_remoto(
    bd: &BaseDatos,
    dispositivo_id: &str,
    motivo: &str,
    revocar_acceso: bool,
) -> AppResult<()> {
    let mut mapa = leer_ordenes_cierre(bd)?;
    mapa.insert(
        dispositivo_id.to_owned(),
        (motivo.trim().to_owned(), revocar_acceso),
    );
    let json = serde_json::to_string(&mapa).map_err(|_| VXPMError::BaseDatosError)?;
    bd.config().establecer(CLAVE_ORDENES_CIERRE_JSON, &json)?;
    if revocar_acceso {
        incrementar_version_revocados(bd)?;
    }
    Ok(())
}

/// Emite la lista firmada actual de dispositivos revocados desde `vinculacion` (`SEC-11`).
pub fn emitir_lista_revocados(
    bd: &BaseDatos,
    identidad: &IdentidadSync,
    ahora: Instante,
) -> AppResult<ListaRevocadosFirmada> {
    let version = leer_version_revocados(bd)?;
    let revocados = bd
        .sync()
        .listar_todas_vinculaciones(false)?
        .into_iter()
        .filter_map(|v| {
            v.revocada_en().map(|inst| EntradaRevocado {
                dispositivo_id: v.dispositivo_id().as_str().to_owned(),
                revocado_en_ms: inst.epoch_ms(),
                motivo: "Revocado por el dispositivo principal".to_owned(),
            })
        })
        .collect();
    ListaRevocadosFirmada::emitir(identidad, version, ahora, revocados)
}

/// Configura transporte preferido y política de conflictos.
/// Los campos relay se aceptan solo para leer datos heredados; relay no está habilitado.
pub fn guardar_config_sync(
    bd: &BaseDatos,
    transporte: ModoTransporte,
    politica: PoliticaConflicto,
    relay_url: Option<&str>,
    relay_sala: Option<&str>,
) -> AppResult<()> {
    if relay_url.is_some_and(|v| !v.trim().is_empty())
        || relay_sala.is_some_and(|v| !v.trim().is_empty())
    {
        return Err(crate::canal::relay_no_habilitado());
    }
    let t = match transporte {
        ModoTransporte::Hotspot => "hotspot",
        ModoTransporte::WifiMdns => "wifi_mdns",
        ModoTransporte::RelayE2ee => return Err(crate::canal::relay_no_habilitado()),
    };
    let p = match politica {
        PoliticaConflicto::PrincipalDecide => "principal_decide",
        PoliticaConflicto::LastWriteWins => "lww",
    };
    bd.config().establecer(CLAVE_TRANSPORTE_PREF, t)?;
    bd.config().establecer(CLAVE_POLITICA_CONFLICTO, p)?;
    // No se persisten endpoints ni salas relay en VXP-M; las claves heredadas
    // se retiran al guardar una configuración LAN/hotspot válida.
    bd.config().eliminar(CLAVE_RELAY_URL)?;
    bd.config().eliminar(CLAVE_RELAY_SALA)?;
    Ok(())
}

/// API heredada de salas relay. VXP-M no genera credenciales relay.
pub fn obtener_o_crear_sala_relay(_bd: &BaseDatos) -> AppResult<String> {
    Err(crate::canal::relay_no_habilitado())
}

/// Lee la política de conflictos configurada (`PrincipalDecide` por defecto, `SYN-13`).
pub fn leer_politica_conflicto(bd: &BaseDatos) -> AppResult<PoliticaConflicto> {
    let val = bd.config().obtener(CLAVE_POLITICA_CONFLICTO)?;
    Ok(match val.as_deref() {
        Some("lww") => PoliticaConflicto::LastWriteWins,
        _ => PoliticaConflicto::PrincipalDecide,
    })
}

/// Lee el transporte preferido (`WifiMdns` por defecto).
pub fn leer_transporte_preferido(bd: &BaseDatos) -> AppResult<ModoTransporte> {
    let val = bd.config().obtener(CLAVE_TRANSPORTE_PREF)?;
    Ok(match val.as_deref() {
        Some("hotspot") => ModoTransporte::Hotspot,
        Some("relay_e2ee") => ModoTransporte::RelayE2ee,
        _ => ModoTransporte::WifiMdns,
    })
}

/// Verifica si una secundaria vinculada sigue dentro de su ventana de gracia offline (`LIC-17`).
pub fn gracia_licencia_vigente(bd: &BaseDatos, ahora: Instante) -> AppResult<bool> {
    let Some(raw) = bd.config().obtener(CLAVE_GRACIA_HASTA_MS)? else {
        return Ok(true);
    };
    let hasta = raw.parse::<i64>().unwrap_or(0);
    Ok(ahora.epoch_ms() <= hasta)
}

/// Construye la instantánea visible para cabecera y pantalla `MOD-14` (`SYN-12`).
pub fn construir_estado_snapshot(
    bd: &BaseDatos,
    local_filtro: Option<&LocalId>,
    servidor_activo: bool,
    direccion_servidor: Option<String>,
    ultimo_error: Option<String>,
) -> AppResult<EstadoSyncSnapshot> {
    let identidad = obtener_o_crear_identidad(bd)?;
    let mut operaciones = BandejaComandos::nueva(bd).contar(local_filtro)?;
    let conflictos = listar_conflictos(bd, true)?;
    operaciones.conflictos_pendientes = match local_filtro {
        Some(loc) => u64::try_from(
            conflictos
                .iter()
                .filter(|c| c.local_id == loc.as_str())
                .count(),
        )
        .unwrap_or(u64::MAX),
        None => u64::try_from(conflictos.len()).unwrap_or(u64::MAX),
    };

    let mut turnos_pend = 0_u64;
    let locales_a_revisar = match local_filtro {
        Some(loc) => vec![loc.clone()],
        None => bd
            .locales()
            .listar()?
            .into_iter()
            .map(|l| l.id().clone())
            .collect(),
    };
    for loc in locales_a_revisar {
        let count = bd
            .turnos()
            .listar(&loc)?
            .into_iter()
            .filter(|t| t.estado() == EstadoTurno::PendienteConfirmacionCierre)
            .count();
        turnos_pend = turnos_pend.saturating_add(u64::try_from(count).unwrap_or(0));
    }
    operaciones.turnos_por_confirmar = turnos_pend;

    let revocado = bd.config().obtener(CLAVE_REVOCADO_LOCAL_MS)?.is_some();
    let ultimo_sync_en_ms = bd
        .config()
        .obtener(CLAVE_ULTIMO_SYNC_MS)?
        .and_then(|s| s.parse::<i64>().ok());
    let ultimo_mensaje = ultimo_error.or(bd.config().obtener(CLAVE_ULTIMO_MENSAJE)?);
    let emp = obtener_emparejamiento(bd)?;

    let aviso = if revocado {
        AvisoSync::Revocado
    } else if ultimo_mensaje
        .as_deref()
        .is_some_and(|m| m.starts_with("Error:"))
    {
        AvisoSync::Error
    } else if operaciones.conflictos_pendientes > 0 {
        AvisoSync::ConConflictos
    } else if servidor_activo {
        AvisoSync::EsperandoPares
    } else if ultimo_sync_en_ms.is_some() && operaciones.pendientes == 0 {
        AvisoSync::AlDia
    } else {
        AvisoSync::SinConexion
    };

    Ok(EstadoSyncSnapshot {
        aviso,
        operaciones,
        transporte_preferido: leer_transporte_preferido(bd)?,
        politica_conflicto: leer_politica_conflicto(bd)?,
        servidor_activo,
        direccion_servidor,
        direccion_remota: emp.as_ref().and_then(|e| e.endpoints.first().cloned()),
        relay_url: None,
        relay_sala: None,
        clave_publica_local_hex: identidad.clave_publica_hex(),
        ultimo_sync_en_ms,
        ultimo_mensaje,
        emparejado: emp.is_some(),
    })
}

/// Atiende una conexión entrante en el **Principal** sobre cualquier stream `Read + Write` (`SYN-06..11`).
#[allow(clippy::too_many_lines)]
pub fn atender_sesion_principal<S: Read + Write>(
    bd: &BaseDatos,
    stream: S,
    principal_device_id: &str,
    estado_licencia_principal: &str,
    ahora: Instante,
) -> AppResult<ResultadoCicloSync> {
    let identidad = obtener_o_crear_identidad(bd)?;
    let mut fue_qr = false;
    let mut token_usado_hex: Option<String> = None;

    let mut canal = CanalCifrado::handshake_servidor(
        stream,
        &identidad,
        principal_device_id,
        |disp_id, local_id, _pub_hex| {
            let mut candidatos = Vec::new();
            let secretos = leer_secretos_vinc(bd)?;
            if let Some(hex) = secretos.get(disp_id) {
                if let Ok(sec) = Hex::decodificar_fijo::<32>(hex) {
                    candidatos.push(sec);
                }
            }
            let tokens = leer_tokens_qr(bd)?;
            for t in tokens {
                if t.local_id == local_id && t.expira_en_ms >= ahora.epoch_ms() {
                    if let Ok(sec) = Hex::decodificar_fijo::<32>(&t.token_hex) {
                        if candidatos.is_empty() {
                            fue_qr = true;
                            token_usado_hex = Some(t.token_hex);
                        }
                        candidatos.push(sec);
                    }
                }
            }
            if candidatos.is_empty() {
                return Err(VXPMError::SyncHandshakeFallido);
            }
            Ok(candidatos)
        },
    )?;

    let peer = canal.peer().clone();
    let disp_id = DispositivoId::parsear(peer.dispositivo_id.clone())?;
    let lista_revocados = emitir_lista_revocados(bd, &identidad, ahora)?;

    // Verificar si el dispositivo fue revocado o tiene una orden `CierreRemoto` pendiente (`SYN-11`).
    let mut ordenes = leer_ordenes_cierre(bd)?;
    let vinc_existente = bd.sync().obtener_vinculacion_por_dispositivo(&disp_id)?;
    let esta_revocada = vinc_existente
        .as_ref()
        .is_some_and(|v| v.revocada_en().is_some());

    if let Some((motivo, revocar)) = ordenes.remove(&peer.dispositivo_id) {
        let orden = OrdenCierreRemoto::emitir(
            &identidad,
            &peer.dispositivo_id,
            &motivo,
            revocar || esta_revocada,
            ahora,
        )?;
        let _ = canal.recibir_json::<MensajeProtocolo>();
        canal.enviar_json(&MensajeProtocolo::CierreRemoto {
            orden,
            lista_revocados,
        })?;
        canal.cerrar();
        let json = serde_json::to_string(&ordenes).map_err(|_| VXPMError::BaseDatosError)?;
        bd.config().establecer(CLAVE_ORDENES_CIERRE_JSON, &json)?;
        if revocar || esta_revocada {
            marcar_rev_entregada(bd, &peer.dispositivo_id, ahora)?;
        }
        return Ok(ResultadoCicloSync {
            cierre_remoto_aplicado: true,
            peer_dispositivo_id: peer.dispositivo_id,
            local_id: peer.local_id,
            finalizado_en_ms: ahora.epoch_ms(),
            ..ResultadoCicloSync::default()
        });
    }
    if esta_revocada {
        let orden = OrdenCierreRemoto::emitir(
            &identidad,
            &peer.dispositivo_id,
            "Acceso revocado por el dispositivo principal.",
            true,
            ahora,
        )?;
        let _ = canal.recibir_json::<MensajeProtocolo>();
        canal.enviar_json(&MensajeProtocolo::CierreRemoto {
            orden,
            lista_revocados,
        })?;
        canal.cerrar();
        marcar_rev_entregada(bd, &peer.dispositivo_id, ahora)?;
        return Ok(ResultadoCicloSync {
            cierre_remoto_aplicado: true,
            peer_dispositivo_id: peer.dispositivo_id,
            local_id: peer.local_id,
            finalizado_en_ms: ahora.epoch_ms(),
            ..ResultadoCicloSync::default()
        });
    }

    // Registrar o validar vinculación + secreto persistente si entró por QR efímero (`SYN-05`).
    let mut secreto_nuevo_hex: Option<String> = None;
    let (local_asignado, secreto_vinc) = if let Some(vinc) = vinc_existente {
        if !vinc
            .clave_publica_hex()
            .eq_ignore_ascii_case(&peer.clave_publica_hex)
        {
            return Err(VXPMError::SyncHandshakeFallido);
        }
        let sec = leer_secretos_vinc(bd)?
            .get(&peer.dispositivo_id)
            .and_then(|h| Hex::decodificar_fijo::<32>(h).ok())
            .ok_or(VXPMError::SyncHandshakeFallido)?;
        (vinc.local_id().clone(), sec)
    } else {
        let local_id = LocalId::parsear(peer.local_id.clone())?;
        let nueva_vinc = Vinculacion::nueva(
            EntidadId::nuevo(),
            Rol::Secundaria,
            local_id.clone(),
            disp_id,
            &peer.clave_publica_hex,
            ahora,
        )?;
        bd.sync().guardar_vinculacion(&nueva_vinc)?;
        if let Some(ref nombre) = peer.nombre_empleado {
            guardar_nombre_vinculacion(bd, &peer.dispositivo_id, nombre)?;
        }
        let mut sec = [0_u8; 32];
        llenar_aleatorio(&mut sec)?;
        guardar_secreto_vinculacion(bd, &peer.dispositivo_id, &sec)?;
        secreto_nuevo_hex = Some(Hex::codificar(&sec));
        if fue_qr {
            if let Some(ref usado) = token_usado_hex {
                consumir_token_qr(bd, usado, ahora)?;
            }
        }
        (local_id, sec)
    };

    let req: MensajeProtocolo = canal.recibir_json()?;
    let MensajeProtocolo::SolicitudSync {
        solicitar_copia_base,
        huellas_conocidas,
        comandos_cliente,
        ..
    } = req
    else {
        return Err(VXPMError::SyncFrameInvalido);
    };

    let politica = leer_politica_conflicto(bd)?;
    let ejecutor = EjecutorComandos::nuevo(bd, politica);
    let mut acuses = Vec::with_capacity(comandos_cliente.len());
    let mut res = ResultadoCicloSync {
        peer_dispositivo_id: peer.dispositivo_id.clone(),
        local_id: local_asignado.as_str().to_owned(),
        finalizado_en_ms: ahora.epoch_ms(),
        ..ResultadoCicloSync::default()
    };

    for sobre in &comandos_cliente {
        let acuse = ejecutor.aplicar_sobre(
            sobre,
            Rol::Secundaria,
            Some(&local_asignado),
            Some(&peer.clave_publica_hex),
            ahora,
        )?;
        match acuse.estado {
            EstadoAcuse::Aplicado => {
                res.enviados_aplicados = res.enviados_aplicados.saturating_add(1);
            }
            EstadoAcuse::Duplicado => {
                res.enviados_duplicados = res.enviados_duplicados.saturating_add(1);
            }
            EstadoAcuse::Conflicto { .. } => {
                res.conflictos_detectados = res.conflictos_detectados.saturating_add(1);
            }
            EstadoAcuse::Rechazado { .. } => {
                res.enviados_rechazados = res.enviados_rechazados.saturating_add(1);
            }
        }
        acuses.push(acuse);
    }

    let local_cambio = local_asignado.as_str() != peer.local_id;
    let requiere_copia = solicitar_copia_base || local_cambio;
    let copia_base = if requiere_copia {
        res.copia_base_aplicada = true;
        Some(CopiaBaseSync::generar_para_local(
            bd,
            &local_asignado,
            &identidad,
            &secreto_vinc,
            ahora,
        )?)
    } else {
        None
    };

    let comandos_principal = if requiere_copia {
        Vec::new()
    } else {
        BandejaComandos::nueva(bd).listar_deltas_para_secundaria(
            &local_asignado,
            &peer.dispositivo_id,
            &huellas_conocidas,
        )?
    };

    let valida_hasta_ms = ahora
        .epoch_ms()
        .saturating_add(GRACIA_OFFLINE_SECUNDARIA_MS);
    canal.enviar_json(&MensajeProtocolo::RespuestaSync {
        secreto_vinculacion_hex: secreto_nuevo_hex,
        local_asignado_id: local_asignado.as_str().to_owned(),
        copia_base,
        acuses,
        comandos_principal,
        lista_revocados,
        gracia_licencia: VentanaGraciaLicencia {
            valida_hasta_ms,
            estado_principal: estado_licencia_principal.to_owned(),
        },
        servidor_en_ms: ahora.epoch_ms(),
    })?;

    if let Ok(MensajeProtocolo::FinSync { huellas_aplicadas }) = canal.recibir_json() {
        res.recibidos_aplicados = u64::try_from(huellas_aplicadas.len()).unwrap_or(0);
    }
    canal.cerrar();

    let _ = bd
        .config()
        .establecer(CLAVE_ULTIMO_SYNC_MS, &ahora.epoch_ms().to_string());
    let _ = bd.config().eliminar(CLAVE_ULTIMO_MENSAJE);
    Ok(res)
}

/// Ejecuta un ciclo completo desde la **Secundaria** sobre cualquier stream `Read + Write` (`SYN-06..11`).
#[allow(clippy::too_many_lines)]
pub fn ejecutar_sesion_secundaria<S: Read + Write>(
    bd: &BaseDatos,
    stream: S,
    dispositivo_id: &str,
    forzar_copia_base: bool,
    ahora: Instante,
) -> AppResult<ResultadoCicloSync> {
    let mut emp = obtener_emparejamiento(bd)?.ok_or(VXPMError::SyncHandshakeFallido)?;
    let identidad = obtener_o_crear_identidad(bd)?;
    let prin_pub_bytes = Hex::decodificar_fijo::<32>(&emp.principal_pub_hex)
        .map_err(|_| VXPMError::SyncHandshakeFallido)?;
    let prin_pub = ClavePublicaEd25519::desde_bytes(prin_pub_bytes)?;
    let mut secreto_actual = Hex::decodificar_fijo::<32>(&emp.secreto_hex)
        .map_err(|_| VXPMError::SyncHandshakeFallido)?;

    let mut canal = CanalCifrado::handshake_cliente(
        stream,
        &identidad,
        dispositivo_id,
        &emp.local_id,
        emp.nombre_empleado.as_deref(),
        &prin_pub,
        &secreto_actual,
    )?;

    let local_id = LocalId::parsear(emp.local_id.clone())?;
    let bandeja = BandejaComandos::nueva(bd);
    let salientes = bandeja.listar_salientes(&local_id)?;
    let mut comandos_cliente = Vec::with_capacity(salientes.len());
    for (cmd, sobre) in salientes {
        if cmd.estado() == EstadoComandoSync::Pendiente {
            let _ = bandeja.actualizar_por_huella(
                cmd.huella().as_str(),
                EstadoComandoSync::Enviado,
                true,
            );
        }
        comandos_cliente.push(sobre);
    }
    let huellas_conocidas = bandeja.listar_huellas_aplicadas(&local_id)?;
    let solicitar_copia_base = forzar_copia_base || !emp.copia_inicial_recibida;

    canal.enviar_json(&MensajeProtocolo::SolicitudSync {
        solicitar_copia_base,
        huellas_conocidas,
        comandos_cliente,
        version_revocados: leer_version_revocados(bd)?,
    })?;

    let resp: MensajeProtocolo = canal.recibir_json()?;
    match resp {
        MensajeProtocolo::CierreRemoto {
            orden,
            lista_revocados,
        } => {
            orden.verificar(&emp.principal_pub_hex)?;
            lista_revocados.verificar(&emp.principal_pub_hex)?;
            if orden.dispositivo_id != dispositivo_id {
                return Err(VXPMError::SyncHandshakeFallido);
            }
            if orden.revocar_acceso || lista_revocados.contiene(dispositivo_id) {
                bd.config()
                    .establecer(CLAVE_REVOCADO_LOCAL_MS, &ahora.epoch_ms().to_string())?;
                let _ = bd.config().eliminar(CLAVE_EMPAREJAMIENTO_SEC_JSON);
            }
            bd.config().establecer(
                CLAVE_VERSION_REVOCADOS,
                &lista_revocados.version.to_string(),
            )?;
            let msg_cierre = format!("Cierre remoto: {}", orden.motivo);
            bd.config().establecer(CLAVE_ULTIMO_MENSAJE, &msg_cierre)?;
            secreto_actual.zeroize();
            canal.cerrar();
            Ok(ResultadoCicloSync {
                cierre_remoto_aplicado: true,
                peer_dispositivo_id: emp.principal_device_id.clone(),
                local_id: emp.local_id.clone(),
                finalizado_en_ms: ahora.epoch_ms(),
                ..ResultadoCicloSync::default()
            })
        }
        MensajeProtocolo::RespuestaSync {
            secreto_vinculacion_hex,
            local_asignado_id,
            copia_base,
            acuses,
            comandos_principal,
            lista_revocados,
            gracia_licencia,
            ..
        } => {
            lista_revocados.verificar(&emp.principal_pub_hex)?;
            if lista_revocados.contiene(dispositivo_id) {
                bd.config()
                    .establecer(CLAVE_REVOCADO_LOCAL_MS, &ahora.epoch_ms().to_string())?;
                let _ = bd.config().eliminar(CLAVE_EMPAREJAMIENTO_SEC_JSON);
                secreto_actual.zeroize();
                canal.cerrar();
                return Ok(ResultadoCicloSync {
                    cierre_remoto_aplicado: true,
                    peer_dispositivo_id: emp.principal_device_id.clone(),
                    local_id: emp.local_id.clone(),
                    finalizado_en_ms: ahora.epoch_ms(),
                    ..ResultadoCicloSync::default()
                });
            }
            bd.config().establecer(
                CLAVE_VERSION_REVOCADOS,
                &lista_revocados.version.to_string(),
            )?;
            bd.config().establecer(
                CLAVE_GRACIA_HASTA_MS,
                &gracia_licencia.valida_hasta_ms.to_string(),
            )?;

            if let Some(nuevo_hex) = secreto_vinculacion_hex {
                let nuevo_sec = Hex::decodificar_fijo::<32>(&nuevo_hex)
                    .map_err(|_| VXPMError::SyncHandshakeFallido)?;
                secreto_actual = nuevo_sec;
                emp.secreto_hex = nuevo_hex;
            }
            let local_efectivo = LocalId::parsear(local_asignado_id.clone())?;
            emp.local_id.clone_from(&local_asignado_id);
            bd.config()
                .establecer(CLAVE_LOCAL_ASIGNADO_ID, &local_asignado_id)?;

            let mut res = ResultadoCicloSync {
                peer_dispositivo_id: emp.principal_device_id.clone(),
                local_id: local_asignado_id,
                finalizado_en_ms: ahora.epoch_ms(),
                ..ResultadoCicloSync::default()
            };

            for acuse in acuses {
                match acuse.estado {
                    EstadoAcuse::Aplicado => {
                        let _ = bandeja.actualizar_por_huella(
                            &acuse.huella,
                            EstadoComandoSync::Aplicado,
                            false,
                        );
                        res.enviados_aplicados = res.enviados_aplicados.saturating_add(1);
                    }
                    EstadoAcuse::Duplicado => {
                        let _ = bandeja.actualizar_por_huella(
                            &acuse.huella,
                            EstadoComandoSync::Aplicado,
                            false,
                        );
                        res.enviados_duplicados = res.enviados_duplicados.saturating_add(1);
                    }
                    EstadoAcuse::Conflicto { .. } => {
                        let _ = bandeja.actualizar_por_huella(
                            &acuse.huella,
                            EstadoComandoSync::Rechazado,
                            false,
                        );
                        res.conflictos_detectados = res.conflictos_detectados.saturating_add(1);
                    }
                    EstadoAcuse::Rechazado { .. } => {
                        let _ = bandeja.actualizar_por_huella(
                            &acuse.huella,
                            EstadoComandoSync::Rechazado,
                            false,
                        );
                        res.enviados_rechazados = res.enviados_rechazados.saturating_add(1);
                    }
                }
            }

            if let Some(copia) = copia_base {
                let contenido = copia.abrir_y_verificar(
                    &local_efectivo,
                    &emp.principal_pub_hex,
                    &secreto_actual,
                )?;
                let _ = CopiaBaseSync::aplicar_en_bd(bd, &contenido)?;
                emp.copia_inicial_recibida = true;
                res.copia_base_aplicada = true;
            }

            let ejecutor = EjecutorComandos::nuevo(bd, PoliticaConflicto::LastWriteWins);
            let mut huellas_aplicadas = Vec::new();
            for sobre in &comandos_principal {
                let acuse = ejecutor.aplicar_sobre(
                    sobre,
                    Rol::Principal,
                    Some(&local_efectivo),
                    None,
                    ahora,
                )?;
                if matches!(acuse.estado, EstadoAcuse::Aplicado | EstadoAcuse::Duplicado) {
                    if acuse.estado == EstadoAcuse::Aplicado {
                        res.recibidos_aplicados = res.recibidos_aplicados.saturating_add(1);
                    }
                    huellas_aplicadas.push(acuse.huella);
                }
            }

            guardar_emparejamiento(bd, &emp)?;
            let _ = canal.enviar_json(&MensajeProtocolo::FinSync { huellas_aplicadas });
            canal.cerrar();
            secreto_actual.zeroize();

            let _ = bd
                .config()
                .establecer(CLAVE_ULTIMO_SYNC_MS, &ahora.epoch_ms().to_string());
            let _ = bd.config().eliminar(CLAVE_ULTIMO_MENSAJE);
            Ok(res)
        }
        _ => Err(VXPMError::SyncFrameInvalido),
    }
}

/// Registra un mensaje de último error (prefijado con `Error: `) para `AvisoSync::Error`.
pub fn registrar_error_sync(bd: &BaseDatos, mensaje: &str) {
    let _ = bd
        .config()
        .establecer(CLAVE_ULTIMO_MENSAJE, &format!("Error: {mensaje}"));
}

fn guardar_emparejamiento(bd: &BaseDatos, emp: &EmparejamientoSecundaria) -> AppResult<()> {
    let json = serde_json::to_string(emp).map_err(|_| VXPMError::BaseDatosError)?;
    bd.config().establecer(CLAVE_EMPAREJAMIENTO_SEC_JSON, &json)
}

fn leer_tokens_qr(bd: &BaseDatos) -> AppResult<Vec<TokenQrActivo>> {
    Ok(bd
        .config()
        .obtener(CLAVE_TOKENS_QR_JSON)?
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default())
}

fn guardar_tokens_qr(bd: &BaseDatos, tokens: &[TokenQrActivo]) -> AppResult<()> {
    let json = serde_json::to_string(tokens).map_err(|_| VXPMError::BaseDatosError)?;
    bd.config().establecer(CLAVE_TOKENS_QR_JSON, &json)
}

fn consumir_token_qr(bd: &BaseDatos, usado_hex: &str, ahora: Instante) -> AppResult<()> {
    let mut tokens = leer_tokens_qr(bd)?;
    tokens.retain(|t| t.token_hex != usado_hex && t.expira_en_ms > ahora.epoch_ms());
    guardar_tokens_qr(bd, &tokens)
}

fn leer_secretos_vinc(bd: &BaseDatos) -> AppResult<BTreeMap<String, String>> {
    Ok(bd
        .config()
        .obtener(CLAVE_SECRETOS_VINC_JSON)?
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default())
}

fn guardar_secretos_vinc(bd: &BaseDatos, mapa: &BTreeMap<String, String>) -> AppResult<()> {
    let json = serde_json::to_string(mapa).map_err(|_| VXPMError::BaseDatosError)?;
    bd.config().establecer(CLAVE_SECRETOS_VINC_JSON, &json)
}

fn leer_ordenes_cierre(bd: &BaseDatos) -> AppResult<BTreeMap<String, (String, bool)>> {
    Ok(bd
        .config()
        .obtener(CLAVE_ORDENES_CIERRE_JSON)?
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default())
}

/// Devuelve el mapa `dispositivo_id -> epoch_ms` de órdenes `CierreRemoto` entregadas (`SEC-11`).
pub fn leer_revocaciones_entregadas(bd: &BaseDatos) -> AppResult<BTreeMap<String, i64>> {
    Ok(bd
        .config()
        .obtener(CLAVE_REVOCACIONES_ENTREGADAS_JSON)?
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default())
}

fn marcar_rev_entregada(bd: &BaseDatos, dispositivo_id: &str, ahora: Instante) -> AppResult<()> {
    let mut mapa = leer_revocaciones_entregadas(bd)?;
    mapa.insert(dispositivo_id.to_owned(), ahora.epoch_ms());
    let json = serde_json::to_string(&mapa).map_err(|_| VXPMError::BaseDatosError)?;
    bd.config()
        .establecer(CLAVE_REVOCACIONES_ENTREGADAS_JSON, &json)
}

fn leer_version_revocados(bd: &BaseDatos) -> AppResult<u64> {
    Ok(bd
        .config()
        .obtener(CLAVE_VERSION_REVOCADOS)?
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(1))
}

fn incrementar_version_revocados(bd: &BaseDatos) -> AppResult<u64> {
    let nueva = leer_version_revocados(bd)?.saturating_add(1);
    bd.config()
        .establecer(CLAVE_VERSION_REVOCADOS, &nueva.to_string())?;
    Ok(nueva)
}

fn guardar_nombre_vinculacion(bd: &BaseDatos, vinc_id: &str, nombre: &str) -> AppResult<()> {
    let mut mapa: BTreeMap<String, String> = bd
        .config()
        .obtener(CLAVE_NOMBRES_VINC_JSON)?
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    mapa.insert(vinc_id.to_owned(), nombre.trim().to_owned());
    let json = serde_json::to_string(&mapa).map_err(|_| VXPMError::BaseDatosError)?;
    bd.config().establecer(CLAVE_NOMBRES_VINC_JSON, &json)
}
