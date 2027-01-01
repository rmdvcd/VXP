use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::sync::ensure_revision;

pub const DEFAULT_BRANCH_ID: &str = "main";

pub fn default_branch_id() -> String {
    DEFAULT_BRANCH_ID.to_owned()
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CoreError {
    #[error("El nombre del producto no puede estar vacío")]
    EmptyName,
    #[error("El SKU no puede estar vacío")]
    EmptySku,
    #[error("El producto de la línea es obligatorio")]
    EmptyProductId,
    #[error("El precio no puede ser negativo")]
    NegativePrice,
    #[error("El stock no puede ser negativo")]
    NegativeStock,
    #[error("La cantidad debe ser mayor que cero")]
    InvalidQuantity,
    #[error("No hay existencias suficientes")]
    InsufficientStock,
    #[error("La operación excede el rango numérico")]
    Overflow,
    #[error("La revisión no coincide: se esperaba {expected}, pero es {actual}")]
    RevisionConflict { expected: u64, actual: u64 },
}

pub use vxp_contracts::{
    capabilities_for_legacy_permissions, legacy_permissions_for_capabilities, subtotal_centavos,
    Capability, Permission, Role,
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Product {
    pub id: String,
    #[serde(default = "default_branch_id")]
    pub branch_id: String,
    pub sku: String,
    /// Código de barras independiente; `None` significa que no consta.
    #[serde(default)]
    pub codigo_barras: Option<String>,
    pub name: String,
    pub category: Option<String>,
    pub price_cents: i64,
    #[serde(default)]
    pub standard_cost_cents: i64,
    /// Existencias en milésimas (`1.000 = 1 unidad`).
    #[serde(rename = "stock_on_hand_milesimas")]
    pub stock_on_hand: i64,
    #[serde(rename = "stock_reserved_milesimas")]
    pub stock_reserved: i64,
    #[serde(rename = "low_stock_threshold_milesimas")]
    pub low_stock_threshold: i64,
    pub active: bool,
    pub revision: u64,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NewProduct {
    pub sku: String,
    #[serde(default)]
    pub codigo_barras: Option<String>,
    pub name: String,
    pub category: Option<String>,
    pub price_cents: i64,
    #[serde(default)]
    pub standard_cost_cents: i64,
    #[serde(rename = "stock_on_hand_milesimas")]
    pub stock_on_hand: i64,
    #[serde(rename = "low_stock_threshold_milesimas")]
    pub low_stock_threshold: i64,
}

impl Product {
    pub fn new(input: NewProduct) -> Result<Self, CoreError> {
        let sku = normalize_sku(&input.sku);
        let name = input.name.trim().to_owned();
        if sku.is_empty() {
            return Err(CoreError::EmptySku);
        }
        if name.is_empty() {
            return Err(CoreError::EmptyName);
        }
        if input.price_cents < 0 || input.standard_cost_cents < 0 {
            return Err(CoreError::NegativePrice);
        }
        if input.stock_on_hand < 0 || input.low_stock_threshold < 0 {
            return Err(CoreError::NegativeStock);
        }

        Ok(Self {
            id: Uuid::new_v4().to_string(),
            branch_id: default_branch_id(),
            sku,
            codigo_barras: normalize_codigo_barras(input.codigo_barras.as_deref()),
            name,
            category: input.category.and_then(|value| {
                let value = value.trim();
                (!value.is_empty()).then(|| value.to_owned())
            }),
            price_cents: input.price_cents,
            standard_cost_cents: input.standard_cost_cents,
            stock_on_hand: input.stock_on_hand,
            stock_reserved: 0,
            low_stock_threshold: input.low_stock_threshold,
            active: true,
            revision: 1,
            updated_at: Utc::now(),
        })
    }

    pub fn available_stock(&self) -> i64 {
        self.stock_on_hand.saturating_sub(self.stock_reserved)
    }

    pub fn is_low_stock(&self) -> bool {
        self.available_stock() <= self.low_stock_threshold
    }

    pub fn apply_stock_delta(&mut self, delta: i64) -> Result<(), CoreError> {
        if delta == 0 {
            return Err(CoreError::InvalidQuantity);
        }
        let next = self
            .stock_on_hand
            .checked_add(delta)
            .ok_or(CoreError::Overflow)?;
        if next < 0 || next < self.stock_reserved {
            return Err(CoreError::InsufficientStock);
        }
        self.stock_on_hand = next;
        self.touch();
        Ok(())
    }

    pub fn reserve(&mut self, quantity: i64) -> Result<(), CoreError> {
        if quantity <= 0 {
            return Err(CoreError::InvalidQuantity);
        }
        if quantity > self.available_stock() {
            return Err(CoreError::InsufficientStock);
        }
        self.stock_reserved = self
            .stock_reserved
            .checked_add(quantity)
            .ok_or(CoreError::Overflow)?;
        self.touch();
        Ok(())
    }

    pub fn release_reservation(&mut self, quantity: i64) -> Result<(), CoreError> {
        if quantity <= 0 || quantity > self.stock_reserved {
            return Err(CoreError::InvalidQuantity);
        }
        self.stock_reserved -= quantity;
        self.touch();
        Ok(())
    }

    pub fn update_details(&mut self, input: NewProduct) -> Result<(), CoreError> {
        let replacement = Self::new(input)?;
        self.sku = replacement.sku;
        self.codigo_barras = replacement.codigo_barras;
        self.name = replacement.name;
        self.category = replacement.category;
        self.price_cents = replacement.price_cents;
        self.standard_cost_cents = replacement.standard_cost_cents;
        self.low_stock_threshold = replacement.low_stock_threshold;
        self.touch();
        Ok(())
    }

    pub fn touch(&mut self) {
        self.revision = self.revision.saturating_add(1);
        self.updated_at = Utc::now();
    }

    pub fn check_revision(&self, expected: u64) -> Result<(), CoreError> {
        ensure_revision(expected, self.revision)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SaleLineInput {
    pub product_id: String,
    #[serde(rename = "quantity_milesimas")]
    pub quantity: i64,
    // Se conserva por compatibilidad; el servidor siempre usa el precio del catálogo.
    pub unit_price_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SaleLine {
    pub id: String,
    pub product_id: String,
    #[serde(default)]
    pub product_name: Option<String>,
    #[serde(default)]
    pub product_sku: Option<String>,
    #[serde(default)]
    pub product_codigo_barras: Option<String>,
    #[serde(rename = "quantity_milesimas")]
    pub quantity: i64,
    pub unit_price_cents: i64,
    pub line_total_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Sale {
    pub id: String,
    #[serde(default = "default_branch_id")]
    pub branch_id: String,
    pub lines: Vec<SaleLine>,
    pub total_cents: i64,
    pub revision: u64,
    pub created_at: DateTime<Utc>,
}

impl Sale {
    pub fn new(lines: Vec<SaleLineInput>) -> Result<Self, CoreError> {
        if lines.is_empty() {
            return Err(CoreError::InvalidQuantity);
        }
        let mut total_cents = 0i64;
        let sale_lines = lines
            .into_iter()
            .map(|line| {
                if line.product_id.trim().is_empty() {
                    return Err(CoreError::EmptyProductId);
                }
                if line.quantity <= 0 {
                    return Err(CoreError::InvalidQuantity);
                }
                if line.unit_price_cents < 0 {
                    return Err(CoreError::NegativePrice);
                }
                let line_total = subtotal_centavos(line.unit_price_cents, line.quantity)
                    .map_err(|_| CoreError::Overflow)?;
                total_cents = total_cents
                    .checked_add(line_total)
                    .ok_or(CoreError::Overflow)?;
                Ok(SaleLine {
                    id: Uuid::new_v4().to_string(),
                    product_id: line.product_id,
                    product_name: None,
                    product_sku: None,
                    product_codigo_barras: None,
                    quantity: line.quantity,
                    unit_price_cents: line.unit_price_cents,
                    line_total_cents: line_total,
                })
            })
            .collect::<Result<Vec<_>, CoreError>>()?;

        Ok(Self {
            id: Uuid::new_v4().to_string(),
            branch_id: default_branch_id(),
            lines: sale_lines,
            total_cents,
            revision: 1,
            created_at: Utc::now(),
        })
    }
}

pub fn normalize_sku(value: &str) -> String {
    value.trim().to_uppercase()
}

/// Conserva el código de barras como identificador independiente. No se deriva
/// de `sku`; una cadena vacía se representa como ausencia explícita.
pub fn normalize_codigo_barras(value: Option<&str>) -> Option<String> {
    value.and_then(|value| {
        let value = value.trim();
        (!value.is_empty()).then(|| value.to_owned())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn product() -> Product {
        Product::new(NewProduct {
            sku: " ab-001 ".into(),
            codigo_barras: Some(" 000123456 ".into()),
            name: "  Producto de prueba  ".into(),
            category: Some(" General ".into()),
            price_cents: 1_250,
            standard_cost_cents: 700,
            stock_on_hand: 10_000,
            low_stock_threshold: 3_000,
        })
        .unwrap()
    }

    #[test]
    fn normalizes_and_validates_products() {
        let product = product();
        assert_eq!(product.sku, "AB-001");
        assert_eq!(product.codigo_barras.as_deref(), Some("000123456"));
        assert_eq!(product.name, "Producto de prueba");
        assert_eq!(product.available_stock(), 10_000);
        assert!(!product.is_low_stock());
        assert!(Product::new(NewProduct {
            sku: " ".into(),
            codigo_barras: None,
            name: "X".into(),
            category: None,
            price_cents: 0,
            standard_cost_cents: 0,
            stock_on_hand: 0,
            low_stock_threshold: 0,
        })
        .is_err());
    }

    #[test]
    fn stock_cannot_become_negative() {
        let mut product = product();
        product.apply_stock_delta(-4_000).unwrap();
        assert_eq!(product.stock_on_hand, 6_000);
        assert!(product.apply_stock_delta(-7_000).is_err());
        assert_eq!(product.stock_on_hand, 6_000);
    }

    #[test]
    fn reservations_reduce_available_stock_in_milesimas() {
        let mut product = product();
        product.reserve(4_000).unwrap();
        assert_eq!(product.available_stock(), 6_000);
        assert!(product.reserve(7_000).is_err());
        product.release_reservation(2_000).unwrap();
        assert_eq!(product.available_stock(), 8_000);
    }

    #[test]
    fn sales_calculate_totals_and_validate_lines() {
        let sale = Sale::new(vec![
            SaleLineInput {
                product_id: "one".into(),
                quantity: 2_000,
                unit_price_cents: 500,
            },
            SaleLineInput {
                product_id: "two".into(),
                quantity: 1_000,
                unit_price_cents: 250,
            },
        ])
        .unwrap();
        assert_eq!(sale.total_cents, 1_250);
        assert_eq!(sale.lines.len(), 2);
        assert!(Sale::new(vec![]).is_err());
        assert!(Sale::new(vec![SaleLineInput {
            product_id: "one".into(),
            quantity: 0,
            unit_price_cents: 500,
        }])
        .is_err());
        assert!(Sale::new(vec![SaleLineInput {
            product_id: " ".into(),
            quantity: 1_000,
            unit_price_cents: 500,
        }])
        .is_err());
    }

    #[test]
    fn sales_keep_fractions_and_round_only_the_subtotal() {
        let sale = Sale::new(vec![SaleLineInput {
            product_id: "fraccion".into(),
            quantity: 1_250,
            unit_price_cents: 100,
        }])
        .unwrap();
        assert_eq!(sale.lines[0].quantity, 1_250);
        assert_eq!(sale.lines[0].line_total_cents, 125);
        assert_eq!(sale.total_cents, 125);

        let redondeo = Sale::new(vec![SaleLineInput {
            product_id: "redondeo".into(),
            quantity: 5,
            unit_price_cents: 100,
        }])
        .unwrap();
        assert_eq!(redondeo.total_cents, 1);
    }

    #[test]
    fn roles_have_distinct_permissions() {
        assert!(Role::Admin.can_manage_users());
        assert!(Role::Jefe.can_manage_users());
        assert!(!Role::Jefe
            .permissions()
            .contains(&Permission::Administration));
        assert!(!Role::Manager.can_manage_users());
        assert!(Role::Operator.can_manage_sales());
        assert!(!Role::Reader.can_write());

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
        assert_eq!(
            Role::Operator.permissions(),
            [Permission::Sales, Permission::Monitoring]
                .into_iter()
                .collect()
        );
        assert_eq!(
            Role::Reader.permissions(),
            [Permission::Monitoring].into_iter().collect()
        );
        assert_eq!(Permission::parse("sales"), Some(Permission::Sales));
        assert_eq!(Permission::parse("VENTAS"), None);
        assert_eq!(Permission::parse("desconocido"), None);
        assert_eq!(Role::parse("manager"), Some(Role::Manager));
        assert_eq!(Role::parse("jefe"), Some(Role::Jefe));
        assert_eq!(Role::parse("administrador"), None);
    }

    #[test]
    fn revisions_detect_conflicts() {
        let mut product = product();
        product.check_revision(1).unwrap();
        assert!(product.check_revision(0).is_err());
        product.touch();
        assert_eq!(product.revision, 2);
        assert!(product.check_revision(1).is_err());
    }
}
