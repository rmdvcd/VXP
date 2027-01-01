// SYN-07, SYN-08, SYN-10, SYN-11, SYN-13, SYN-14, SEC-11, USR-08
//! Mensajes del protocolo de sincronización, sobres firmados y lista de revocados.

use serde::{Deserialize, Serialize};
use vxpm_core::{AppResult, Hex, Instante, LocalId, OperacionId, VXPMError};
use vxpm_crypto::{
    huella_comando, ClavePublicaEd25519, FirmaEd25519, Signer, LONGITUD_CLAVE_ED25519,
    LONGITUD_FIRMA_ED25519,
};
use vxpm_domain::model::{
    ClienteFijo, ConteoCaja, Insumo, MovimientoCaja, MovimientoStock, Producto, ResumenTurno,
    Servicio, Turno, Venta,
};

use crate::copia_base::CopiaBaseSync;
use crate::qr::IdentidadSync;

/// Versión del protocolo de sincronización sobre `CanalCifrado`.
pub const VERSION_PROTOCOLO_SYNC: u16 = 1;

/// Dominio de firma `Ed25519` para sobres de comando (`SYN-07`).
const DOMINIO_FIRMA_COMANDO: &[u8] = b"VXPM-SYNC-CMD-V1";

/// Dominio de firma `Ed25519` para lista de revocados (`SEC-11`).
const DOMINIO_FIRMA_REVOCADOS: &[u8] = b"VXPM-SYNC-REV-V1";

/// Dominio de firma `Ed25519` para orden `CierreRemoto` (`SYN-11`).
const DOMINIO_FIRMA_CIERRE: &[u8] = b"VXPM-SYNC-CLOSE-V1";

/// Comandos de dominio replicados entre Principal y Secundaria (`SYN-07`, `SYN-08`).
///
/// Las operaciones contables (`RegistrarVenta`, `RegistrarMovimientoStock`, `RegistrarMovimientoCaja`)
/// son *append-only* con `operacion_id` único (`SYN-13`, `DB-02`, `DB-06`).
/// Las entidades mutables (`UpsertProducto`, `UpsertInsumo`, `UpsertServicio`, `UpsertCliente`)
/// incluyen `base_hash_hex` y `modificado_en_ms` para detección de conflictos (`SYN-13`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TipoComandoPayload {
    /// Alta de venta contable y sus movimientos de stock asociados (`append-only`).
    RegistrarVenta {
        /// Venta inmutable con `operacion_id` único.
        venta: Venta,
        /// Movimientos de stock descontados en la misma operación.
        movimientos_stock: Vec<MovimientoStock>,
    },
    /// Movimiento de inventario individual (`entrada`, `merma`, `ajuste`, etc.).
    RegistrarMovimientoStock {
        /// Movimiento con `operacion_id` único.
        movimiento: MovimientoStock,
        /// Si es `true`, actualiza también la existencia del producto en `producto`.
        es_producto: bool,
    },
    /// Apertura de turno (permitida offline en Secundaria, `USR-08`).
    AbrirTurno {
        /// Turno recién abierto.
        turno: Turno,
    },
    /// Solicitud de cierre offline desde Secundaria (`USR-08`).
    SolicitarCierreTurno {
        /// Identificador del turno.
        turno_id: String,
        /// Instante de solicitud UTC (ms).
        solicitado_en_ms: i64,
        /// Usuario/caja que solicita el cierre.
        solicitado_por: String,
        /// Resumen calculado por la caja.
        resumen: ResumenTurno,
        /// Conteo de billetes y monedas.
        conteo: ConteoCaja,
    },
    /// Confirmación definitiva de cierre emitida exclusivamente por el Principal (`USR-08`).
    ConfirmarCierreTurno {
        /// Identificador del turno confirmado.
        turno_id: String,
        /// Instante definitivo de cierre UTC (ms).
        cerrado_en_ms: i64,
        /// Responsable en el Principal.
        confirmado_por: String,
    },
    /// Movimiento de caja (`entrada`/`salida`, `append-only`).
    RegistrarMovimientoCaja {
        /// Movimiento con `operacion_id` único.
        movimiento: MovimientoCaja,
    },
    /// Creación o edición de producto (mutable, `SYN-13`).
    UpsertProducto {
        /// Producto completo propuesto.
        producto: Producto,
        /// Hash `SHA-256` del producto previo conocido por el emisor (`None` si es alta).
        base_hash_hex: Option<String>,
    },
    /// Creación o edición de insumo (mutable, `SYN-13`).
    UpsertInsumo {
        /// Insumo completo propuesto.
        insumo: Insumo,
        /// Hash previo conocido.
        base_hash_hex: Option<String>,
    },
    /// Creación o edición de servicio (mutable, `SYN-13`).
    UpsertServicio {
        /// Servicio completo propuesto.
        servicio: Servicio,
        /// Hash previo conocido.
        base_hash_hex: Option<String>,
    },
    /// Creación o edición de cliente fijo (mutable, `SYN-13`).
    UpsertCliente {
        /// Cliente completo propuesto.
        cliente: ClienteFijo,
        /// Hash previo conocido.
        base_hash_hex: Option<String>,
    },
}

impl TipoComandoPayload {
    /// Nombre corto del tipo de comando para UI y auditoría.
    #[must_use]
    pub const fn etiqueta_tipo(&self) -> &'static str {
        match self {
            Self::RegistrarVenta { .. } => "venta",
            Self::RegistrarMovimientoStock { .. } => "movimiento_stock",
            Self::AbrirTurno { .. } => "abrir_turno",
            Self::SolicitarCierreTurno { .. } => "solicitar_cierre_turno",
            Self::ConfirmarCierreTurno { .. } => "confirmar_cierre_turno",
            Self::RegistrarMovimientoCaja { .. } => "movimiento_caja",
            Self::UpsertProducto { .. } => "producto",
            Self::UpsertInsumo { .. } => "insumo",
            Self::UpsertServicio { .. } => "servicio",
            Self::UpsertCliente { .. } => "cliente",
        }
    }

    /// Devuelve `true` si el comando está reservado únicamente al dispositivo Principal.
    #[must_use]
    pub const fn solo_principal(&self) -> bool {
        matches!(self, Self::ConfirmarCierreTurno { .. })
    }
}

/// Sobre serializable guardado en `sync_comando.payload` y enviado por `CanalCifrado` (`SYN-07`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SobreComando {
    /// Versión del formato del sobre (`1`).
    pub v: u16,
    /// Identificador único de operación (idempotencia `SYN-07`).
    pub operacion_id: String,
    /// Local al que pertenece el comando (`SYN-14`).
    pub local_id: String,
    /// Dispositivo emisor del comando.
    pub origen_dispositivo_id: String,
    /// Clave pública `Ed25519` del emisor (64 hex).
    pub emisor_pub_hex: String,
    /// Instante de creación UTC (ms) (base para desempate `LWW`, `SYN-13`).
    pub creado_en_ms: i64,
    /// Carga útil de dominio.
    pub payload: TipoComandoPayload,
    /// Firma `Ed25519` sobre el contenido canónico (128 hex).
    pub firma_hex: String,
}

#[derive(Serialize)]
struct SobreSinFirma<'a> {
    v: u16,
    operacion_id: &'a str,
    local_id: &'a str,
    origen_dispositivo_id: &'a str,
    emisor_pub_hex: &'a str,
    creado_en_ms: i64,
    payload: &'a TipoComandoPayload,
}

impl SobreComando {
    /// Crea y firma un nuevo sobre con la identidad local.
    pub fn crear_y_firmar(
        identidad: &IdentidadSync,
        operacion_id: &OperacionId,
        local_id: &LocalId,
        origen_dispositivo_id: &str,
        creado_en: Instante,
        payload: TipoComandoPayload,
    ) -> AppResult<Self> {
        let emisor_pub_hex = identidad.clave_publica_hex();
        let creado_en_ms = creado_en.epoch_ms();
        let sin_firma = SobreSinFirma {
            v: VERSION_PROTOCOLO_SYNC,
            operacion_id: operacion_id.as_str(),
            local_id: local_id.as_str(),
            origen_dispositivo_id,
            emisor_pub_hex: &emisor_pub_hex,
            creado_en_ms,
            payload: &payload,
        };
        let bytes = bytes_firma_sobre(&sin_firma)?;
        let firma = identidad.firmar(&bytes);
        Ok(Self {
            v: VERSION_PROTOCOLO_SYNC,
            operacion_id: operacion_id.as_str().to_owned(),
            local_id: local_id.as_str().to_owned(),
            origen_dispositivo_id: origen_dispositivo_id.to_owned(),
            emisor_pub_hex,
            creado_en_ms,
            payload,
            firma_hex: Hex::codificar(firma.como_bytes()),
        })
    }

    /// Calcula la huella `SHA-256` canónica (64 hex) usada en `sync_comando.huella` (`SYN-07`).
    pub fn calcular_huella_hex(&self) -> AppResult<String> {
        let sin_firma = SobreSinFirma {
            v: self.v,
            operacion_id: &self.operacion_id,
            local_id: &self.local_id,
            origen_dispositivo_id: &self.origen_dispositivo_id,
            emisor_pub_hex: &self.emisor_pub_hex,
            creado_en_ms: self.creado_en_ms,
            payload: &self.payload,
        };
        let payload_bytes =
            serde_json::to_vec(&sin_firma).map_err(|_| VXPMError::SyncComandoInvalido {
                detalle: "serialización de sobre".to_owned(),
            })?;
        let hash = huella_comando(&payload_bytes);
        Ok(hash.a_hex())
    }

    /// Verifica la firma `Ed25519` del sobre contra la clave embebida y opcionalmente esperada.
    pub fn verificar_firma(&self, clave_esperada_hex: Option<&str>) -> AppResult<()> {
        if self.v != VERSION_PROTOCOLO_SYNC {
            return Err(VXPMError::SyncComandoInvalido {
                detalle: "versión no soportada".to_owned(),
            });
        }
        if let Some(esp) = clave_esperada_hex {
            if !esp.eq_ignore_ascii_case(&self.emisor_pub_hex) {
                return Err(VXPMError::CriptoFirmaInvalida);
            }
        }
        let pub_bytes = Hex::decodificar_fijo::<LONGITUD_CLAVE_ED25519>(&self.emisor_pub_hex)
            .map_err(|_| VXPMError::CriptoFirmaInvalida)?;
        let pub_k = ClavePublicaEd25519::desde_bytes(pub_bytes)?;
        let firma_bytes = Hex::decodificar_fijo::<LONGITUD_FIRMA_ED25519>(&self.firma_hex)
            .map_err(|_| VXPMError::CriptoFirmaInvalida)?;
        let sin_firma = SobreSinFirma {
            v: self.v,
            operacion_id: &self.operacion_id,
            local_id: &self.local_id,
            origen_dispositivo_id: &self.origen_dispositivo_id,
            emisor_pub_hex: &self.emisor_pub_hex,
            creado_en_ms: self.creado_en_ms,
            payload: &self.payload,
        };
        let bytes = bytes_firma_sobre(&sin_firma)?;
        Signer::verify(&pub_k, &bytes, &FirmaEd25519::desde_bytes(firma_bytes))
    }

    /// Serializa el sobre completo en JSON.
    pub fn a_json(&self) -> AppResult<String> {
        serde_json::to_string(self).map_err(|_| VXPMError::SyncComandoInvalido {
            detalle: "json".to_owned(),
        })
    }

    /// Deserializa un sobre desde `sync_comando.payload`.
    pub fn desde_json(raw: &str) -> AppResult<Self> {
        serde_json::from_str(raw).map_err(|_| VXPMError::SyncComandoInvalido {
            detalle: "json inválido".to_owned(),
        })
    }
}

/// Entrada individual de la lista firmada de revocados (`SEC-11`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntradaRevocado {
    /// Identificador del dispositivo revocado.
    pub dispositivo_id: String,
    /// Instante de revocación UTC (ms).
    pub revocado_en_ms: i64,
    /// Motivo breve legible.
    pub motivo: String,
}

/// Lista de dispositivos revocados firmada por el Principal y propagada al sincronizar (`SEC-11`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListaRevocadosFirmada {
    /// Versión incremental monótona.
    pub version: u64,
    /// Instante de emisión UTC (ms).
    pub emitido_en_ms: i64,
    /// Clave pública del Principal firmante (64 hex).
    pub principal_pub_hex: String,
    /// Dispositivos revocados.
    pub revocados: Vec<EntradaRevocado>,
    /// Firma `Ed25519` (128 hex).
    pub firma_hex: String,
}

#[derive(Serialize)]
struct RevocadosSinFirma<'a> {
    version: u64,
    emitido_en_ms: i64,
    principal_pub_hex: &'a str,
    revocados: &'a [EntradaRevocado],
}

impl ListaRevocadosFirmada {
    /// Construye y firma una lista de revocados con la identidad del Principal.
    pub fn emitir(
        identidad: &IdentidadSync,
        version: u64,
        ahora: Instante,
        mut revocados: Vec<EntradaRevocado>,
    ) -> AppResult<Self> {
        revocados.sort_by(|a, b| a.dispositivo_id.cmp(&b.dispositivo_id));
        let principal_pub_hex = identidad.clave_publica_hex();
        let emitido_en_ms = ahora.epoch_ms();
        let cuerpo = RevocadosSinFirma {
            version,
            emitido_en_ms,
            principal_pub_hex: &principal_pub_hex,
            revocados: &revocados,
        };
        let bytes = bytes_con_dominio(DOMINIO_FIRMA_REVOCADOS, &cuerpo)?;
        let firma = identidad.firmar(&bytes);
        Ok(Self {
            version,
            emitido_en_ms,
            principal_pub_hex,
            revocados,
            firma_hex: Hex::codificar(firma.como_bytes()),
        })
    }

    /// Verifica la firma `Ed25519` contra la clave pública fijada del Principal.
    pub fn verificar(&self, principal_pub_esperada_hex: &str) -> AppResult<()> {
        if !self
            .principal_pub_hex
            .eq_ignore_ascii_case(principal_pub_esperada_hex)
        {
            return Err(VXPMError::CriptoFirmaInvalida);
        }
        let pub_b = Hex::decodificar_fijo::<LONGITUD_CLAVE_ED25519>(&self.principal_pub_hex)?;
        let pub_k = ClavePublicaEd25519::desde_bytes(pub_b)?;
        let sig_b = Hex::decodificar_fijo::<LONGITUD_FIRMA_ED25519>(&self.firma_hex)?;
        let cuerpo = RevocadosSinFirma {
            version: self.version,
            emitido_en_ms: self.emitido_en_ms,
            principal_pub_hex: &self.principal_pub_hex,
            revocados: &self.revocados,
        };
        let bytes = bytes_con_dominio(DOMINIO_FIRMA_REVOCADOS, &cuerpo)?;
        Signer::verify(&pub_k, &bytes, &FirmaEd25519::desde_bytes(sig_b))
    }

    /// Indica si `dispositivo_id` aparece en la lista.
    #[must_use]
    pub fn contiene(&self, dispositivo_id: &str) -> bool {
        self.revocados
            .iter()
            .any(|e| e.dispositivo_id == dispositivo_id)
    }
}

/// Orden firmada `CierreRemoto` enviada por el Principal al revocar o forzar cierre (`SYN-11`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrdenCierreRemoto {
    /// Dispositivo destino.
    pub dispositivo_id: String,
    /// Motivo legible en español (Cuba).
    pub motivo: String,
    /// Instante de emisión UTC (ms).
    pub emitido_en_ms: i64,
    /// Si es `true`, marca el dispositivo como revocado y borra secreto de sesión local.
    pub revocar_acceso: bool,
    /// Clave pública del Principal (64 hex).
    pub principal_pub_hex: String,
    /// Firma `Ed25519` (128 hex).
    pub firma_hex: String,
}

#[derive(Serialize)]
struct CierreSinFirma<'a> {
    dispositivo_id: &'a str,
    motivo: &'a str,
    emitido_en_ms: i64,
    revocar_acceso: bool,
    principal_pub_hex: &'a str,
}

impl OrdenCierreRemoto {
    /// Emite y firma una orden `CierreRemoto` (`SYN-11`).
    pub fn emitir(
        identidad: &IdentidadSync,
        dispositivo_id: &str,
        motivo: &str,
        revocar_acceso: bool,
        ahora: Instante,
    ) -> AppResult<Self> {
        let principal_pub_hex = identidad.clave_publica_hex();
        let emitido_en_ms = ahora.epoch_ms();
        let cuerpo = CierreSinFirma {
            dispositivo_id,
            motivo,
            emitido_en_ms,
            revocar_acceso,
            principal_pub_hex: &principal_pub_hex,
        };
        let bytes = bytes_con_dominio(DOMINIO_FIRMA_CIERRE, &cuerpo)?;
        let firma = identidad.firmar(&bytes);
        Ok(Self {
            dispositivo_id: dispositivo_id.to_owned(),
            motivo: motivo.to_owned(),
            emitido_en_ms,
            revocar_acceso,
            principal_pub_hex,
            firma_hex: Hex::codificar(firma.como_bytes()),
        })
    }

    /// Verifica la firma contra la clave pública fijada del Principal.
    pub fn verificar(&self, principal_pub_esperada_hex: &str) -> AppResult<()> {
        if !self
            .principal_pub_hex
            .eq_ignore_ascii_case(principal_pub_esperada_hex)
        {
            return Err(VXPMError::CriptoFirmaInvalida);
        }
        let pub_b = Hex::decodificar_fijo::<LONGITUD_CLAVE_ED25519>(&self.principal_pub_hex)?;
        let pub_k = ClavePublicaEd25519::desde_bytes(pub_b)?;
        let sig_b = Hex::decodificar_fijo::<LONGITUD_FIRMA_ED25519>(&self.firma_hex)?;
        let cuerpo = CierreSinFirma {
            dispositivo_id: &self.dispositivo_id,
            motivo: &self.motivo,
            emitido_en_ms: self.emitido_en_ms,
            revocar_acceso: self.revocar_acceso,
            principal_pub_hex: &self.principal_pub_hex,
        };
        let bytes = bytes_con_dominio(DOMINIO_FIRMA_CIERRE, &cuerpo)?;
        Signer::verify(&pub_k, &bytes, &FirmaEd25519::desde_bytes(sig_b))
    }
}

/// Resultado individual por comando en un lote `AcuseLote` (`SYN-07`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EstadoAcuse {
    /// Aplicado por primera vez en el receptor.
    Aplicado,
    /// Ya existía con la misma huella/`operacion_id` (descartado idempotentemente).
    Duplicado,
    /// Registrado como conflicto mutable para decisión del Principal (`SYN-13`).
    Conflicto {
        /// Identificador del conflicto registrado.
        conflicto_id: String,
    },
    /// Rechazado por regla de negocio, permiso o local no asignado (`SYN-14`).
    Rechazado {
        /// Código de error estable (`MVX-...`).
        codigo: String,
        /// Motivo legible.
        motivo: String,
    },
}

/// Acuse de un comando específico identificado por su huella `SHA-256`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcuseComando {
    /// Huella `SHA-256` del comando (64 hex).
    pub huella: String,
    /// Estado resultante.
    pub estado: EstadoAcuse,
}

/// Información de gracia de licencia del Principal (`LIC-17`, `USR-09`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VentanaGraciaLicencia {
    /// Instante hasta el cual la secundaria vinculada puede operar offline (ms).
    pub valida_hasta_ms: i64,
    /// Etiqueta del estado de licencia del Principal (`prueba`, `activa`, etc.).
    pub estado_principal: String,
}

/// Mensajes de aplicación intercambiados sobre [`crate::canal::CanalCifrado`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MensajeProtocolo {
    /// Secundaria solicita emparejamiento / copia inicial y/o envío de comandos.
    SolicitudSync {
        /// Si es `true`, solicita [`CopiaBaseSync`] del local asignado (`SYN-10`).
        solicitar_copia_base: bool,
        /// Huellas ya aplicadas por la secundaria para evitar reenvío de deltas.
        huellas_conocidas: Vec<String>,
        /// Comandos pendientes emitidos por la secundaria (`SYN-08`, `SYN-15`).
        comandos_cliente: Vec<SobreComando>,
        /// Versión de lista de revocados conocida por la secundaria.
        version_revocados: u64,
    },
    /// Respuesta del Principal con secreto persistente (si fue primer QR), copia, acuses y deltas.
    RespuestaSync {
        /// Secreto persistente de vinculación (64 hex) entregado solo en primer emparejamiento.
        secreto_vinculacion_hex: Option<String>,
        /// Local actualmente asignado a la secundaria (permite reflejar reasignación).
        local_asignado_id: String,
        /// Copia inicial cifrada y firmada si fue solicitada (`SYN-10`).
        copia_base: Option<CopiaBaseSync>,
        /// Acuses individuales para cada comando en `comandos_cliente`.
        acuses: Vec<AcuseComando>,
        /// Comandos del Principal del mismo `local_id` pendientes para la secundaria.
        comandos_principal: Vec<SobreComando>,
        /// Lista firmada de dispositivos revocados (`SEC-11`).
        lista_revocados: ListaRevocadosFirmada,
        /// Ventana de gracia offline cubierta por la licencia del Principal (`LIC-17`).
        gracia_licencia: VentanaGraciaLicencia,
        /// Instante del Principal UTC (ms).
        servidor_en_ms: i64,
    },
    /// Orden firmada de cierre remoto / revocación (`SYN-11`, `SEC-11`).
    CierreRemoto {
        /// Orden firmada por el Principal.
        orden: OrdenCierreRemoto,
        /// Lista de revocados actualizada.
        lista_revocados: ListaRevocadosFirmada,
    },
    /// Confirmación final de recepción de deltas y cierre ordenado.
    FinSync {
        /// Huellas de `comandos_principal` aplicadas correctamente por la secundaria.
        huellas_aplicadas: Vec<String>,
    },
}

fn bytes_firma_sobre(sin_firma: &SobreSinFirma<'_>) -> AppResult<Vec<u8>> {
    bytes_con_dominio(DOMINIO_FIRMA_COMANDO, sin_firma)
}

fn bytes_con_dominio<T: Serialize>(dominio: &[u8], valor: &T) -> AppResult<Vec<u8>> {
    let json = serde_json::to_vec(valor).map_err(|_| VXPMError::SyncComandoInvalido {
        detalle: "serialización".to_owned(),
    })?;
    let mut out = Vec::with_capacity(dominio.len() + 1 + json.len());
    out.extend_from_slice(dominio);
    out.push(0x00);
    out.extend_from_slice(&json);
    Ok(out)
}
