// LIC-06, LIC-15, RUST-05, TST-04
//! Codec `GL` de `VXPM`: `CodigoLicencia`, `LicenciaCorta`, `SolicitudCifrada`,
//! `SubToken`, `ListaRevocaciones` y extracción tolerante desde texto pegado, QR o enlace.
//!
//! Todos los artefactos firmados portan su firma `Ed25519` de 64 bytes separada del payload;
//! este módulo **nunca** genera firmas (`LIC-02`, `REG-07`).

use vxpm_core::{AppResult, Instante, LocalId, VXPMError};
use vxpm_crypto::{Aead, ClaveAead, FirmaEd25519, NonceAead, LONGITUD_NONCE_AEAD};
use vxpm_domain::model::TipoLicencia;
use serde::{Deserialize, Serialize};

use crate::aad::{
    construir_aad_licencia, construir_aad_revocaciones, construir_aad_solicitud,
    construir_aad_subtoken, CamposAadLicencia, VERSION_PROTOCOLO_LICENCIA,
};
use crate::base::{codificar_b32, codificar_b64u, decodificar_b32, decodificar_b64u};
use crate::dispositivo::DeviceId;

/// Prefijo del formato completo de licencia (`GL1.<payload_b64u>.<firma_b64u>`).
pub const PREFIJO_CODIGO_LICENCIA: &str = "GL1";
/// Prefijo del formato compacto legible (`GLS1-XXXX-XXXX-...`).
pub const PREFIJO_LICENCIA_CORTA: &str = "GLS1";
/// Prefijo de solicitud cifrada de activación (`GLR1.<sobre_b64u>`).
pub const PREFIJO_SOLICITUD_CIFRADA: &str = "GLR1";
/// Prefijo de `SubToken` para dispositivo secundario (`GLT1.<payload_b64u>.<firma_b64u>`).
pub const PREFIJO_SUBTOKEN: &str = "GLT1";
/// Prefijo de lista firmada de revocaciones (`GLV1.<payload_b64u>.<firma_b64u>`).
pub const PREFIJO_REVOCACIONES: &str = "GLV1";

/// Cuerpo de una licencia emitida por el generador externo (`LIC-04`, `LIC-05`, `LIC-06`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PayloadLicencia {
    /// Versión del protocolo (`1`).
    pub version: u16,
    /// Identificador único de la licencia.
    pub lic_id: String,
    /// Identificador del emisor en `TrustDirectory`.
    pub emisor_id: String,
    /// Tipo cerrado (`MENSUAL`, `TRIMESTRAL`, `ANUAL`, `PERPETUA`).
    pub tipo: TipoLicencia,
    /// Dispositivo principal autorizado (`DeviceId`, 64 hex).
    pub device_id: DeviceId,
    /// Instante UTC de emisión.
    pub emitida_en: Instante,
    /// Instante UTC de vencimiento (`None` solo en `Perpetua`).
    pub vence_en: Option<Instante>,
    /// Etiqueta del titular o negocio.
    pub titular: String,
    /// Licencia previa sustituida si proviene de transferencia (`LIC-14`).
    pub reemplaza_lic_id: Option<String>,
}

impl PayloadLicencia {
    /// Valida coherencia estructural (independiente de firma y fecha actual).
    pub fn validar_estructura(&self) -> AppResult<()> {
        if self.version != VERSION_PROTOCOLO_LICENCIA {
            return Err(VXPMError::LicenciaFormatoInvalido);
        }
        if self.lic_id.trim().is_empty() || self.lic_id.len() > 64 {
            return Err(VXPMError::LicenciaFormatoInvalido);
        }
        if self.emisor_id.trim().is_empty() || self.emisor_id.len() > 64 {
            return Err(VXPMError::LicenciaFormatoInvalido);
        }
        if self.titular.len() > 160 {
            return Err(VXPMError::LicenciaFormatoInvalido);
        }
        if let Some(prev) = &self.reemplaza_lic_id {
            if prev.trim().is_empty() || prev.len() > 64 {
                return Err(VXPMError::LicenciaFormatoInvalido);
            }
        }
        match (self.tipo, self.vence_en) {
            (TipoLicencia::Perpetua, None) => Ok(()),
            (TipoLicencia::Perpetua, Some(_)) | (_, None) => {
                Err(VXPMError::LicenciaFormatoInvalido)
            }
            (_, Some(vence)) if vence <= self.emitida_en => {
                Err(VXPMError::LicenciaFormatoInvalido)
            }
            (_, Some(_)) => Ok(()),
        }
    }

    /// Calcula el AAD/mensaje canónico exacto que cubre la firma `Ed25519` (`LIC-05`).
    pub fn aad_canonico(&self) -> AppResult<Vec<u8>> {
        self.validar_estructura()?;
        construir_aad_licencia(&CamposAadLicencia {
            version: self.version,
            lic_id: &self.lic_id,
            emisor_id: &self.emisor_id,
            tipo: self.tipo,
            device_id: self.device_id.as_str(),
            emitida_en: self.emitida_en,
            vence_en: self.vence_en,
            titular: &self.titular,
            reemplaza_lic_id: self.reemplaza_lic_id.as_deref(),
        })
    }
}

/// Licencia completa firmada en formato `GL1.<payload_b64u>.<firma_b64u>` (`LIC-06`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodigoLicencia {
    /// Carga útil de la licencia.
    pub payload: PayloadLicencia,
    /// Firma `Ed25519` (64 bytes) emitida por el generador externo.
    pub firma: FirmaEd25519,
}

impl CodigoLicencia {
    /// Serializa a cadena `GL1.<payload_b64u>.<firma_b64u>`.
    pub fn codificar(&self) -> AppResult<String> {
        self.payload.validar_estructura()?;
        let json = serde_json::to_vec(&self.payload)
            .map_err(|_| VXPMError::LicenciaFormatoInvalido)?;
        Ok(format!(
            "{PREFIJO_CODIGO_LICENCIA}.{}.{}",
            codificar_b64u(&json),
            codificar_b64u(self.firma.como_bytes())
        ))
    }

    /// Parsea una cadena `GL1.<payload_b64u>.<firma_b64u>` sin verificar la firma aún.
    pub fn decodificar(codigo: &str) -> AppResult<Self> {
        let partes: Vec<&str> = codigo.trim().split('.').collect();
        if partes.len() != 3 || partes[0] != PREFIJO_CODIGO_LICENCIA {
            return Err(VXPMError::LicenciaFormatoInvalido);
        }
        let payload_bytes = decodificar_b64u(partes[1])?;
        let firma_bytes = decodificar_b64u(partes[2])?;
        let firma = FirmaEd25519::desde_slice(&firma_bytes)
            .map_err(|_| VXPMError::LicenciaFormatoInvalido)?;
        let payload: PayloadLicencia = serde_json::from_slice(&payload_bytes)
            .map_err(|_| VXPMError::LicenciaFormatoInvalido)?;
        payload.validar_estructura()?;
        Ok(Self { payload, firma })
    }
}

/// Representación compacta en grupos de 4 caracteres `Base32` (`GLS1-XXXX-XXXX-...`) (`LIC-06`).
///
/// Facilita dictado o transcripción manual en SMS cuando no hay QR ni enlace disponible.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LicenciaCorta {
    codigo_completo: CodigoLicencia,
}

impl LicenciaCorta {
    /// Envuelve un [`CodigoLicencia`] validado para exportarlo en formato corto `GLS1`.
    pub fn desde_codigo(codigo: CodigoLicencia) -> AppResult<Self> {
        codigo.payload.validar_estructura()?;
        Ok(Self {
            codigo_completo: codigo,
        })
    }

    /// Devuelve el [`CodigoLicencia`] subyacente.
    #[must_use]
    pub fn como_codigo(&self) -> &CodigoLicencia {
        &self.codigo_completo
    }

    /// Consume y devuelve el [`CodigoLicencia`] subyacente.
    #[must_use]
    pub fn en_codigo(self) -> CodigoLicencia {
        self.codigo_completo
    }

    /// Codifica en bloques de 4 caracteres `Base32` con prefijo `GLS1-`.
    pub fn codificar(&self) -> AppResult<String> {
        let gl1_payload = serde_json::to_vec(&self.codigo_completo.payload)
            .map_err(|_| VXPMError::LicenciaFormatoInvalido)?;
        let len_u16 = u16::try_from(gl1_payload.len())
            .map_err(|_| VXPMError::LicenciaFormatoInvalido)?;
        let mut crudo = Vec::with_capacity(2 + gl1_payload.len() + 64);
        crudo.extend_from_slice(&len_u16.to_be_bytes());
        crudo.extend_from_slice(&gl1_payload);
        crudo.extend_from_slice(self.codigo_completo.firma.como_bytes());

        let b32 = codificar_b32(&crudo);
        let mut salida =
            String::with_capacity(PREFIJO_LICENCIA_CORTA.len() + b32.len() + b32.len() / 4 + 2);
        salida.push_str(PREFIJO_LICENCIA_CORTA);
        for bloque in b32.as_bytes().chunks(4) {
            salida.push('-');
            let texto =
                std::str::from_utf8(bloque).map_err(|_| VXPMError::LicenciaFormatoInvalido)?;
            salida.push_str(texto);
        }
        Ok(salida)
    }

    /// Decodifica una cadena `GLS1-...` (insensible a mayúsculas, tolera espacios/guiones).
    pub fn decodificar(entrada: &str) -> AppResult<Self> {
        let limpia: String = entrada
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
            .to_ascii_uppercase();
        let cuerpo = limpia
            .strip_prefix("GLS1-")
            .or_else(|| limpia.strip_prefix("GLS1"))
            .ok_or(VXPMError::LicenciaFormatoInvalido)?;
        let crudo = decodificar_b32(cuerpo)?;
        if crudo.len() < 2 + 64 {
            return Err(VXPMError::LicenciaFormatoInvalido);
        }
        let len_payload = usize::from(u16::from_be_bytes([crudo[0], crudo[1]]));
        if crudo.len() != 2 + len_payload + 64 {
            return Err(VXPMError::LicenciaFormatoInvalido);
        }
        let payload: PayloadLicencia = serde_json::from_slice(&crudo[2..2 + len_payload])
            .map_err(|_| VXPMError::LicenciaFormatoInvalido)?;
        payload.validar_estructura()?;
        let firma = FirmaEd25519::desde_slice(&crudo[2 + len_payload..])
            .map_err(|_| VXPMError::LicenciaFormatoInvalido)?;
        Ok(Self {
            codigo_completo: CodigoLicencia { payload, firma },
        })
    }
}

/// Datos en claro de una solicitud de licencia generada por la app cliente (`LIC-06`, `LIC-08`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatosSolicitudLicencia {
    /// Nombre del negocio solicitante.
    pub nombre_negocio: String,
    /// Nombre del titular.
    pub titular: String,
    /// Teléfono o nota de contacto opcional.
    pub contacto: Option<String>,
    /// Identificador de licencia anterior si solicita transferencia (`LIC-14`).
    pub licencia_anterior_id: Option<String>,
}

/// Sobre cifrado con `XChaCha20-Poly1305` y AAD canónico (`GLR1.<b64u>`) (`LIC-06`, `LIC-07`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SolicitudCifrada {
    /// Versión del protocolo (`1`).
    pub version: u16,
    /// Identificador único de la solicitud (evita repetición).
    pub solicitud_id: String,
    /// Dispositivo solicitante.
    pub device_id: DeviceId,
    /// Instante UTC de creación (validado contra la ventana de frescura, `LIC-07`).
    pub creada_en: Instante,
    /// Tipo de licencia deseado.
    pub tipo_solicitado: TipoLicencia,
    /// *Nonce* de 24 bytes codificado en `Base64url`.
    pub nonce_b64u: String,
    /// Carga cifrada `ciphertext || tag` en `Base64url`.
    pub cifrado_b64u: String,
}

impl SolicitudCifrada {
    /// Cifra `datos` con `clave` y `nonce`, autenticando los metadatos en el AAD canónico.
    pub fn sellar(
        solicitud_id: &str,
        device_id: DeviceId,
        creada_en: Instante,
        tipo_solicitado: TipoLicencia,
        datos: &DatosSolicitudLicencia,
        clave: &ClaveAead,
        nonce: &NonceAead,
    ) -> AppResult<Self> {
        if solicitud_id.trim().is_empty() || solicitud_id.len() > 64 {
            return Err(VXPMError::LicenciaFormatoInvalido);
        }
        let aad = construir_aad_solicitud(
            VERSION_PROTOCOLO_LICENCIA,
            solicitud_id,
            device_id.as_str(),
            creada_en,
            tipo_solicitado,
        )?;
        let plano = serde_json::to_vec(datos).map_err(|_| VXPMError::CriptoCifrado)?;
        let cifrado = Aead::seal(clave, nonce, &plano, &aad)?;
        Ok(Self {
            version: VERSION_PROTOCOLO_LICENCIA,
            solicitud_id: solicitud_id.to_owned(),
            device_id,
            creada_en,
            tipo_solicitado,
            nonce_b64u: codificar_b64u(nonce.como_bytes()),
            cifrado_b64u: codificar_b64u(&cifrado),
        })
    }

    /// Verifica AAD + etiqueta `Poly1305` y descifra los datos de la solicitud.
    pub fn abrir(&self, clave: &ClaveAead) -> AppResult<DatosSolicitudLicencia> {
        if self.version != VERSION_PROTOCOLO_LICENCIA {
            return Err(VXPMError::LicenciaFormatoInvalido);
        }
        let nonce_bytes = decodificar_b64u(&self.nonce_b64u)?;
        if nonce_bytes.len() != LONGITUD_NONCE_AEAD {
            return Err(VXPMError::LicenciaFormatoInvalido);
        }
        let nonce = NonceAead::desde_slice(&nonce_bytes)?;
        let cifrado = decodificar_b64u(&self.cifrado_b64u)?;
        let aad = construir_aad_solicitud(
            self.version,
            &self.solicitud_id,
            self.device_id.as_str(),
            self.creada_en,
            self.tipo_solicitado,
        )?;
        let plano = Aead::open(clave, &nonce, &cifrado, &aad)?;
        serde_json::from_slice(&plano).map_err(|_| VXPMError::LicenciaFormatoInvalido)
    }

    /// Serializa a cadena `GLR1.<b64u>`.
    pub fn codificar(&self) -> AppResult<String> {
        let json = serde_json::to_vec(self).map_err(|_| VXPMError::LicenciaFormatoInvalido)?;
        Ok(format!(
            "{PREFIJO_SOLICITUD_CIFRADA}.{}",
            codificar_b64u(&json)
        ))
    }

    /// Decodifica una cadena `GLR1.<b64u>`.
    pub fn decodificar(entrada: &str) -> AppResult<Self> {
        let partes: Vec<&str> = entrada.trim().split('.').collect();
        if partes.len() != 2 || partes[0] != PREFIJO_SOLICITUD_CIFRADA {
            return Err(VXPMError::LicenciaFormatoInvalido);
        }
        let bytes = decodificar_b64u(partes[1])?;
        let solicitud: Self =
            serde_json::from_slice(&bytes).map_err(|_| VXPMError::LicenciaFormatoInvalido)?;
        if solicitud.version != VERSION_PROTOCOLO_LICENCIA {
            return Err(VXPMError::LicenciaFormatoInvalido);
        }
        Ok(solicitud)
    }
}

/// Cuerpo de un `SubToken` de permiso limitado para dispositivo secundario (`LIC-09`, `LIC-17`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PayloadSubToken {
    /// Versión del protocolo (`1`).
    pub version: u16,
    /// Identificador único del `SubToken`.
    pub token_id: String,
    /// Identificador de la licencia del principal que cubre esta secundaria (`LIC-17`).
    pub principal_lic_id: String,
    /// Dispositivo principal emisor del vínculo.
    pub principal_device_id: DeviceId,
    /// Dispositivo secundario autorizado.
    pub secundaria_device_id: DeviceId,
    /// Local asignado a la secundaria (`LOC-05`, `USR-06`).
    pub local_id: LocalId,
    /// Instante UTC de emisión.
    pub emitido_en: Instante,
    /// Instante UTC de vencimiento.
    pub vence_en: Instante,
    /// Módulos concedidos. Se aceptan aliases legacy, pero la verificación los
    /// normaliza a `administration`, `management`, `sales` o `monitoring`.
    pub permisos: Vec<String>,
}

impl PayloadSubToken {
    /// Valida estructura y devuelve el mensaje canónico firmado (`LIC-05`, `LIC-09`).
    pub fn aad_canonico(&self) -> AppResult<Vec<u8>> {
        if self.version != VERSION_PROTOCOLO_LICENCIA
            || self.token_id.trim().is_empty()
            || self.principal_lic_id.trim().is_empty()
            || self.vence_en <= self.emitido_en
        {
            return Err(VXPMError::SubTokenInvalido);
        }
        construir_aad_subtoken(
            self.version,
            &self.token_id,
            &self.principal_lic_id,
            self.principal_device_id.as_str(),
            self.secundaria_device_id.as_str(),
            self.local_id.as_str(),
            self.emitido_en,
            self.vence_en,
            &self.permisos,
        )
    }
}

/// `SubToken` firmado en formato `GLT1.<payload_b64u>.<firma_b64u>` (`LIC-06`, `LIC-09`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubToken {
    /// Carga útil del permiso.
    pub payload: PayloadSubToken,
    /// Firma `Ed25519` de 64 bytes del principal.
    pub firma: FirmaEd25519,
}

impl SubToken {
    /// Codifica en formato `GLT1.<payload_b64u>.<firma_b64u>`.
    pub fn codificar(&self) -> AppResult<String> {
        let _ = self.payload.aad_canonico()?;
        let json =
            serde_json::to_vec(&self.payload).map_err(|_| VXPMError::SubTokenInvalido)?;
        Ok(format!(
            "{PREFIJO_SUBTOKEN}.{}.{}",
            codificar_b64u(&json),
            codificar_b64u(self.firma.como_bytes())
        ))
    }

    /// Decodifica una cadena `GLT1.<payload_b64u>.<firma_b64u>`.
    pub fn decodificar(entrada: &str) -> AppResult<Self> {
        let partes: Vec<&str> = entrada.trim().split('.').collect();
        if partes.len() != 3 || partes[0] != PREFIJO_SUBTOKEN {
            return Err(VXPMError::SubTokenInvalido);
        }
        let payload_bytes =
            decodificar_b64u(partes[1]).map_err(|_| VXPMError::SubTokenInvalido)?;
        let firma_bytes =
            decodificar_b64u(partes[2]).map_err(|_| VXPMError::SubTokenInvalido)?;
        let firma = FirmaEd25519::desde_slice(&firma_bytes)
            .map_err(|_| VXPMError::SubTokenInvalido)?;
        let payload: PayloadSubToken =
            serde_json::from_slice(&payload_bytes).map_err(|_| VXPMError::SubTokenInvalido)?;
        let _ = payload.aad_canonico()?;
        Ok(Self { payload, firma })
    }
}

/// Cuerpo de una lista firmada de revocaciones (`LIC-06`, `LIC-07`, `SEC-11`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PayloadRevocaciones {
    /// Versión del protocolo (`1`).
    pub version: u16,
    /// Emisor en `TrustDirectory` que firma esta lista.
    pub emisor_id: String,
    /// Número monótono creciente (impide *downgrade* a listas viejas).
    pub secuencia: u64,
    /// Instante UTC de emisión.
    pub emitida_en: Instante,
    /// Identificadores `lic_id` revocados.
    pub licencias_revocadas: Vec<String>,
    /// Identificadores `emisor_id` revocados.
    pub emisores_revocados: Vec<String>,
    /// Huellas `DeviceId` revocadas (`SEC-11`).
    pub dispositivos_revocados: Vec<String>,
}

impl PayloadRevocaciones {
    /// Construye el mensaje canónico firmado de la lista de revocaciones.
    pub fn aad_canonico(&self) -> AppResult<Vec<u8>> {
        if self.version != VERSION_PROTOCOLO_LICENCIA || self.emisor_id.trim().is_empty() {
            return Err(VXPMError::LicenciaFormatoInvalido);
        }
        construir_aad_revocaciones(
            self.version,
            &self.emisor_id,
            self.secuencia,
            self.emitida_en,
            &self.licencias_revocadas,
            &self.emisores_revocados,
            &self.dispositivos_revocados,
        )
    }
}

/// Lista de revocaciones firmada en formato `GLV1.<payload_b64u>.<firma_b64u>` (`LIC-06`, `LIC-07`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListaRevocaciones {
    /// Carga útil con revocaciones.
    pub payload: PayloadRevocaciones,
    /// Firma `Ed25519` de 64 bytes del emisor confiable.
    pub firma: FirmaEd25519,
}

impl ListaRevocaciones {
    /// Codifica en formato `GLV1.<payload_b64u>.<firma_b64u>`.
    pub fn codificar(&self) -> AppResult<String> {
        let _ = self.payload.aad_canonico()?;
        let json = serde_json::to_vec(&self.payload)
            .map_err(|_| VXPMError::LicenciaFormatoInvalido)?;
        Ok(format!(
            "{PREFIJO_REVOCACIONES}.{}.{}",
            codificar_b64u(&json),
            codificar_b64u(self.firma.como_bytes())
        ))
    }

    /// Decodifica una cadena `GLV1.<payload_b64u>.<firma_b64u>`.
    pub fn decodificar(entrada: &str) -> AppResult<Self> {
        let partes: Vec<&str> = entrada.trim().split('.').collect();
        if partes.len() != 3 || partes[0] != PREFIJO_REVOCACIONES {
            return Err(VXPMError::LicenciaFormatoInvalido);
        }
        let payload_bytes = decodificar_b64u(partes[1])?;
        let firma_bytes = decodificar_b64u(partes[2])?;
        let firma = FirmaEd25519::desde_slice(&firma_bytes)
            .map_err(|_| VXPMError::LicenciaFormatoInvalido)?;
        let payload: PayloadRevocaciones = serde_json::from_slice(&payload_bytes)
            .map_err(|_| VXPMError::LicenciaFormatoInvalido)?;
        let _ = payload.aad_canonico()?;
        Ok(Self { payload, firma })
    }
}

/// Extrae y decodifica un [`CodigoLicencia`] desde cualquiera de las 3 vías de usuario (`LIC-15`):
///
/// 1. Mensaje pegado de mensajería o SMS (incluso rodeado de texto de saludo).
/// 2. Contenido de código QR (`GL1....` o `GLS1-...`).
/// 3. Enlace profundo `vxpm://lic?c=<codigo>` o `https://.../lic?c=<codigo>`.
pub fn extraer_codigo_desde_entrada(entrada: &str) -> AppResult<CodigoLicencia> {
    let limpia = entrada.trim();
    if limpia.is_empty() {
        return Err(VXPMError::LicenciaFormatoInvalido);
    }

    // 1) Enlace profundo con parámetro `c=` o `codigo=`.
    for token in limpia.split_whitespace() {
        if token.starts_with("vxpm://")
            || token.starts_with("https://")
            || token.starts_with("http://")
        {
            if let Some((_, query)) = token.split_once('?') {
                for par in query.split('&') {
                    if let Some(val) = par
                        .strip_prefix("c=")
                        .or_else(|| par.strip_prefix("codigo="))
                    {
                        let depurado = val.trim_end_matches(['.', ',', ';', ')', ']', '!']);
                        if let Ok(cod) = decodificar_gl1_o_gls1(depurado) {
                            return Ok(cod);
                        }
                    }
                }
            }
        }
    }

    // 2) Código `GL1.` embebido dentro de texto libre.
    if let Some(pos) = limpia.find("GL1.") {
        let candidato: String = limpia[pos..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
            .collect();
        let depurado = candidato.trim_end_matches('.');
        if let Ok(cod) = CodigoLicencia::decodificar(depurado) {
            return Ok(cod);
        }
    }

    // 3) Código corto `GLS1-` (puede contener saltos de línea o espacios entre bloques).
    let mayus = limpia.to_ascii_uppercase();
    if let Some(pos) = mayus.find("GLS1-") {
        let candidato: String = mayus[pos..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == ' ' || *c == '\n')
            .collect();
        if let Ok(corta) = LicenciaCorta::decodificar(&candidato) {
            return Ok(corta.en_codigo());
        }
    }

    decodificar_gl1_o_gls1(limpia)
}

fn decodificar_gl1_o_gls1(texto: &str) -> AppResult<CodigoLicencia> {
    if texto.starts_with("GL1.") {
        CodigoLicencia::decodificar(texto)
    } else if texto.to_ascii_uppercase().starts_with("GLS1") {
        LicenciaCorta::decodificar(texto).map(LicenciaCorta::en_codigo)
    } else {
        Err(VXPMError::LicenciaFormatoInvalido)
    }
}
