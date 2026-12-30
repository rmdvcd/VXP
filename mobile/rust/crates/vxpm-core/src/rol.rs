// ARQ-11, ARQ-12, ARQ-13, RUST-01, USR-01..04
//! Roles en runtime y modos de uso de `VXPM`.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::error::{AppResult, VXPMError};

/// Permiso canónico de `vxp-core`, compartido por servidor, Web, Desktop y
/// VXP-M. El alias conserva el nombre usado por los crates móviles sin
/// duplicar el modelo ni sus códigos.
pub use vxp_contracts::Permission as PermisoOperativo;
/// Nombre canónico para nuevas integraciones Rust.
pub use vxp_contracts::{Permission, Role};

/// Adapta los alias legacy de VXP-M al permiso canónico de `vxp-core`.
///
/// Este parser pertenece exclusivamente a la frontera de migración móvil. El
/// servidor usa `Permission::parse` y no acepta estos alias adicionales.
pub fn parsear_permiso(valor: &str) -> Option<PermisoOperativo> {
    let canonico = match valor.trim().to_lowercase().as_str() {
        "administration" | "administrador" | "administracion" | "administración" => {
            "administration"
        }
        "management" | "gestion" | "gestión" | "stock" | "inventario" | "clientes" => {
            "management"
        }
        "sales" | "ventas" | "vender" | "turno" | "caja" => "sales",
        "monitoring" | "monitoreo" | "reportes" => "monitoring",
        _ => return None,
    };
    PermisoOperativo::parse(canonico)
}

/// Normaliza y deduplica códigos sin aceptar permisos arbitrarios.
pub fn normalizar_permisos(valores: &[String]) -> AppResult<Vec<String>> {
    let mut normalizados = Vec::new();
    for valor in valores {
        let permiso = parsear_permiso(valor).ok_or_else(|| {
            VXPMError::PermisoOperativoInvalido {
                permiso: valor.clone(),
            }
        })?;
        let codigo = permiso.as_str().to_owned();
        if !normalizados.contains(&codigo) {
            normalizados.push(codigo);
        }
    }
    Ok(normalizados)
}

/// Rol comercial usado únicamente para derivar los defaults de VXP-M.
///
/// No equivale a la sesión ni sustituye los overrides firmados: `Principal`
/// hereda la base `Admin` y `Secundaria`, la base `Manager`.
#[must_use]
pub const fn rol_comercial_base(rol: Rol) -> vxp_contracts::Role {
    match rol {
        Rol::Principal => vxp_contracts::Role::Admin,
        Rol::Secundaria => vxp_contracts::Role::Manager,
    }
}

/// Defaults compartidos con `vxp-core`; una asignación explícita posterior
/// reemplaza esta lista, incluso si es vacía.
#[must_use]
pub fn permisos_por_rol(rol: Rol) -> Vec<String> {
    rol_comercial_base(rol)
        .permissions()
        .into_iter()
        .map(|permiso| permiso.as_str().to_owned())
        .collect()
}

#[must_use]
pub fn permiso_habilitado(
    _rol: Rol,
    permisos: &[String],
    permiso: PermisoOperativo,
) -> bool {
    // El rol define los defaults cuando no existe configuración, pero una
    // lista explícita (incluida `[]`) siempre es la fuente efectiva.
    permisos
        .iter()
        .any(|valor| parsear_permiso(valor) == Some(permiso))
}

/// Rol del dispositivo decidido en runtime (mismo binario en las 3 plataformas, `ARQ-11`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Rol {
    /// Dueño del negocio: autoridad de BD, licencia, respaldo, locales y empleados (`USR-03`).
    Principal,
    /// Empleado: opera en su local asignado y envía comandos al principal (`USR-04`).
    Secundaria,
}

impl Rol {
    /// Etiqueta legible en español (Cuba).
    #[must_use]
    pub const fn etiqueta(self) -> &'static str {
        match self {
            Self::Principal => "Principal (dueño)",
            Self::Secundaria => "Secundaria (empleado)",
        }
    }

    /// Indica si el rol puede administrar licencia, respaldos, locales y empleados.
    #[must_use]
    pub const fn puede_administrar(self) -> bool {
        matches!(self, Self::Principal)
    }

    /// Exige rol [`Rol::Principal`], devolviendo [`VXPMError::PermisoDenegado`] en caso contrario.
    pub fn exigir_principal(self) -> AppResult<()> {
        match self {
            Self::Principal => Ok(()),
            Self::Secundaria => Err(VXPMError::PermisoDenegado {
                rol: self.etiqueta().to_owned(),
            }),
        }
    }
}

impl fmt::Display for Rol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.etiqueta())
    }
}

/// Modo de operación del negocio (`ARQ-13`, `USR-01`, `USR-02`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ModoUso {
    /// Un solo dispositivo completamente offline, sin sincronización.
    MonoUsuario,
    /// Dispositivo principal más N secundarias vinculadas.
    Multiusuario,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permisos_de_rol() {
        assert!(Rol::Principal.puede_administrar());
        assert!(Rol::Principal.exigir_principal().is_ok());
        assert!(!Rol::Secundaria.puede_administrar());
        assert!(matches!(
            Rol::Secundaria.exigir_principal(),
            Err(VXPMError::PermisoDenegado { .. })
        ));
    }

    #[test]
    fn normaliza_los_cuatro_modulos_y_aliases_legacy() {
        let valores = vec![
            "VENTAS".to_owned(),
            "sales".to_owned(),
            "TURNO".to_owned(),
            "STOCK".to_owned(),
            "REPORTES".to_owned(),
            "ADMINISTRACION".to_owned(),
        ];
        assert_eq!(
            normalizar_permisos(&valores).unwrap(),
            vec![
                "sales".to_owned(),
                "management".to_owned(),
                "monitoring".to_owned(),
                "administration".to_owned(),
            ]
        );
        assert!(normalizar_permisos(&[]).unwrap().is_empty());
        assert!(normalizar_permisos(&["desconocido".to_owned()]).is_err());
    }

    #[test]
    fn reutiliza_el_contrato_de_permisos_de_vxp_core() {
        let canonicos: [PermisoOperativo; 4] = Permission::ALL;
        assert_eq!(canonicos[0], Permission::Administration);
        assert_eq!(parsear_permiso("GESTIÓN"), Some(Permission::Management));
        assert_eq!(parsear_permiso("TURNO"), Some(Permission::Sales));
        assert_eq!(parsear_permiso("REPORTES"), Some(Permission::Monitoring));
        assert_eq!(Permission::Sales.as_str(), "sales");
        assert_eq!(rol_comercial_base(Rol::Principal), vxp_contracts::Role::Admin);
        assert_eq!(rol_comercial_base(Rol::Secundaria), vxp_contracts::Role::Manager);
        assert_eq!(
            permisos_por_rol(Rol::Secundaria),
            vxp_contracts::Role::Manager
                .permissions()
                .into_iter()
                .map(|permiso| permiso.as_str().to_owned())
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn una_lista_vacia_no_concede_acceso_a_ningun_rol() {
        assert!(!permiso_habilitado(Rol::Secundaria, &[], PermisoOperativo::Sales));
        assert!(!permiso_habilitado(Rol::Principal, &[], PermisoOperativo::Administration));
        assert!(permiso_habilitado(
            Rol::Principal,
            &["VENTAS".to_owned()],
            PermisoOperativo::Sales
        ));
        assert!(!permiso_habilitado(
            Rol::Principal,
            &["desconocido".to_owned()],
            PermisoOperativo::Sales
        ));
        assert!(permiso_habilitado(
            Rol::Principal,
            &permisos_por_rol(Rol::Principal),
            PermisoOperativo::Administration
        ));
        assert_eq!(permisos_por_rol(Rol::Secundaria).len(), 3);
    }
}
