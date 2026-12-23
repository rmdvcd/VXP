//! Tipos compartidos por las funciones comerciales ampliadas.
//!
//! Las ventas conservan el contrato original de `model::Sale`; los datos
//! adicionales se representan aparte para no invalidar recibos existentes.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Contact {
    pub id: String,
    pub name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub active: bool,
    pub revision: u64,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ContactInput {
    pub name: String,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub phone: Option<String>,
    #[serde(default)]
    pub expected_revision: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PurchaseOrderLineInput {
    pub product_id: String,
    pub quantity: i64,
    pub unit_price_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PurchaseOrderLine {
    pub id: String,
    pub product_id: String,
    pub quantity: i64,
    pub unit_price_cents: i64,
    pub received_quantity: i64,
    pub line_total_cents: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct PurchaseOrderInput {
    pub supplier_id: String,
    #[serde(default)]
    pub notes: Option<String>,
    pub lines: Vec<PurchaseOrderLineInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PurchaseOrder {
    pub id: String,
    pub supplier_id: String,
    pub status: String,
    pub notes: Option<String>,
    pub total_cents: i64,
    pub revision: u64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub received_at: Option<DateTime<Utc>>,
    pub lines: Vec<PurchaseOrderLine>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct SaleOptions {
    #[serde(default)]
    pub customer_id: Option<String>,
    #[serde(default)]
    pub payment_method: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub discount_cents: i64,
    #[serde(default)]
    pub tax_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SaleMetadata {
    pub sale_id: String,
    pub status: String,
    pub customer_id: Option<String>,
    pub payment_method: Option<String>,
    pub notes: Option<String>,
    pub discount_cents: i64,
    pub tax_cents: i64,
    pub revision: u64,
    pub updated_at: DateTime<Utc>,
    pub cancelled_at: Option<DateTime<Utc>>,
    pub cancellation_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SaleDetail {
    pub sale: Sale,
    pub metadata: SaleMetadata,
}

use crate::model::Sale;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CancelSaleInput {
    pub expected_revision: u64,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Settings {
    pub currency: String,
    pub locale: String,
    pub time_zone: String,
    pub utc_offset_minutes: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            currency: "USD".into(),
            locale: "es-ES".into(),
            time_zone: "UTC".into(),
            utc_offset_minutes: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReportDay {
    /// Día local en formato ISO (`YYYY-MM-DD`).
    pub day: String,
    pub sales_count: i64,
    pub total_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReportProduct {
    pub product_id: String,
    pub product_name: String,
    pub quantity: i64,
    pub total_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AdvancedReport {
    pub from_ms: i64,
    pub to_ms: i64,
    pub sales_count: i64,
    pub total_cents: i64,
    pub average_ticket_cents: i64,
    pub days: Vec<ReportDay>,
    pub top_products: Vec<ReportProduct>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AuditEvent {
    pub id: String,
    pub actor_id: String,
    pub action: String,
    pub entity_type: String,
    pub entity_id: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SyncEvent {
    pub id: i64,
    pub entity_type: String,
    pub entity_id: String,
    pub action: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Tombstone {
    pub entity_type: String,
    pub entity_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Backup {
    pub format_version: u32,
    pub created_at: DateTime<Utc>,
    pub products: Vec<crate::model::Product>,
    pub sales: Vec<SaleDetail>,
    pub customers: Vec<Contact>,
    pub suppliers: Vec<Contact>,
    pub purchase_orders: Vec<PurchaseOrder>,
    pub settings: Settings,
}
