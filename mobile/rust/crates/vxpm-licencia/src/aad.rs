// LIC-05, RUST-05, TST-04
//! Construcción de **AAD canónico** (sin ambigüedad, orden fijo de campos) para licencias,
//! revocaciones, `SubToken` de secundaria y solicitudes cifradas.
//!
//! Formato binario determinista:
//! - Prefijo de dominio ASCII + byte `0x00`
//! - Versión de esquema (`u16` big-endian)
//! - Cada campo de texto como `u16` big-endian de longitud + bytes UTF-8
//! - Cada entero (`i64` / `u64` / `u32`) en big-endian
//! - Cada `Option<i64>` como `0x00` (ausente) o `0x01 || i64_be`
//! - Cada lista ordenada de textos como `u32` big-endian de conteo + elementos `u16 || utf8`

use vxpm_core::{AppResult, Instante, VXPMError};
use vxpm_domain::model::TipoLicencia;

/// Versión canónica actual del protocolo de licenciamiento.
pub const VERSION_PROTOCOLO_LICENCIA: u16 = 1;

const DOMINIO_LICENCIA: &[u8] = b"VXPM-LIC-V1";
const DOMINIO_REVOCACIONES: &[u8] = b"VXPM-REV-V1";
const DOMINIO_SUBTOKEN: &[u8] = b"VXPM-SUB-V1";
const DOMINIO_SOLICITUD: &[u8] = b"VXPM-REQ-V1";

/// Campos canónicos firmados de una licencia principal (`LIC-04`, `LIC-05`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CamposAadLicencia<'a> {
    /// Versión de formato (`VERSION_PROTOCOLO_LICENCIA`).
    pub version: u16,
    /// Identificador único de la licencia (ej. `"LIC-CU-2026-0001"`).
    pub lic_id: &'a str,
    /// Identificador del emisor en `TrustDirectory`.
    pub emisor_id: &'a str,
    /// Tipo cerrado (`MENSUAL`, `TRIMESTRAL`, `ANUAL`, `PERPETUA`).
    pub tipo: TipoLicencia,
    /// Huella `DeviceId` (64 hex minúsculas) del dispositivo principal.
    pub device_id: &'a str,
    /// Instante UTC de emisión en milisegundos.
    pub emitida_en: Instante,
    /// Instante UTC de vencimiento (`None` solo para `PERPETUA`).
    pub vence_en: Option<Instante>,
    /// Etiqueta del negocio o titular (puede ser vacía).
    pub titular: &'a str,
    /// Identificador de licencia previa si es transferencia (`LIC-14`).
    pub reemplaza_lic_id: Option<&'a str>,
}

/// Construye el mensaje/AAD canónico exacto que firma el generador externo y verifica la app.
pub fn construir_aad_licencia(campos: &CamposAadLicencia<'_>) -> AppResult<Vec<u8>> {
    let mut buf = Vec::with_capacity(192);
    escribir_cabecera(&mut buf, DOMINIO_LICENCIA, campos.version);
    escribir_str(&mut buf, campos.lic_id)?;
    escribir_str(&mut buf, campos.emisor_id)?;
    escribir_str(&mut buf, campos.tipo.codigo())?;
    escribir_str(&mut buf, campos.device_id)?;
    buf.extend_from_slice(&campos.emitida_en.epoch_ms().to_be_bytes());
    escribir_opt_instante(&mut buf, campos.vence_en);
    escribir_str(&mut buf, campos.titular)?;
    escribir_opt_str(&mut buf, campos.reemplaza_lic_id)?;
    Ok(buf)
}

/// Construye el mensaje canónico firmado de una lista de revocaciones (`LIC-07`).
pub fn construir_aad_revocaciones(
    version: u16,
    emisor_id: &str,
    secuencia: u64,
    emitida_en: Instante,
    licencias_revocadas: &[String],
    emisores_revocados: &[String],
    dispositivos_revocados: &[String],
) -> AppResult<Vec<u8>> {
    let mut buf = Vec::with_capacity(128);
    escribir_cabecera(&mut buf, DOMINIO_REVOCACIONES, version);
    escribir_str(&mut buf, emisor_id)?;
    buf.extend_from_slice(&secuencia.to_be_bytes());
    buf.extend_from_slice(&emitida_en.epoch_ms().to_be_bytes());
    escribir_lista_ordenada(&mut buf, licencias_revocadas)?;
    escribir_lista_ordenada(&mut buf, emisores_revocados)?;
    escribir_lista_ordenada(&mut buf, dispositivos_revocados)?;
    Ok(buf)
}

/// Construye el mensaje canónico firmado de un `SubToken` de secundaria (`LIC-09`, `LIC-17`).
#[allow(clippy::too_many_arguments)]
pub fn construir_aad_subtoken(
    version: u16,
    token_id: &str,
    principal_lic_id: &str,
    principal_device_id: &str,
    secundaria_device_id: &str,
    local_id: &str,
    emitido_en: Instante,
    vence_en: Instante,
    permisos: &[String],
) -> AppResult<Vec<u8>> {
    let mut buf = Vec::with_capacity(192);
    escribir_cabecera(&mut buf, DOMINIO_SUBTOKEN, version);
    escribir_str(&mut buf, token_id)?;
    escribir_str(&mut buf, principal_lic_id)?;
    escribir_str(&mut buf, principal_device_id)?;
    escribir_str(&mut buf, secundaria_device_id)?;
    escribir_str(&mut buf, local_id)?;
    buf.extend_from_slice(&emitido_en.epoch_ms().to_be_bytes());
    buf.extend_from_slice(&vence_en.epoch_ms().to_be_bytes());
    escribir_lista_ordenada(&mut buf, permisos)?;
    Ok(buf)
}

/// Construye el AAD canónico para cifrar/abrir una `SolicitudCifrada` (`LIC-06`, `LIC-08`).
pub fn construir_aad_solicitud(
    version: u16,
    solicitud_id: &str,
    device_id: &str,
    creada_en: Instante,
    tipo_solicitado: TipoLicencia,
) -> AppResult<Vec<u8>> {
    let mut buf = Vec::with_capacity(128);
    escribir_cabecera(&mut buf, DOMINIO_SOLICITUD, version);
    escribir_str(&mut buf, solicitud_id)?;
    escribir_str(&mut buf, device_id)?;
    buf.extend_from_slice(&creada_en.epoch_ms().to_be_bytes());
    escribir_str(&mut buf, tipo_solicitado.codigo())?;
    Ok(buf)
}

fn escribir_cabecera(buf: &mut Vec<u8>, dominio: &[u8], version: u16) {
    buf.extend_from_slice(dominio);
    buf.push(0x00);
    buf.extend_from_slice(&version.to_be_bytes());
}

fn escribir_str(buf: &mut Vec<u8>, valor: &str) -> AppResult<()> {
    let len = u16::try_from(valor.len()).map_err(|_| VXPMError::LicenciaFormatoInvalido)?;
    buf.extend_from_slice(&len.to_be_bytes());
    buf.extend_from_slice(valor.as_bytes());
    Ok(())
}

fn escribir_opt_str(buf: &mut Vec<u8>, valor: Option<&str>) -> AppResult<()> {
    match valor {
        None => {
            buf.push(0x00);
            Ok(())
        }
        Some(texto) => {
            buf.push(0x01);
            escribir_str(buf, texto)
        }
    }
}

fn escribir_opt_instante(buf: &mut Vec<u8>, valor: Option<Instante>) {
    match valor {
        None => buf.push(0x00),
        Some(inst) => {
            buf.push(0x01);
            buf.extend_from_slice(&inst.epoch_ms().to_be_bytes());
        }
    }
}

fn escribir_lista_ordenada(buf: &mut Vec<u8>, elementos: &[String]) -> AppResult<()> {
    let mut ordenados: Vec<&str> = elementos.iter().map(String::as_str).collect();
    ordenados.sort_unstable();
    let count =
        u32::try_from(ordenados.len()).map_err(|_| VXPMError::LicenciaFormatoInvalido)?;
    buf.extend_from_slice(&count.to_be_bytes());
    for item in ordenados {
        escribir_str(buf, item)?;
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// `test:LIC-05` — prefijos de longitud evitan ambigüedad entre campos adyacentes.
    #[test]
    fn aad_sin_ambiguedad_entre_fronteras_de_campos() {
        let t0 = Instante::desde_epoch_ms(1_796_572_800_000).unwrap();
        let dev = "aa".repeat(32);
        let a = construir_aad_licencia(&CamposAadLicencia {
            version: 1,
            lic_id: "AB",
            emisor_id: "C",
            tipo: TipoLicencia::Mensual,
            device_id: &dev,
            emitida_en: t0,
            vence_en: Some(t0.sumar_dias(30).unwrap()),
            titular: "",
            reemplaza_lic_id: None,
        })
        .unwrap();
        let b = construir_aad_licencia(&CamposAadLicencia {
            version: 1,
            lic_id: "A",
            emisor_id: "BC",
            tipo: TipoLicencia::Mensual,
            device_id: &dev,
            emitida_en: t0,
            vence_en: Some(t0.sumar_dias(30).unwrap()),
            titular: "",
            reemplaza_lic_id: None,
        })
        .unwrap();
        assert_ne!(a, b);
    }
}
