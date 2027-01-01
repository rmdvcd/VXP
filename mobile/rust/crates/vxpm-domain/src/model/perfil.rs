// DB-11, DB-12, MOD-10, MOD-11, SEC-07
//! Perfil único del dispositivo y cuentas de cobro del negocio (`Transfermóvil` / `EnZona`).
//!
//! Nota PCI (`ipv-pos.md` §8.6): `TarjetaCobro` almacena únicamente tarjetas destino del
//! **negocio** para generar QR de cobro por transferencia, jamás tarjetas de clientes.

use std::fmt;

use serde::{Deserialize, Serialize};
use vxpm_core::{AppResult, EntidadId, LocalId, ModoUso, Rol};

use crate::validacion::{
    texto_opcional, texto_requerido, validar_ci_cubano, validar_tarjeta_cobro,
    validar_telefono_cuba,
};

const MAX_NOMBRE: usize = 80;
const MAX_NEGOCIO: usize = 120;
const MAX_ETIQUETA: usize = 60;
const MAX_RUTA_LOGO: usize = 256;

/// Perfil de usuario y negocio (fila única `id = 1` por dispositivo, `DB-11`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Perfil {
    nombre: String,
    apellidos: String,
    ci: Option<String>,
    telefono: Option<String>,
    nombre_negocio: String,
    logo_path: Option<String>,
    tarjeta_pago_id: Option<EntidadId>,
    telefono_pago_id: Option<EntidadId>,
    rol: Rol,
    modo_uso: ModoUso,
}

impl Perfil {
    /// Construye y valida el perfil del dispositivo.
    #[allow(clippy::too_many_arguments)]
    pub fn nuevo(
        nombre: &str,
        apellidos: &str,
        ci: Option<&str>,
        telefono: Option<&str>,
        nombre_negocio: &str,
        logo_path: Option<&str>,
        tarjeta_pago_id: Option<EntidadId>,
        telefono_pago_id: Option<EntidadId>,
        rol: Rol,
        modo_uso: ModoUso,
    ) -> AppResult<Self> {
        let ci_val = match ci.map(str::trim).filter(|s| !s.is_empty()) {
            Some(v) => Some(validar_ci_cubano(v)?),
            None => None,
        };
        let tel_val = match telefono.map(str::trim).filter(|s| !s.is_empty()) {
            Some(v) => Some(validar_telefono_cuba(v)?),
            None => None,
        };
        Ok(Self {
            nombre: texto_requerido(nombre, "nombre", MAX_NOMBRE)?,
            apellidos: texto_requerido(apellidos, "apellidos", MAX_NOMBRE)?,
            ci: ci_val,
            telefono: tel_val,
            nombre_negocio: texto_requerido(nombre_negocio, "nombre del negocio", MAX_NEGOCIO)?,
            logo_path: texto_opcional(logo_path, "ruta del logo", MAX_RUTA_LOGO)?,
            tarjeta_pago_id,
            telefono_pago_id,
            rol,
            modo_uso,
        })
    }

    /// Nombre del titular/operador.
    #[must_use]
    pub fn nombre(&self) -> &str {
        &self.nombre
    }

    /// Apellidos del titular/operador.
    #[must_use]
    pub fn apellidos(&self) -> &str {
        &self.apellidos
    }

    /// Carnet de identidad opcional (11 dígitos).
    #[must_use]
    pub fn ci(&self) -> Option<&str> {
        self.ci.as_deref()
    }

    /// Teléfono opcional normalizado (`+53XXXXXXXX`).
    #[must_use]
    pub fn telefono(&self) -> Option<&str> {
        self.telefono.as_deref()
    }

    /// Nombre comercial del negocio.
    #[must_use]
    pub fn nombre_negocio(&self) -> &str {
        &self.nombre_negocio
    }

    /// Ruta local opcional al logotipo.
    #[must_use]
    pub fn logo_path(&self) -> Option<&str> {
        self.logo_path.as_deref()
    }

    /// Tarjeta de cobro predeterminada.
    #[must_use]
    pub const fn tarjeta_pago_id(&self) -> Option<&EntidadId> {
        self.tarjeta_pago_id.as_ref()
    }

    /// Teléfono de cobro predeterminado.
    #[must_use]
    pub const fn telefono_pago_id(&self) -> Option<&EntidadId> {
        self.telefono_pago_id.as_ref()
    }

    /// Rol persistido en runtime (`ARQ-12`).
    #[must_use]
    pub const fn rol(&self) -> Rol {
        self.rol
    }

    /// Modo de uso (`MonoUsuario` o `Multiusuario`, `ARQ-13`).
    #[must_use]
    pub const fn modo_uso(&self) -> ModoUso {
        self.modo_uso
    }

    /// Migra el perfil de `MonoUsuario` a `Multiusuario` como `Principal` sin perder datos (`USR-05`).
    #[must_use]
    pub fn migrar_a_multiusuario_principal(&self) -> Self {
        let mut copia = self.clone();
        copia.rol = Rol::Principal;
        copia.modo_uso = ModoUso::Multiusuario;
        copia
    }
}

/// Tarjeta destino del negocio para cobro electrónico (`DB-12`). Redacta el número en `Debug`.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TarjetaCobro {
    id: EntidadId,
    local_id: LocalId,
    numero: String,
    etiqueta: String,
}

impl TarjetaCobro {
    /// Crea una tarjeta de cobro validando 16 dígitos numéricos.
    pub fn nuevo(
        id: EntidadId,
        local_id: LocalId,
        numero: &str,
        etiqueta: &str,
    ) -> AppResult<Self> {
        Ok(Self {
            id,
            local_id,
            numero: validar_tarjeta_cobro(numero)?,
            etiqueta: texto_requerido(etiqueta, "etiqueta de tarjeta", MAX_ETIQUETA)?,
        })
    }

    /// Identificador de la tarjeta.
    #[must_use]
    pub const fn id(&self) -> &EntidadId {
        &self.id
    }

    /// Local propietario.
    #[must_use]
    pub const fn local_id(&self) -> &LocalId {
        &self.local_id
    }

    /// Número normalizado de 16 dígitos (usar solo al generar QR de cobro).
    #[must_use]
    pub fn numero(&self) -> &str {
        &self.numero
    }

    /// Versión enmascarada segura para listas y trazas (`****-****-****-1234`).
    #[must_use]
    pub fn enmascarada(&self) -> String {
        let ultimos = &self.numero[self.numero.len().saturating_sub(4)..];
        format!("****-****-****-{ultimos}")
    }

    /// Etiqueta descriptiva (ej. `BANDEC CUP`).
    #[must_use]
    pub fn etiqueta(&self) -> &str {
        &self.etiqueta
    }
}

impl fmt::Debug for TarjetaCobro {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TarjetaCobro")
            .field("id", &self.id)
            .field("local_id", &self.local_id)
            .field("numero", &self.enmascarada())
            .field("etiqueta", &self.etiqueta)
            .finish()
    }
}

/// Teléfono de confirmación/cobro electrónico del negocio (`DB-12`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TelefonoCobro {
    id: EntidadId,
    local_id: LocalId,
    numero: String,
    etiqueta: String,
}

impl TelefonoCobro {
    /// Crea un teléfono de cobro cubano (`+53XXXXXXXX`).
    pub fn nuevo(
        id: EntidadId,
        local_id: LocalId,
        numero: &str,
        etiqueta: &str,
    ) -> AppResult<Self> {
        Ok(Self {
            id,
            local_id,
            numero: validar_telefono_cuba(numero)?,
            etiqueta: texto_requerido(etiqueta, "etiqueta de teléfono", MAX_ETIQUETA)?,
        })
    }

    /// Identificador del teléfono.
    #[must_use]
    pub const fn id(&self) -> &EntidadId {
        &self.id
    }

    /// Local propietario.
    #[must_use]
    pub const fn local_id(&self) -> &LocalId {
        &self.local_id
    }

    /// Número normalizado (`+53XXXXXXXX`).
    #[must_use]
    pub fn numero(&self) -> &str {
        &self.numero
    }

    /// Etiqueta descriptiva.
    #[must_use]
    pub fn etiqueta(&self) -> &str {
        &self.etiqueta
    }
}
