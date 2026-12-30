//! Contratos MIT compartidos por el servidor, Web, Desktop y VXP-M.
//!
//! Este crate no contiene persistencia ni modelos heredados. Los aliases
//! específicos de una superficie se adaptan fuera de él.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// Escala decimal exacta de las cantidades físicas (`DB-03`).
pub const ESCALA_CANTIDAD: u32 = 3;
/// Milésimas contenidas en una unidad entera.
pub const FACTOR_CANTIDAD: i64 = 1_000;

/// Error de una conversión o operación de cantidad que no puede ser exacta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CantidadError {
    Desbordamiento,
    FraccionNoRepresentable { milesimas: i64 },
}

impl std::fmt::Display for CantidadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Desbordamiento => f.write_str("la operación excede el rango numérico"),
            Self::FraccionNoRepresentable { milesimas } => write!(
                f,
                "la cantidad {milesimas} milésimas no cabe en un entero sin perder fracción"
            ),
        }
    }
}

impl std::error::Error for CantidadError {}

/// Convierte unidades enteras a milésimas sin redondeo ni overflow.
pub fn entero_a_milesimas(unidades: i64) -> Result<i64, CantidadError> {
    unidades
        .checked_mul(FACTOR_CANTIDAD)
        .ok_or(CantidadError::Desbordamiento)
}

/// Convierte milésimas a unidades enteras solamente si no hay fracción residual.
pub fn milesimas_a_entero(milesimas: i64) -> Result<i64, CantidadError> {
    if milesimas % FACTOR_CANTIDAD != 0 {
        return Err(CantidadError::FraccionNoRepresentable { milesimas });
    }
    Ok(milesimas / FACTOR_CANTIDAD)
}

/// Calcula `centavos × cantidad_milesimas / 1000` con redondeo half-up.
///
/// El cálculo usa `i128` para no perder precisión antes del redondeo y rechaza
/// cualquier resultado fuera de `i64`. El signo se conserva; en un empate exacto
/// se aleja de cero, igual que el núcleo heredado.
pub fn subtotal_centavos(
    centavos: i64,
    cantidad_milesimas: i64,
) -> Result<i64, CantidadError> {
    let producto = i128::from(centavos)
        .checked_mul(i128::from(cantidad_milesimas))
        .ok_or(CantidadError::Desbordamiento)?;
    let negativo = (producto < 0) ^ (i128::from(FACTOR_CANTIDAD) < 0);
    let numerador = producto.unsigned_abs();
    let divisor = i128::from(FACTOR_CANTIDAD) as u128;
    let cociente = numerador / divisor;
    let resto = numerador % divisor;
    let magnitude = if resto >= divisor - resto {
        cociente.checked_add(1).ok_or(CantidadError::Desbordamiento)?
    } else {
        cociente
    };
    if magnitude == 0 {
        return Ok(0);
    }
    let signo = if negativo { -1i128 } else { 1i128 };
    let resultado = i128::try_from(magnitude)
        .map_err(|_| CantidadError::Desbordamiento)?
        .checked_mul(signo)
        .ok_or(CantidadError::Desbordamiento)?;
    i64::try_from(resultado).map_err(|_| CantidadError::Desbordamiento)
}

/// Rol comercial de un usuario de VXP.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Admin,
    Manager,
    Operator,
    Reader,
}

/// Módulos comerciales que un administrador puede conceder a cada usuario.
///
/// El rol conserva su significado comercial, pero ya no es la única fuente de
/// autorización: un override puede conceder o retirar módulos sin cambiar el rol
/// persistido en la base de datos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Permission {
    /// Usuarios, sucursales, auditoría, respaldos y configuración del negocio.
    Administration,
    /// Catálogo, clientes, inventario y demás operaciones de gestión.
    Management,
    /// Punto de venta y operaciones comerciales de ventas.
    Sales,
    /// Consultas, reportes y monitoreo operativo.
    Monitoring,
}

impl Permission {
    pub const ALL: [Self; 4] = [
        Self::Administration,
        Self::Management,
        Self::Sales,
        Self::Monitoring,
    ];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Administration => "administration",
            Self::Management => "management",
            Self::Sales => "sales",
            Self::Monitoring => "monitoring",
        }
    }

    /// Parsea únicamente el código canónico (sin distinguir mayúsculas).
    /// Los alias legacy propios de VXP-M se adaptan en `vxpm-core`, sin
    /// ampliar accidentalmente la autorización del servidor.
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "administration" => Some(Self::Administration),
            "management" => Some(Self::Management),
            "sales" => Some(Self::Sales),
            "monitoring" => Some(Self::Monitoring),
            _ => None,
        }
    }
}

impl Role {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "admin" => Some(Self::Admin),
            "manager" => Some(Self::Manager),
            "operator" => Some(Self::Operator),
            "reader" => Some(Self::Reader),
            _ => None,
        }
    }

    /// Permisos heredados cuando el usuario no tiene un override explícito.
    /// `NULL` en SQLite significa "heredar"; `[]` significa "ninguno".
    #[must_use]
    pub fn permissions(self) -> BTreeSet<Permission> {
        let allowed = match self {
            Self::Admin => Permission::ALL.to_vec(),
            Self::Manager => vec![
                Permission::Management,
                Permission::Sales,
                Permission::Monitoring,
            ],
            Self::Operator => vec![Permission::Sales, Permission::Monitoring],
            Self::Reader => vec![Permission::Monitoring],
        };
        allowed.into_iter().collect()
    }

    #[must_use]
    pub const fn can_manage_catalog(self) -> bool {
        matches!(self, Self::Admin | Self::Manager)
    }

    #[must_use]
    pub const fn can_manage_stock(self) -> bool {
        matches!(self, Self::Admin | Self::Manager | Self::Operator)
    }

    #[must_use]
    pub const fn can_manage_sales(self) -> bool {
        matches!(self, Self::Admin | Self::Manager | Self::Operator)
    }

    #[must_use]
    pub const fn can_manage_customers(self) -> bool {
        matches!(self, Self::Admin | Self::Manager)
    }

    #[must_use]
    pub const fn can_cancel_sales(self) -> bool {
        matches!(self, Self::Admin | Self::Manager)
    }

    #[must_use]
    pub const fn can_manage_users(self) -> bool {
        matches!(self, Self::Admin)
    }

    #[must_use]
    pub const fn can_write(self) -> bool {
        self != Self::Reader
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cantidades_conservan_fracciones_y_redondean_solo_el_subtotal() {
        assert_eq!(entero_a_milesimas(2).unwrap(), 2_000);
        assert_eq!(milesimas_a_entero(2_000).unwrap(), 2);
        assert!(milesimas_a_entero(1_250).is_err());
        assert!(entero_a_milesimas(i64::MAX).is_err());
        assert_eq!(subtotal_centavos(100, 1_250).unwrap(), 125);
        assert_eq!(subtotal_centavos(100, 5).unwrap(), 1);
        assert_eq!(subtotal_centavos(100, -5).unwrap(), -1);
        assert_eq!(subtotal_centavos(100, 333).unwrap(), 33);
    }

    #[test]
    fn roles_comparten_permisos_y_codigos() {
        assert_eq!(Role::Admin.permissions(), Permission::ALL.into_iter().collect());
        assert_eq!(
            Role::Manager.permissions(),
            [Permission::Management, Permission::Sales, Permission::Monitoring]
                .into_iter()
                .collect()
        );
        assert_eq!(Permission::parse("sales"), Some(Permission::Sales));
        assert_eq!(Permission::parse("SALES"), Some(Permission::Sales));
        assert_eq!(Permission::parse("VENTAS"), None);
        assert_eq!(Permission::parse("ventas"), None);
        assert_eq!(Permission::parse("desconocido"), None);
        assert_eq!(Role::parse("manager"), Some(Role::Manager));
    }
}
