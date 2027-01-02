// BKP-01, BKP-02, BKP-03, BKP-04, BKP-05, BKP-09, SEC-02, RUST-06
//! Formato binario `.vxpm` con cabecera en claro, `Argon2id` y cuerpo *chunked*
//! `XChaCha20-Poly1305` autenticado con AAD canónico.
//!
//! Estructura exacta en bytes:
//! ```text
//! [0..9)                  Magic ASCII "VXPM"
//! [9..11)                 version: u16 big-endian (= 1)
//! [11..15)                header_len: u32 big-endian (<= 65536)
//! [15..15+header_len)     header_json UTF-8 (en claro, autenticado en el AAD de cada chunk)
//! Repetir `total_chunks` veces:
//!   frame_len: u32 big-endian
//!   ciphertext_y_tag (XChaCha20-Poly1305, o plano solo si `cifrado == false` explícito)
//! ```

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use vxpm_core::{AppResult, Hex, Instante, VXPMError};
use vxpm_crypto::{
    hash_sha256, Aead, ClaveAead, Kdf, NonceAead, ParametrosKdf, SalKdf, LONGITUD_NONCE_AEAD,
    LONGITUD_TAG_AEAD,
};
use zeroize::Zeroizing;

/// Firma mágica obligatoria al inicio de todo archivo `.vxpm` (`BKP-01`).
pub const MAGIC_RESPALDO: &[u8; 9] = b"VXPM\0\0\0\0\0";

/// Versión actual del formato `.vxpm` (`BKP-01`).
pub const VERSION_FORMATO_RESPALDO: u16 = 1;

/// Extensión única permitida (`BKP-09`, sin exportación a PDF).
pub const EXTENSION_RESPALDO: &str = ".vxpm";

/// Tamaño máximo aceptado para la cabecera JSON (64 KiB, defensa `DoS`).
pub const MAX_CABECERA_BYTES: usize = 65_536;

/// Tamaño de bloque (*chunk*) por defecto: 64 KiB (`BKP-02`).
pub const TAMANO_CHUNK_POR_DEFECTO: usize = 65_536;

/// Tamaño mínimo permitido por *chunk*: 1 KiB (evita abuso por millones de frames minúsculos).
pub const TAMANO_CHUNK_MIN: usize = 1_024;

/// Tamaño máximo permitido por *chunk*: 4 MiB.
pub const TAMANO_CHUNK_MAX: usize = 4 * 1024 * 1024;

/// Longitud mínima de contraseña cuando está cifrado (al menos 1 carácter no blanco; se advierte < 8).
const LONGITUD_CONTRASENA_RECOMENDADA: usize = 8;

/// Metadatos de derivación `Argon2id` almacenados en la cabecera (`BKP-03`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CabeceraKdf {
    /// Algoritmo KDF (`"argon2id"`).
    pub algoritmo: String,
    /// Memoria en KiB (mínimo 19 456 KiB).
    pub memoria_kib: u32,
    /// Iteraciones (mínimo 2).
    pub iteraciones: u32,
    /// Paralelismo (`1..=8`).
    pub paralelismo: u32,
    /// Longitud de salida en bytes (mínimo 32).
    pub longitud_salida: usize,
    /// Sal aleatoria en hexadecimal (mínimo 16 bytes / 32 hex).
    pub sal_hex: String,
}

/// Cabecera JSON en claro de un archivo `.vxpm` (`BKP-01`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CabeceraRespaldo {
    /// Indica si el cuerpo está cifrado con `XChaCha20-Poly1305` (`true` por defecto, `BKP-04`).
    pub cifrado: bool,
    /// Parámetros `Argon2id` (presentes siempre que `cifrado == true`).
    pub kdf: Option<CabeceraKdf>,
    /// *Nonce* base de 24 bytes en hex (presente siempre que `cifrado == true`).
    pub nonce_base_hex: Option<String>,
    /// Tamaño máximo de texto plano por *chunk* en bytes.
    pub tamano_chunk: u32,
    /// Número total de *chunks* en el cuerpo (al menos 1, incluso para carga vacía).
    pub total_chunks: u32,
    /// Marca de tiempo UTC de creación del respaldo (ms Unix).
    pub creado_en_ms: i64,
    /// Versión de `VXPM` que generó el respaldo (`DIS-04`).
    pub version_app: String,
}

/// Política explícita de contraseña (`BKP-04`, `REG-05`).
///
/// No existe `Default` sin contraseña; el valor por defecto exige contraseña obligatoria.
#[derive(Debug, Clone)]
pub enum PoliticaContrasena {
    /// Cifrado obligatorio con `Argon2id` + `XChaCha20-Poly1305` (por defecto).
    Obligatoria {
        /// Contraseña del usuario (limpiada de memoria al destruirse).
        contrasena: Zeroizing<String>,
    },
    /// Modo sin contraseña **solo** bajo confirmación explícita de riesgo (`BKP-04`).
    SinContrasenaExplicita {
        /// Debe ser `true` para aceptar omitir el cifrado; si es `false`, se rechaza.
        usuario_confirmo_riesgo: bool,
    },
}

impl PoliticaContrasena {
    /// Construye la política obligatoria estándar con la contraseña indicada.
    #[must_use]
    pub fn con_contrasena(contrasena: impl Into<String>) -> Self {
        Self::Obligatoria {
            contrasena: Zeroizing::new(contrasena.into()),
        }
    }
}

/// Opciones de exportación de bytes al formato `.vxpm`.
#[derive(Debug, Clone)]
pub struct OpcionesExportacion {
    /// Política de contraseña (`BKP-04`).
    pub politica: PoliticaContrasena,
    /// Parámetros `Argon2id` (`ParametrosKdf::por_defecto()` en producción).
    pub parametros_kdf: ParametrosKdf,
    /// Tamaño de bloque (*chunk*) en bytes.
    pub tamano_chunk: usize,
    /// Versión del producto (`VERSION`).
    pub version_app: String,
    /// Instante UTC de creación (`ARQ-07`).
    pub creado_en: Instante,
}

/// Etapa nombrada de progreso (`BKP-05`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProgresoRespaldo {
    /// Número de etapa actual (`1..=total_etapas`).
    pub etapa_actual: u8,
    /// Total de etapas (`3`).
    pub total_etapas: u8,
    /// Etiqueta en español (Cuba) lista para mostrar en UI (`"1 de 3 — ..."`).
    pub descripcion: String,
    /// *Chunks* procesados dentro de la etapa de cifrado/descifrado.
    pub chunks_procesados: u32,
    /// Total de *chunks* previstos.
    pub total_chunks: u32,
}

/// Bandera cooperativa de cancelación (`BKP-05`).
#[derive(Debug, Clone, Default)]
pub struct BanderaCancelacion(Arc<AtomicBool>);

impl BanderaCancelacion {
    /// Crea una bandera activa (no cancelada).
    #[must_use]
    pub fn nueva() -> Self {
        Self::default()
    }

    /// Solicita cancelar la operación en curso.
    pub fn cancelar(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    /// Indica si se solicitó cancelación.
    #[must_use]
    pub fn esta_cancelada(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// Contenedor binario interno para verificar integridad de contenido descifrado.
/// Prefijo: `sha256_plano` (32 bytes) || `datos_plano`.
const LONGITUD_HASH_INTERNO: usize = 32;

/// Exporta `datos` en formato `.vxpm` cifrado con contraseña obligatoria (`RUST-06`).
pub fn exportar(datos: &[u8], contrasena: &str) -> AppResult<Vec<u8>> {
    let opciones = OpcionesExportacion {
        politica: PoliticaContrasena::con_contrasena(contrasena),
        parametros_kdf: ParametrosKdf::por_defecto(),
        tamano_chunk: TAMANO_CHUNK_POR_DEFECTO,
        version_app: env!("CARGO_PKG_VERSION").to_owned(),
        creado_en: Instante::desde_epoch_ms(0)?,
    };
    let (bytes, _) = exportar_con_opciones(datos, &opciones, None, &mut |_| {})?;
    Ok(bytes)
}

/// Exporta `datos` con control de parámetros, cancelación y progreso nombrado (`BKP-01..05`).
///
/// Devuelve `(archivo_bytes, advertencias_es_cu)`.
pub fn exportar_con_opciones<F>(
    datos: &[u8],
    opciones: &OpcionesExportacion,
    cancelacion: Option<&BanderaCancelacion>,
    mut on_progreso: F,
) -> AppResult<(Vec<u8>, Vec<String>)>
where
    F: FnMut(ProgresoRespaldo),
{
    let sal = SalKdf::generar()?;
    let nonce_base = NonceAead::generar()?;
    exportar_determinista(
        datos,
        opciones,
        &sal,
        &nonce_base,
        cancelacion,
        &mut on_progreso,
    )
}

/// Variante determinista con `sal` y `nonce_base` explícitos para vectores golden (`TST-04`).
#[allow(clippy::too_many_lines)]
pub fn exportar_determinista<F>(
    datos: &[u8],
    opciones: &OpcionesExportacion,
    sal: &SalKdf,
    nonce_base: &NonceAead,
    cancelacion: Option<&BanderaCancelacion>,
    mut on_progreso: F,
) -> AppResult<(Vec<u8>, Vec<String>)>
where
    F: FnMut(ProgresoRespaldo),
{
    verificar_cancelacion(cancelacion)?;
    if !(TAMANO_CHUNK_MIN..=TAMANO_CHUNK_MAX).contains(&opciones.tamano_chunk) {
        return Err(VXPMError::RespaldoFormatoInvalido);
    }

    let mut advertencias = Vec::new();
    let clave_opt: Option<(ClaveAead, CabeceraKdf, NonceAead)> = match &opciones.politica {
        PoliticaContrasena::Obligatoria { contrasena } => {
            if contrasena.trim().is_empty() {
                return Err(VXPMError::RespaldoContrasenaRequerida);
            }
            if contrasena.chars().count() < LONGITUD_CONTRASENA_RECOMENDADA {
                advertencias.push(
                    "Contraseña corta: se recomiendan al menos 8 caracteres para mayor seguridad."
                        .to_owned(),
                );
            }
            let kdf_val = ParametrosKdf::nuevo(
                opciones.parametros_kdf.memoria_kib,
                opciones.parametros_kdf.iteraciones,
                opciones.parametros_kdf.paralelismo,
                opciones.parametros_kdf.longitud_salida,
            )?;
            on_progreso(ProgresoRespaldo {
                etapa_actual: 1,
                total_etapas: 3,
                descripcion: "1 de 3 — Derivando clave de cifrado".to_owned(),
                chunks_procesados: 0,
                total_chunks: 0,
            });
            let derivada = Kdf::derive(contrasena.as_bytes(), sal, kdf_val)?;
            let clave = derivada.a_clave_aead()?;
            let cab_kdf = CabeceraKdf {
                algoritmo: "argon2id".to_owned(),
                memoria_kib: kdf_val.memoria_kib,
                iteraciones: kdf_val.iteraciones,
                paralelismo: kdf_val.paralelismo,
                longitud_salida: kdf_val.longitud_salida,
                sal_hex: Hex::codificar(sal.como_bytes()),
            };
            Some((clave, cab_kdf, *nonce_base))
        }
        PoliticaContrasena::SinContrasenaExplicita {
            usuario_confirmo_riesgo: true,
        } => {
            advertencias.push(
                "Advertencia: respaldo guardado SIN contraseña; cualquiera con acceso al archivo podrá leer los datos del negocio.".to_owned(),
            );
            on_progreso(ProgresoRespaldo {
                etapa_actual: 1,
                total_etapas: 3,
                descripcion: "1 de 3 — Preparando respaldo sin cifrar".to_owned(),
                chunks_procesados: 0,
                total_chunks: 0,
            });
            None
        }
        PoliticaContrasena::SinContrasenaExplicita {
            usuario_confirmo_riesgo: false,
        } => {
            return Err(VXPMError::RespaldoContrasenaRequerida);
        }
    };

    verificar_cancelacion(cancelacion)?;

    // Prefija el SHA-256 del texto plano dentro de la carga protegida.
    let mut envuelto = Vec::with_capacity(LONGITUD_HASH_INTERNO + datos.len());
    envuelto.extend_from_slice(hash_sha256(datos).como_bytes());
    envuelto.extend_from_slice(datos);

    let total_chunks_usize = envuelto.len().div_ceil(opciones.tamano_chunk).max(1);
    let total_chunks =
        u32::try_from(total_chunks_usize).map_err(|_| VXPMError::RespaldoFormatoInvalido)?;
    let tamano_chunk_u32 =
        u32::try_from(opciones.tamano_chunk).map_err(|_| VXPMError::RespaldoFormatoInvalido)?;

    let cabecera = CabeceraRespaldo {
        cifrado: clave_opt.is_some(),
        kdf: clave_opt.as_ref().map(|(_, k, _)| k.clone()),
        nonce_base_hex: clave_opt
            .as_ref()
            .map(|(_, _, n)| Hex::codificar(n.como_bytes())),
        tamano_chunk: tamano_chunk_u32,
        total_chunks,
        creado_en_ms: opciones.creado_en.epoch_ms(),
        version_app: opciones.version_app.clone(),
    };
    let header_json =
        serde_json::to_vec(&cabecera).map_err(|_| VXPMError::RespaldoFormatoInvalido)?;
    if header_json.len() > MAX_CABECERA_BYTES {
        return Err(VXPMError::RespaldoFormatoInvalido);
    }
    let header_len_u32 =
        u32::try_from(header_json.len()).map_err(|_| VXPMError::RespaldoFormatoInvalido)?;

    let mut prefijo_canonico = Vec::with_capacity(9 + 2 + 4 + header_json.len());
    prefijo_canonico.extend_from_slice(MAGIC_RESPALDO);
    prefijo_canonico.extend_from_slice(&VERSION_FORMATO_RESPALDO.to_be_bytes());
    prefijo_canonico.extend_from_slice(&header_len_u32.to_be_bytes());
    prefijo_canonico.extend_from_slice(&header_json);

    let mut salida = Vec::with_capacity(
        prefijo_canonico.len() + envuelto.len() + total_chunks_usize * (4 + LONGITUD_TAG_AEAD),
    );
    salida.extend_from_slice(&prefijo_canonico);

    for (idx_usize, trozo) in envuelto.chunks(opciones.tamano_chunk).enumerate() {
        verificar_cancelacion(cancelacion)?;
        let idx = u32::try_from(idx_usize).map_err(|_| VXPMError::RespaldoFormatoInvalido)?;
        let es_final = idx + 1 == total_chunks;
        let frame = match &clave_opt {
            Some((clave, _, base)) => {
                let nonce = derivar_nonce_chunk(base, idx);
                let aad = construir_aad_chunk(&prefijo_canonico, idx, es_final);
                Aead::seal(clave, &nonce, trozo, &aad)?
            }
            None => trozo.to_vec(),
        };
        let frame_len =
            u32::try_from(frame.len()).map_err(|_| VXPMError::RespaldoFormatoInvalido)?;
        salida.extend_from_slice(&frame_len.to_be_bytes());
        salida.extend_from_slice(&frame);

        on_progreso(ProgresoRespaldo {
            etapa_actual: 2,
            total_etapas: 3,
            descripcion: "2 de 3 — Cifrando respaldo".to_owned(),
            chunks_procesados: idx + 1,
            total_chunks,
        });
    }

    on_progreso(ProgresoRespaldo {
        etapa_actual: 3,
        total_etapas: 3,
        descripcion: "3 de 3 — Finalizando archivo .vxpm".to_owned(),
        chunks_procesados: total_chunks,
        total_chunks,
    });
    Ok((salida, advertencias))
}

/// Inspecciona y valida la cabecera en claro de un `.vxpm` sin descifrar el cuerpo (`BKP-01`).
pub fn leer_cabecera(archivo: &[u8]) -> AppResult<(CabeceraRespaldo, usize)> {
    const MIN_FIJO: usize = 9 + 2 + 4;
    if archivo.len() < MIN_FIJO || &archivo[0..9] != MAGIC_RESPALDO {
        return Err(VXPMError::RespaldoFormatoInvalido);
    }
    let version = u16::from_be_bytes([archivo[9], archivo[10]]);
    if version != VERSION_FORMATO_RESPALDO {
        return Err(VXPMError::RespaldoVersionNoSoportada {
            encontrada: version,
            soportada: VERSION_FORMATO_RESPALDO,
        });
    }
    let header_len = usize::try_from(u32::from_be_bytes([
        archivo[11],
        archivo[12],
        archivo[13],
        archivo[14],
    ]))
    .map_err(|_| VXPMError::RespaldoFormatoInvalido)?;
    if header_len == 0 || header_len > MAX_CABECERA_BYTES {
        return Err(VXPMError::RespaldoFormatoInvalido);
    }
    let fin_cabecera = MIN_FIJO + header_len;
    if archivo.len() < fin_cabecera {
        return Err(VXPMError::RespaldoCorrupto);
    }
    let cabecera: CabeceraRespaldo = serde_json::from_slice(&archivo[MIN_FIJO..fin_cabecera])
        .map_err(|_| VXPMError::RespaldoFormatoInvalido)?;
    let chunk_usize =
        usize::try_from(cabecera.tamano_chunk).map_err(|_| VXPMError::RespaldoFormatoInvalido)?;
    if !(TAMANO_CHUNK_MIN..=TAMANO_CHUNK_MAX).contains(&chunk_usize) || cabecera.total_chunks == 0 {
        return Err(VXPMError::RespaldoFormatoInvalido);
    }
    Ok((cabecera, fin_cabecera))
}

/// Descifra, autentica y valida íntegramente un archivo `.vxpm` (`RUST-06`, `BKP-02`, `BKP-06`).
pub fn importar(archivo: &[u8], contrasena: &str) -> AppResult<Vec<u8>> {
    let (datos, _) = importar_con_progreso(archivo, Some(contrasena), None, &mut |_| {})?;
    Ok(datos)
}

/// Variante de [`importar`] con reporte de progreso por etapas y cancelación (`BKP-05`, `BKP-06`).
#[allow(clippy::too_many_lines)]
pub fn importar_con_progreso<F>(
    archivo: &[u8],
    contrasena: Option<&str>,
    cancelacion: Option<&BanderaCancelacion>,
    mut on_progreso: F,
) -> AppResult<(Vec<u8>, CabeceraRespaldo)>
where
    F: FnMut(ProgresoRespaldo),
{
    verificar_cancelacion(cancelacion)?;
    on_progreso(ProgresoRespaldo {
        etapa_actual: 1,
        total_etapas: 3,
        descripcion: "1 de 3 — Validando cabecera del respaldo".to_owned(),
        chunks_procesados: 0,
        total_chunks: 0,
    });

    let (cabecera, fin_cabecera) = leer_cabecera(archivo)?;
    let prefijo_canonico = &archivo[..fin_cabecera];

    let clave_opt: Option<(ClaveAead, NonceAead)> = if cabecera.cifrado {
        let pass = contrasena
            .filter(|s| !s.trim().is_empty())
            .ok_or(VXPMError::RespaldoContrasenaRequerida)?;
        let kdf_cab = cabecera
            .kdf
            .as_ref()
            .ok_or(VXPMError::RespaldoFormatoInvalido)?;
        if kdf_cab.algoritmo != "argon2id" {
            return Err(VXPMError::RespaldoFormatoInvalido);
        }
        // BKP-03: impone mínimos seguros de Argon2id incluso ante cabeceras manipuladas.
        let params = ParametrosKdf::nuevo(
            kdf_cab.memoria_kib,
            kdf_cab.iteraciones,
            kdf_cab.paralelismo,
            kdf_cab.longitud_salida,
        )?;
        let sal_bytes =
            Hex::decodificar(&kdf_cab.sal_hex).map_err(|_| VXPMError::RespaldoFormatoInvalido)?;
        let sal = SalKdf::desde_slice(&sal_bytes)?;
        let nonce_hex = cabecera
            .nonce_base_hex
            .as_deref()
            .ok_or(VXPMError::RespaldoFormatoInvalido)?;
        let nonce_bytes = Hex::decodificar_fijo::<LONGITUD_NONCE_AEAD>(nonce_hex)
            .map_err(|_| VXPMError::RespaldoFormatoInvalido)?;
        let nonce_base = NonceAead::desde_bytes(nonce_bytes);
        let derivada = Kdf::derive(pass.as_bytes(), &sal, params)?;
        Some((derivada.a_clave_aead()?, nonce_base))
    } else {
        None
    };

    let mut cursor = fin_cabecera;
    let mut envuelto = Vec::new();
    let max_frame = usize::try_from(cabecera.tamano_chunk)
        .map_err(|_| VXPMError::RespaldoFormatoInvalido)?
        + if cabecera.cifrado {
            LONGITUD_TAG_AEAD
        } else {
            0
        };

    for idx in 0..cabecera.total_chunks {
        verificar_cancelacion(cancelacion)?;
        if cursor + 4 > archivo.len() {
            return Err(VXPMError::RespaldoCorrupto);
        }
        let frame_len = usize::try_from(u32::from_be_bytes([
            archivo[cursor],
            archivo[cursor + 1],
            archivo[cursor + 2],
            archivo[cursor + 3],
        ]))
        .map_err(|_| VXPMError::RespaldoCorrupto)?;
        cursor += 4;
        if frame_len == 0 || frame_len > max_frame || cursor + frame_len > archivo.len() {
            return Err(VXPMError::RespaldoCorrupto);
        }
        let frame = &archivo[cursor..cursor + frame_len];
        cursor += frame_len;

        let es_final = idx + 1 == cabecera.total_chunks;
        match &clave_opt {
            Some((clave, base)) => {
                let nonce = derivar_nonce_chunk(base, idx);
                let aad = construir_aad_chunk(prefijo_canonico, idx, es_final);
                let trozo = Aead::open(clave, &nonce, frame, &aad)
                    .map_err(|_| VXPMError::RespaldoContrasenaIncorrecta)?;
                envuelto.extend_from_slice(&trozo);
            }
            None => envuelto.extend_from_slice(frame),
        }

        on_progreso(ProgresoRespaldo {
            etapa_actual: 2,
            total_etapas: 3,
            descripcion: "2 de 3 — Descifrando respaldo".to_owned(),
            chunks_procesados: idx + 1,
            total_chunks: cabecera.total_chunks,
        });
    }

    // No se admiten bytes sobrantes tras el último chunk.
    if cursor != archivo.len() || envuelto.len() < LONGITUD_HASH_INTERNO {
        return Err(VXPMError::RespaldoCorrupto);
    }
    let esperado = &envuelto[..LONGITUD_HASH_INTERNO];
    let plano = &envuelto[LONGITUD_HASH_INTERNO..];
    if hash_sha256(plano).como_bytes() != esperado {
        return Err(VXPMError::RespaldoCorrupto);
    }

    on_progreso(ProgresoRespaldo {
        etapa_actual: 3,
        total_etapas: 3,
        descripcion: "3 de 3 — Verificando integridad de datos".to_owned(),
        chunks_procesados: cabecera.total_chunks,
        total_chunks: cabecera.total_chunks,
    });
    Ok((plano.to_vec(), cabecera))
}

/// Valida que el nombre de archivo use exclusivamente la extensión `.vxpm` (`BKP-09`).
pub fn normalizar_nombre_archivo(nombre: &str) -> AppResult<String> {
    let limpio = nombre.trim();
    if limpio.is_empty() {
        return Err(VXPMError::CampoVacio {
            campo: "nombre de archivo de respaldo".to_owned(),
        });
    }
    let ext = std::path::Path::new(limpio).extension();
    if ext.is_some_and(|e| e.eq_ignore_ascii_case("pdf")) {
        return Err(VXPMError::RespaldoFormatoInvalido);
    }
    if ext.is_some_and(|e| e.eq_ignore_ascii_case("vxpm")) {
        Ok(limpio.to_owned())
    } else {
        Ok(format!("{limpio}{EXTENSION_RESPALDO}"))
    }
}

fn derivar_nonce_chunk(base: &NonceAead, idx: u32) -> NonceAead {
    let mut bytes = *base.como_bytes();
    let sufijo = idx.to_be_bytes();
    for i in 0..4 {
        bytes[LONGITUD_NONCE_AEAD - 4 + i] ^= sufijo[i];
    }
    NonceAead::desde_bytes(bytes)
}

fn construir_aad_chunk(prefijo_canonico: &[u8], idx: u32, es_final: bool) -> Vec<u8> {
    let mut aad = Vec::with_capacity(prefijo_canonico.len() + 5);
    aad.extend_from_slice(prefijo_canonico);
    aad.extend_from_slice(&idx.to_be_bytes());
    aad.push(u8::from(es_final));
    aad
}

fn verificar_cancelacion(cancelacion: Option<&BanderaCancelacion>) -> AppResult<()> {
    if cancelacion.is_some_and(BanderaCancelacion::esta_cancelada) {
        return Err(VXPMError::RespaldoCancelado);
    }
    Ok(())
}
