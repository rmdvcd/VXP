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
pub fn subtotal_centavos(centavos: i64, cantidad_milesimas: i64) -> Result<i64, CantidadError> {
    let producto = i128::from(centavos)
        .checked_mul(i128::from(cantidad_milesimas))
        .ok_or(CantidadError::Desbordamiento)?;
    let negativo = (producto < 0) ^ (i128::from(FACTOR_CANTIDAD) < 0);
    let numerador = producto.unsigned_abs();
    let divisor = i128::from(FACTOR_CANTIDAD) as u128;
    let cociente = numerador / divisor;
    let resto = numerador % divisor;
    let magnitude = if resto >= divisor - resto {
        cociente
            .checked_add(1)
            .ok_or(CantidadError::Desbordamiento)?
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

/// Permiso granular de la matriz de roles de VXP.
///
/// Los cuatro `Permission` legacy se conservan para no invalidar sesiones y
/// overrides guardados. Las APIs nuevas utilizan `Capability`, que distingue
/// lectura de escritura y cada operación de la matriz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    PanelRead,
    InventoryRead,
    MovementsRead,
    ProductsWrite,
    ProductsTrash,
    ProductsPurge,
    StockWrite,
    StockClear,
    SalesWrite,
    StockAdjust,
    MovementsWrite,
    MovementsPurge,
    CashRead,
    CashWrite,
    CashReopen,
    PriceHistoryRead,
    ReportsRead,
    AccountingRead,
    AccountingWrite,
    FxManage,
    CustomersRead,
    CustomersWrite,
    CostSheetsRead,
    CostSheetsWrite,
    UsersManage,
    SettingsManage,
    SystemHealthRead,
    AuditRead,
    BackupCreate,
    BackupRestore,
    LicenseManage,
    LicenseDelete,
}

impl Capability {
    pub const ALL: [Self; 32] = [
        Self::PanelRead,
        Self::InventoryRead,
        Self::MovementsRead,
        Self::ProductsWrite,
        Self::ProductsTrash,
        Self::ProductsPurge,
        Self::StockWrite,
        Self::StockClear,
        Self::SalesWrite,
        Self::StockAdjust,
        Self::MovementsWrite,
        Self::MovementsPurge,
        Self::CashRead,
        Self::CashWrite,
        Self::CashReopen,
        Self::PriceHistoryRead,
        Self::ReportsRead,
        Self::AccountingRead,
        Self::AccountingWrite,
        Self::FxManage,
        Self::CustomersRead,
        Self::CustomersWrite,
        Self::CostSheetsRead,
        Self::CostSheetsWrite,
        Self::UsersManage,
        Self::SettingsManage,
        Self::SystemHealthRead,
        Self::AuditRead,
        Self::BackupCreate,
        Self::BackupRestore,
        Self::LicenseManage,
        Self::LicenseDelete,
    ];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PanelRead => "panel_read",
            Self::InventoryRead => "inventory_read",
            Self::MovementsRead => "movements_read",
            Self::ProductsWrite => "products_write",
            Self::ProductsTrash => "products_trash",
            Self::ProductsPurge => "products_purge",
            Self::StockWrite => "stock_write",
            Self::StockClear => "stock_clear",
            Self::SalesWrite => "sales_write",
            Self::StockAdjust => "stock_adjust",
            Self::MovementsWrite => "movements_write",
            Self::MovementsPurge => "movements_purge",
            Self::CashRead => "cash_read",
            Self::CashWrite => "cash_write",
            Self::CashReopen => "cash_reopen",
            Self::PriceHistoryRead => "price_history_read",
            Self::ReportsRead => "reports_read",
            Self::AccountingRead => "accounting_read",
            Self::AccountingWrite => "accounting_write",
            Self::FxManage => "fx_manage",
            Self::CustomersRead => "customers_read",
            Self::CustomersWrite => "customers_write",
            Self::CostSheetsRead => "cost_sheets_read",
            Self::CostSheetsWrite => "cost_sheets_write",
            Self::UsersManage => "users_manage",
            Self::SettingsManage => "settings_manage",
            Self::SystemHealthRead => "system_health_read",
            Self::AuditRead => "audit_read",
            Self::BackupCreate => "backup_create",
            Self::BackupRestore => "backup_restore",
            Self::LicenseManage => "license_manage",
            Self::LicenseDelete => "license_delete",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|capability| capability.as_str() == value.trim().to_ascii_lowercase())
    }
}

/// Rol comercial de un usuario de VXP.
///
/// `Manager`, `Operator` y `Reader` son roles legacy aceptados para no
/// invalidar bases existentes. Los ocho roles de la matriz son `Admin`,
/// `Jefe`, `Supervisor`, `Economico`, `Contador`, `Auditor`, `Almacenero` y
/// `Vendedor`; la interfaz de altas solo ofrece esos ocho.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Admin,
    Jefe,
    Supervisor,
    Economico,
    Contador,
    Auditor,
    Almacenero,
    Vendedor,
    /// Legacy: equivale a los permisos comerciales amplios anteriores.
    Manager,
    /// Legacy: equivale al operador comercial anterior.
    Operator,
    /// Legacy: equivale al lector comercial anterior.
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
    /// Código canónico persistido en SQLite y serializado por la API.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::Jefe => "jefe",
            Self::Supervisor => "supervisor",
            Self::Economico => "economico",
            Self::Contador => "contador",
            Self::Auditor => "auditor",
            Self::Almacenero => "almacenero",
            Self::Vendedor => "vendedor",
            Self::Manager => "manager",
            Self::Operator => "operator",
            Self::Reader => "reader",
        }
    }

    /// Ocho roles de la matriz ofrecidos en la interfaz.
    pub const CANONICAL: [Self; 8] = [
        Self::Admin,
        Self::Jefe,
        Self::Supervisor,
        Self::Economico,
        Self::Contador,
        Self::Auditor,
        Self::Almacenero,
        Self::Vendedor,
    ];

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "admin" => Some(Self::Admin),
            "jefe" => Some(Self::Jefe),
            "supervisor" => Some(Self::Supervisor),
            "economico" => Some(Self::Economico),
            "contador" => Some(Self::Contador),
            "auditor" => Some(Self::Auditor),
            "almacenero" => Some(Self::Almacenero),
            "vendedor" => Some(Self::Vendedor),
            // Estos códigos se conservan únicamente para bases y clientes legacy.
            // Los alias en español pertenecen exclusivamente al adaptador VXP-M.
            "manager" => Some(Self::Manager),
            "operator" => Some(Self::Operator),
            "reader" => Some(Self::Reader),
            _ => None,
        }
    }

    #[must_use]
    pub const fn is_legacy(self) -> bool {
        matches!(self, Self::Manager | Self::Operator | Self::Reader)
    }

    /// longitud del PIN nuevo; las contraseñas legacy se admiten aparte.
    #[must_use]
    pub const fn pin_digits(self) -> u8 {
        match self {
            Self::Admin | Self::Jefe => 6,
            _ => 4,
        }
    }

    /// Permisos legacy Effective. Los roles nuevos se derivan de sus
    /// capacidades para que los clientes antiguos sigan recibiendo un array
    /// válido, sin conceder el permiso umbrella Administration a Jefe.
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
            _ => legacy_permissions_for_capabilities(&self.capabilities()),
        };
        allowed.into_iter().collect()
    }

    /// Defaults de la matriz. Los roles legacy conservan una proyección de
    /// sus permisos comerciales anteriores; los overrides se resuelven en
    /// `vxp-server::auth`.
    #[must_use]
    pub fn capabilities(self) -> BTreeSet<Capability> {
        let values: &[Capability] = match self {
            Self::Admin => &Capability::ALL,
            Self::Jefe => &[
                Capability::PanelRead,
                Capability::InventoryRead,
                Capability::MovementsRead,
                Capability::ProductsWrite,
                Capability::ProductsTrash,
                Capability::ProductsPurge,
                Capability::StockWrite,
                Capability::StockClear,
                Capability::SalesWrite,
                Capability::StockAdjust,
                Capability::MovementsWrite,
                Capability::MovementsPurge,
                Capability::CashRead,
                Capability::CashWrite,
                Capability::PriceHistoryRead,
                Capability::ReportsRead,
                Capability::AccountingRead,
                Capability::AccountingWrite,
                Capability::FxManage,
                Capability::CustomersRead,
                Capability::CustomersWrite,
                Capability::CostSheetsRead,
                Capability::CostSheetsWrite,
                Capability::UsersManage,
                Capability::SettingsManage,
                Capability::SystemHealthRead,
                Capability::AuditRead,
                Capability::BackupCreate,
                Capability::BackupRestore,
                Capability::LicenseManage,
            ],
            Self::Supervisor => &[
                Capability::PanelRead,
                Capability::InventoryRead,
                Capability::MovementsRead,
                Capability::ProductsWrite,
                Capability::ProductsTrash,
                Capability::StockWrite,
                Capability::SalesWrite,
                Capability::StockAdjust,
                Capability::MovementsWrite,
                Capability::CashRead,
                Capability::CashWrite,
                Capability::PriceHistoryRead,
                Capability::ReportsRead,
                Capability::AccountingRead,
                Capability::FxManage,
                Capability::CustomersRead,
                Capability::CustomersWrite,
                Capability::CostSheetsRead,
                Capability::CostSheetsWrite,
                Capability::SystemHealthRead,
                Capability::AuditRead,
            ],
            Self::Economico => &[
                Capability::PanelRead,
                Capability::InventoryRead,
                Capability::MovementsRead,
                Capability::CashRead,
                Capability::CashWrite,
                Capability::PriceHistoryRead,
                Capability::ReportsRead,
                Capability::AccountingRead,
                Capability::AccountingWrite,
                Capability::FxManage,
                Capability::CustomersRead,
                Capability::CustomersWrite,
                Capability::CostSheetsRead,
                Capability::CostSheetsWrite,
                Capability::SystemHealthRead,
                Capability::AuditRead,
            ],
            Self::Contador => &[
                Capability::PanelRead,
                Capability::InventoryRead,
                Capability::MovementsRead,
                Capability::CashRead,
                Capability::PriceHistoryRead,
                Capability::ReportsRead,
                Capability::AccountingRead,
                Capability::AccountingWrite,
                Capability::FxManage,
                Capability::CostSheetsRead,
                Capability::CostSheetsWrite,
                Capability::SystemHealthRead,
                Capability::AuditRead,
            ],
            Self::Auditor => &[
                Capability::PanelRead,
                Capability::InventoryRead,
                Capability::MovementsRead,
                Capability::CashRead,
                Capability::PriceHistoryRead,
                Capability::ReportsRead,
                Capability::AccountingRead,
                Capability::CostSheetsRead,
                Capability::SystemHealthRead,
                Capability::AuditRead,
            ],
            Self::Almacenero => &[
                Capability::PanelRead,
                Capability::InventoryRead,
                Capability::MovementsRead,
                Capability::ProductsWrite,
                Capability::ProductsTrash,
                Capability::StockWrite,
                Capability::SalesWrite,
                Capability::StockAdjust,
                Capability::MovementsWrite,
                Capability::CashRead,
                Capability::PriceHistoryRead,
                Capability::CustomersRead,
                Capability::CustomersWrite,
                Capability::CostSheetsRead,
            ],
            Self::Vendedor => &[
                Capability::PanelRead,
                Capability::InventoryRead,
                Capability::MovementsRead,
                Capability::SalesWrite,
                Capability::CustomersRead,
                Capability::CustomersWrite,
            ],
            // Proyección legacy: no se amplía con funciones nuevas al abrir
            // una sesión antigua. Admin ya tiene la matriz completa.
            Self::Manager => &[
                Capability::PanelRead,
                Capability::InventoryRead,
                Capability::MovementsRead,
                Capability::ProductsWrite,
                Capability::ProductsTrash,
                Capability::SalesWrite,
                Capability::StockAdjust,
                Capability::MovementsWrite,
                Capability::ReportsRead,
                Capability::CustomersRead,
                Capability::CustomersWrite,
            ],
            Self::Operator => &[
                Capability::PanelRead,
                Capability::InventoryRead,
                Capability::MovementsRead,
                Capability::SalesWrite,
                Capability::ReportsRead,
                Capability::CustomersRead,
            ],
            Self::Reader => &[
                Capability::PanelRead,
                Capability::InventoryRead,
                Capability::MovementsRead,
                Capability::ReportsRead,
                Capability::CustomersRead,
            ],
        };
        values.iter().copied().collect()
    }

    #[must_use]
    pub fn can_manage_catalog(self) -> bool {
        self.capabilities().contains(&Capability::ProductsWrite) || matches!(self, Self::Manager)
    }

    #[must_use]
    pub const fn can_manage_stock(self) -> bool {
        matches!(
            self,
            Self::Admin
                | Self::Manager
                | Self::Operator
                | Self::Jefe
                | Self::Supervisor
                | Self::Almacenero
        )
    }

    #[must_use]
    pub fn can_manage_sales(self) -> bool {
        self.capabilities().contains(&Capability::SalesWrite)
            || matches!(self, Self::Manager | Self::Operator)
    }

    #[must_use]
    pub fn can_manage_customers(self) -> bool {
        self.capabilities().contains(&Capability::CustomersWrite) || matches!(self, Self::Manager)
    }

    #[must_use]
    pub fn can_cancel_sales(self) -> bool {
        self.capabilities().contains(&Capability::MovementsWrite) || matches!(self, Self::Manager)
    }

    #[must_use]
    pub fn can_manage_users(self) -> bool {
        self.capabilities().contains(&Capability::UsersManage)
    }

    #[must_use]
    pub const fn can_write(self) -> bool {
        !matches!(self, Self::Reader | Self::Auditor)
    }
}

pub fn legacy_permissions_for_capabilities(capabilities: &BTreeSet<Capability>) -> Vec<Permission> {
    let mut permissions = Vec::new();
    if capabilities.iter().any(|capability| {
        matches!(
            capability,
            Capability::ProductsWrite
                | Capability::ProductsTrash
                | Capability::ProductsPurge
                | Capability::StockWrite
                | Capability::StockClear
                | Capability::StockAdjust
                | Capability::MovementsWrite
                | Capability::MovementsPurge
                | Capability::CustomersWrite
                | Capability::CostSheetsWrite
        )
    }) {
        permissions.push(Permission::Management);
    }
    if capabilities.contains(&Capability::SalesWrite) {
        permissions.push(Permission::Sales);
    }
    if capabilities.iter().any(|capability| {
        matches!(
            capability,
            Capability::PanelRead
                | Capability::InventoryRead
                | Capability::MovementsRead
                | Capability::CashRead
                | Capability::PriceHistoryRead
                | Capability::ReportsRead
                | Capability::AccountingRead
                | Capability::CustomersRead
                | Capability::CostSheetsRead
                | Capability::SystemHealthRead
                | Capability::AuditRead
        )
    }) {
        permissions.push(Permission::Monitoring);
    }
    permissions
}

/// Proyección de un override legacy al nuevo modelo granular.
pub fn capabilities_for_legacy_permissions(
    permissions: &BTreeSet<Permission>,
) -> BTreeSet<Capability> {
    let mut capabilities = BTreeSet::new();
    for permission in permissions {
        let values: &[Capability] = match permission {
            Permission::Administration => &[
                Capability::PanelRead,
                Capability::UsersManage,
                Capability::SettingsManage,
                Capability::AuditRead,
                Capability::BackupCreate,
                Capability::BackupRestore,
                Capability::LicenseManage,
                Capability::LicenseDelete,
            ],
            Permission::Management => &[
                Capability::PanelRead,
                Capability::InventoryRead,
                Capability::MovementsRead,
                Capability::ProductsWrite,
                Capability::ProductsTrash,
                Capability::StockWrite,
                Capability::StockAdjust,
                Capability::MovementsWrite,
                Capability::ReportsRead,
                Capability::CustomersRead,
                Capability::CustomersWrite,
            ],
            Permission::Sales => &[
                Capability::PanelRead,
                Capability::InventoryRead,
                Capability::MovementsRead,
                Capability::SalesWrite,
                Capability::CustomersRead,
            ],
            Permission::Monitoring => &[
                Capability::PanelRead,
                Capability::InventoryRead,
                Capability::MovementsRead,
                Capability::ReportsRead,
                Capability::CustomersRead,
            ],
        };
        capabilities.extend(values.iter().copied());
    }
    capabilities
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
        assert_eq!(
            Role::Admin.permissions(),
            Permission::ALL.into_iter().collect()
        );
        assert_eq!(
            Role::Manager.permissions(),
            [
                Permission::Management,
                Permission::Sales,
                Permission::Monitoring
            ]
            .into_iter()
            .collect()
        );
        assert_eq!(Permission::parse("sales"), Some(Permission::Sales));
        assert_eq!(Permission::parse("SALES"), Some(Permission::Sales));
        assert_eq!(Permission::parse("VENTAS"), None);
        assert_eq!(Permission::parse("ventas"), None);
        assert_eq!(Permission::parse("desconocido"), None);
        assert_eq!(Role::parse("manager"), Some(Role::Manager));
        assert_eq!(Role::parse("administrador"), None);
        assert_eq!(Role::parse("gerente"), None);
        assert_eq!(Role::parse("económico"), None);
        assert!(!Role::Jefe
            .permissions()
            .contains(&Permission::Administration));
        assert!(Role::Admin
            .permissions()
            .contains(&Permission::Administration));
    }

    #[test]
    fn matriz_de_ocho_roles_coincide_con_la_especificacion() {
        let rows = [
            (Capability::PanelRead, Role::CANONICAL.to_vec()),
            (Capability::InventoryRead, Role::CANONICAL.to_vec()),
            (Capability::MovementsRead, Role::CANONICAL.to_vec()),
            (
                Capability::ProductsWrite,
                vec![Role::Admin, Role::Jefe, Role::Supervisor, Role::Almacenero],
            ),
            (
                Capability::ProductsTrash,
                vec![Role::Admin, Role::Jefe, Role::Supervisor, Role::Almacenero],
            ),
            (Capability::ProductsPurge, vec![Role::Admin, Role::Jefe]),
            (
                Capability::StockWrite,
                vec![Role::Admin, Role::Jefe, Role::Supervisor, Role::Almacenero],
            ),
            (Capability::StockClear, vec![Role::Admin, Role::Jefe]),
            (
                Capability::SalesWrite,
                vec![
                    Role::Admin,
                    Role::Jefe,
                    Role::Supervisor,
                    Role::Almacenero,
                    Role::Vendedor,
                ],
            ),
            (
                Capability::StockAdjust,
                vec![Role::Admin, Role::Jefe, Role::Supervisor, Role::Almacenero],
            ),
            (
                Capability::MovementsWrite,
                vec![Role::Admin, Role::Jefe, Role::Supervisor, Role::Almacenero],
            ),
            (Capability::MovementsPurge, vec![Role::Admin, Role::Jefe]),
            (
                Capability::CashRead,
                vec![
                    Role::Admin,
                    Role::Jefe,
                    Role::Supervisor,
                    Role::Economico,
                    Role::Contador,
                    Role::Auditor,
                    Role::Almacenero,
                ],
            ),
            (
                Capability::CashWrite,
                vec![Role::Admin, Role::Jefe, Role::Supervisor, Role::Economico],
            ),
            (Capability::CashReopen, vec![Role::Admin]),
            (
                Capability::PriceHistoryRead,
                vec![
                    Role::Admin,
                    Role::Jefe,
                    Role::Supervisor,
                    Role::Economico,
                    Role::Contador,
                    Role::Auditor,
                    Role::Almacenero,
                ],
            ),
            (
                Capability::ReportsRead,
                vec![
                    Role::Admin,
                    Role::Jefe,
                    Role::Supervisor,
                    Role::Economico,
                    Role::Contador,
                    Role::Auditor,
                ],
            ),
            (
                Capability::AccountingRead,
                vec![
                    Role::Admin,
                    Role::Jefe,
                    Role::Supervisor,
                    Role::Economico,
                    Role::Contador,
                    Role::Auditor,
                ],
            ),
            (
                Capability::AccountingWrite,
                vec![Role::Admin, Role::Jefe, Role::Economico, Role::Contador],
            ),
            (
                Capability::FxManage,
                vec![
                    Role::Admin,
                    Role::Jefe,
                    Role::Supervisor,
                    Role::Economico,
                    Role::Contador,
                ],
            ),
            (
                Capability::CustomersRead,
                vec![
                    Role::Admin,
                    Role::Jefe,
                    Role::Supervisor,
                    Role::Economico,
                    Role::Almacenero,
                    Role::Vendedor,
                ],
            ),
            (
                Capability::CustomersWrite,
                vec![
                    Role::Admin,
                    Role::Jefe,
                    Role::Supervisor,
                    Role::Economico,
                    Role::Almacenero,
                    Role::Vendedor,
                ],
            ),
            (
                Capability::CostSheetsRead,
                vec![
                    Role::Admin,
                    Role::Jefe,
                    Role::Supervisor,
                    Role::Economico,
                    Role::Contador,
                    Role::Auditor,
                    Role::Almacenero,
                ],
            ),
            (
                Capability::CostSheetsWrite,
                vec![
                    Role::Admin,
                    Role::Jefe,
                    Role::Supervisor,
                    Role::Economico,
                    Role::Contador,
                ],
            ),
            (Capability::UsersManage, vec![Role::Admin, Role::Jefe]),
            (Capability::SettingsManage, vec![Role::Admin, Role::Jefe]),
            (
                Capability::SystemHealthRead,
                vec![
                    Role::Admin,
                    Role::Jefe,
                    Role::Supervisor,
                    Role::Economico,
                    Role::Contador,
                    Role::Auditor,
                ],
            ),
            (
                Capability::AuditRead,
                vec![
                    Role::Admin,
                    Role::Jefe,
                    Role::Supervisor,
                    Role::Economico,
                    Role::Contador,
                    Role::Auditor,
                ],
            ),
            (Capability::BackupCreate, vec![Role::Admin, Role::Jefe]),
            (Capability::BackupRestore, vec![Role::Admin, Role::Jefe]),
            (Capability::LicenseManage, vec![Role::Admin, Role::Jefe]),
            (Capability::LicenseDelete, vec![Role::Admin]),
        ];
        for role in Role::CANONICAL {
            let expected: BTreeSet<Capability> = rows
                .iter()
                .filter(|(_, roles)| roles.contains(&role))
                .map(|(capability, _)| *capability)
                .collect();
            assert_eq!(role.capabilities(), expected, "matriz de {role:?}");
            let digits = if matches!(role, Role::Admin | Role::Jefe) {
                6
            } else {
                4
            };
            assert_eq!(role.pin_digits(), digits, "PIN de {role:?}");
        }
    }
}
