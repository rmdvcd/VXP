// SEC-06, SEC-07
//! `SecureDataStore`: almacén clave-valor cifrado con `XChaCha20-Poly1305` y AAD canónico.
//!
//! Cada registro se guarda como `MAGIC (7 B) || NONCE (24 B) || CIPHERTEXT || TAG (16 B)`
//! con `AAD = "VXPM-DATASTORE-V1\0" || len(clave)_u32_be || clave`.
//! En [`AlmacenArchivo`], los nombres de archivo son resúmenes `SHA-256` con dominio propio,
//! por lo que ni la clave lógica ni el valor aparecen en claro en disco.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

use vxpm_core::{AppResult, VXPMError};

use crate::aead::{Aead, ClaveAead, NonceAead, LONGITUD_NONCE_AEAD, LONGITUD_TAG_AEAD};
use crate::hash::hash_con_dominio;

const MAGIC_V1: &[u8; 7] = b"MVXDS\x00\x01";
const PREFIJO_AAD_V1: &[u8] = b"VXPM-DATASTORE-V1\x00";
const DOMINIO_ARCHIVO: &[u8] = b"VXPM-DATASTORE-FILE-V1";
const LONGITUD_MIN_REGISTRO: usize = MAGIC_V1.len() + LONGITUD_NONCE_AEAD + LONGITUD_TAG_AEAD;
const LONGITUD_MAX_CLAVE: usize = 128;

/// Contrato de persistencia en crudo (inyectable para pruebas, Android e iOS).
pub trait AlmacenBytes: Send + Sync {
    /// Lee bytes opacos asociados a `id_fisico`, o `None` si no existe.
    fn leer(&self, id_fisico: &str) -> AppResult<Option<Vec<u8>>>;
    /// Escribe bytes opacos de forma atómica bajo `id_fisico`.
    fn escribir(&self, id_fisico: &str, datos: &[u8]) -> AppResult<()>;
    /// Elimina `id_fisico`; devuelve `true` si existía.
    fn eliminar(&self, id_fisico: &str) -> AppResult<bool>;
}

/// Backend en memoria para pruebas unitarias.
#[derive(Debug, Default)]
pub struct AlmacenMemoria {
    mapa: RwLock<BTreeMap<String, Vec<u8>>>,
}

impl AlmacenMemoria {
    /// Crea un almacén en memoria vacío.
    #[must_use]
    pub fn nuevo() -> Self {
        Self::default()
    }
}

impl AlmacenBytes for AlmacenMemoria {
    fn leer(&self, id_fisico: &str) -> AppResult<Option<Vec<u8>>> {
        let guardia = self.mapa.read().map_err(|_| VXPMError::AlmacenIo)?;
        Ok(guardia.get(id_fisico).cloned())
    }

    fn escribir(&self, id_fisico: &str, datos: &[u8]) -> AppResult<()> {
        let mut guardia = self.mapa.write().map_err(|_| VXPMError::AlmacenIo)?;
        guardia.insert(id_fisico.to_owned(), datos.to_vec());
        Ok(())
    }

    fn eliminar(&self, id_fisico: &str) -> AppResult<bool> {
        let mut guardia = self.mapa.write().map_err(|_| VXPMError::AlmacenIo)?;
        Ok(guardia.remove(id_fisico).is_some())
    }
}

/// Backend en disco con escritura atómica (`temp` + `sync_all` + `rename`) y permisos `0600` en Unix.
#[derive(Debug, Clone)]
pub struct AlmacenArchivo {
    directorio: PathBuf,
}

impl AlmacenArchivo {
    /// Inicializa el backend asegurando la existencia del directorio raíz.
    pub fn nuevo(directorio: impl AsRef<Path>) -> AppResult<Self> {
        let ruta = directorio.as_ref().to_path_buf();
        fs::create_dir_all(&ruta).map_err(|_| VXPMError::AlmacenIo)?;
        Ok(Self { directorio: ruta })
    }

    fn ruta_entrada(&self, id_fisico: &str) -> AppResult<PathBuf> {
        if id_fisico.is_empty() || !id_fisico.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(VXPMError::AlmacenFormatoInvalido);
        }
        Ok(self.directorio.join(format!("{id_fisico}.mvx")))
    }
}

impl AlmacenBytes for AlmacenArchivo {
    fn leer(&self, id_fisico: &str) -> AppResult<Option<Vec<u8>>> {
        let ruta = self.ruta_entrada(id_fisico)?;
        match fs::read(&ruta) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err(VXPMError::AlmacenIo),
        }
    }

    fn escribir(&self, id_fisico: &str, datos: &[u8]) -> AppResult<()> {
        let destino = self.ruta_entrada(id_fisico)?;
        let temporal = self.directorio.join(format!("{id_fisico}.tmp"));
        let mut archivo = fs::File::create(&temporal).map_err(|_| VXPMError::AlmacenIo)?;
        aplicar_permisos_privados(&archivo)?;
        archivo
            .write_all(datos)
            .and_then(|()| archivo.sync_all())
            .map_err(|_| VXPMError::AlmacenIo)?;
        drop(archivo);
        fs::rename(&temporal, &destino).map_err(|_| VXPMError::AlmacenIo)
    }

    fn eliminar(&self, id_fisico: &str) -> AppResult<bool> {
        let ruta = self.ruta_entrada(id_fisico)?;
        match fs::remove_file(&ruta) {
            Ok(()) => Ok(true),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(_) => Err(VXPMError::AlmacenIo),
        }
    }
}

#[cfg(unix)]
fn aplicar_permisos_privados(archivo: &fs::File) -> AppResult<()> {
    use std::os::unix::fs::PermissionsExt as _;
    let perms = fs::Permissions::from_mode(0o600);
    archivo
        .set_permissions(perms)
        .map_err(|_| VXPMError::AlmacenIo)
}

#[cfg(not(unix))]
// ARQ-08: la firma se comparte con Unix; en Windows no hay permisos POSIX que aplicar.
#[allow(clippy::unnecessary_wraps)]
fn aplicar_permisos_privados(_archivo: &fs::File) -> AppResult<()> {
    Ok(())
}

/// Almacén clave-valor cifrado con AEAD (`SEC-06`).
///
/// La [`ClaveAead`] maestra se obtiene del Keystore / Keychain / DPAPI-Keyring de la plataforma.
pub struct SecureDataStore<B: AlmacenBytes> {
    backend: B,
    clave_maestra: ClaveAead,
}

impl<B: AlmacenBytes> SecureDataStore<B> {
    /// Crea una instancia sobre el backend indicado con la clave maestra suministrada.
    #[must_use]
    pub const fn nuevo(backend: B, clave_maestra: ClaveAead) -> Self {
        Self {
            backend,
            clave_maestra,
        }
    }

    /// Cifra y guarda `valor` bajo `clave` usando un *nonce* fresco de 192 bits.
    pub fn guardar(&self, clave: &str, valor: &[u8]) -> AppResult<()> {
        validar_clave(clave)?;
        let id_fisico = id_fisico_para(clave);
        let aad = construir_aad(clave)?;
        let nonce = NonceAead::generar()?;
        let cifrado = Aead::seal(&self.clave_maestra, &nonce, valor, &aad)?;

        let mut registro = Vec::with_capacity(MAGIC_V1.len() + LONGITUD_NONCE_AEAD + cifrado.len());
        registro.extend_from_slice(MAGIC_V1);
        registro.extend_from_slice(nonce.como_bytes());
        registro.extend_from_slice(&cifrado);
        self.backend.escribir(&id_fisico, &registro)
    }

    /// Lee, verifica integridad y descifra el valor asociado a `clave`.
    pub fn obtener(&self, clave: &str) -> AppResult<Option<Vec<u8>>> {
        validar_clave(clave)?;
        let id_fisico = id_fisico_para(clave);
        let Some(registro) = self.backend.leer(&id_fisico)? else {
            return Ok(None);
        };
        if registro.len() < LONGITUD_MIN_REGISTRO || !registro.starts_with(MAGIC_V1) {
            return Err(VXPMError::AlmacenFormatoInvalido);
        }
        let inicio_nonce = MAGIC_V1.len();
        let fin_nonce = inicio_nonce + LONGITUD_NONCE_AEAD;
        let nonce = NonceAead::desde_slice(&registro[inicio_nonce..fin_nonce])?;
        let aad = construir_aad(clave)?;
        let plano = Aead::open(&self.clave_maestra, &nonce, &registro[fin_nonce..], &aad)?;
        Ok(Some(plano))
    }

    /// Elimina una entrada cifrada; devuelve `true` si existía.
    pub fn eliminar(&self, clave: &str) -> AppResult<bool> {
        validar_clave(clave)?;
        let id_fisico = id_fisico_para(clave);
        self.backend.eliminar(&id_fisico)
    }

    /// Guarda una cadena UTF-8 cifrada.
    pub fn guardar_texto(&self, clave: &str, valor: &str) -> AppResult<()> {
        self.guardar(clave, valor.as_bytes())
    }

    /// Obtiene y decodifica una cadena UTF-8 cifrada.
    pub fn obtener_texto(&self, clave: &str) -> AppResult<Option<String>> {
        let Some(bytes) = self.obtener(clave)? else {
            return Ok(None);
        };
        String::from_utf8(bytes)
            .map(Some)
            .map_err(|_| VXPMError::AlmacenFormatoInvalido)
    }
}

fn validar_clave(clave: &str) -> AppResult<()> {
    if clave.is_empty() {
        return Err(VXPMError::CampoVacio {
            campo: "clave de almacén".to_owned(),
        });
    }
    if clave.len() > LONGITUD_MAX_CLAVE {
        return Err(VXPMError::CampoDemasiadoLargo {
            campo: "clave de almacén".to_owned(),
            maximo: LONGITUD_MAX_CLAVE,
        });
    }
    Ok(())
}

fn id_fisico_para(clave: &str) -> String {
    hash_con_dominio(DOMINIO_ARCHIVO, clave.as_bytes()).a_hex()
}

fn construir_aad(clave: &str) -> AppResult<Vec<u8>> {
    let len = u32::try_from(clave.len()).map_err(|_| VXPMError::AlmacenFormatoInvalido)?;
    let mut aad = Vec::with_capacity(PREFIJO_AAD_V1.len() + 4 + clave.len());
    aad.extend_from_slice(PREFIJO_AAD_V1);
    aad.extend_from_slice(&len.to_be_bytes());
    aad.extend_from_slice(clave.as_bytes());
    Ok(aad)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// `test:SEC-06` — archivo en disco ilegible (sin texto plano ni nombre de clave) y anti-tamper.
    #[test]
    fn archivo_en_disco_ilegible_y_detecta_manipulacion() {
        let dir = tempfile::tempdir().unwrap();
        let clave_bytes = [0x42u8; 32];
        let store = SecureDataStore::nuevo(
            AlmacenArchivo::nuevo(dir.path()).unwrap(),
            ClaveAead::desde_bytes(clave_bytes),
        );

        let clave_logica = "rol_activo_dispositivo";
        let secreto = "Principal:local-habana-vieja-991";
        store.guardar_texto(clave_logica, secreto).unwrap();
        assert_eq!(
            store.obtener_texto(clave_logica).unwrap().as_deref(),
            Some(secreto)
        );

        // Inspeccionar los archivos físicos en disco: ni la clave ni el valor aparecen en claro.
        let entradas: Vec<PathBuf> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        assert_eq!(entradas.len(), 1);
        let ruta = &entradas[0];
        let nombre = ruta.file_name().unwrap().to_string_lossy();
        assert!(!nombre.contains(clave_logica));

        let crudo = fs::read(ruta).unwrap();
        assert!(!crudo
            .windows(secreto.len())
            .any(|w| w == secreto.as_bytes()));
        assert!(!crudo
            .windows(clave_logica.len())
            .any(|w| w == clave_logica.as_bytes()));

        // Otra clave maestra no puede descifrar.
        let store_ajeno = SecureDataStore::nuevo(
            AlmacenArchivo::nuevo(dir.path()).unwrap(),
            ClaveAead::desde_bytes([0x99u8; 32]),
        );
        assert_eq!(
            store_ajeno.obtener_texto(clave_logica),
            Err(VXPMError::CriptoDescifrado)
        );

        // Intercambiar el archivo hacia otra clave lógica falla por AAD.
        let otro_id = id_fisico_para("otra_clave");
        fs::write(dir.path().join(format!("{otro_id}.mvx")), &crudo).unwrap();
        assert_eq!(
            store.obtener_texto("otra_clave"),
            Err(VXPMError::CriptoDescifrado)
        );

        // Truncar archivo falla con error de formato.
        fs::write(ruta, &crudo[..10]).unwrap();
        assert_eq!(
            store.obtener_texto(clave_logica),
            Err(VXPMError::AlmacenFormatoInvalido)
        );
    }

    #[test]
    fn memoria_roundtrip_y_eliminacion() {
        let store = SecureDataStore::nuevo(AlmacenMemoria::nuevo(), ClaveAead::generar().unwrap());
        assert_eq!(store.obtener("k").unwrap(), None);
        store.guardar("k", b"datos").unwrap();
        assert_eq!(
            store.obtener("k").unwrap().as_deref(),
            Some(b"datos".as_slice())
        );
        assert!(store.eliminar("k").unwrap());
        assert!(!store.eliminar("k").unwrap());
        assert_eq!(store.obtener("k").unwrap(), None);
    }
}
