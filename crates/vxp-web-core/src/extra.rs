//! Tipos compartidos por las funciones comerciales ampliadas.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::business::BusinessRecord;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Contact {
    pub id: String,
    #[serde(default = "crate::model::default_branch_id")]
    pub branch_id: String,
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
    /// Puntos básicos: 10.000 equivalen a 100 %.
    #[serde(default)]
    pub discount_basis_points: i64,
    #[serde(default)]
    pub tax_basis_points: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SaleMetadata {
    pub sale_id: String,
    pub status: String,
    pub customer_id: Option<String>,
    #[serde(default)]
    pub customer_name: Option<String>,
    pub payment_method: Option<String>,
    pub notes: Option<String>,
    #[serde(default)]
    pub discount_cents: i64,
    #[serde(default)]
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
pub struct Branch {
    pub id: String,
    pub name: String,
    pub active: bool,
    pub created_at: DateTime<Utc>,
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
    #[serde(rename = "quantity_milesimas")]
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StockMovement {
    pub id: String,
    pub product_id: String,
    #[serde(default = "crate::model::default_branch_id")]
    pub branch_id: String,
    #[serde(rename = "quantity_delta_milesimas")]
    pub quantity_delta: i64,
    pub reason: String,
    pub created_at: DateTime<Utc>,
    /// `null` para movimientos activos; la papelera los conserva para restaurar.
    #[serde(default)]
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StockReservation {
    pub id: String,
    pub product_id: String,
    #[serde(default = "crate::model::default_branch_id")]
    pub branch_id: String,
    #[serde(rename = "quantity_milesimas")]
    pub quantity: i64,
    #[serde(default)]
    #[serde(rename = "consumed_quantity_milesimas")]
    pub consumed_quantity: i64,
    pub status: String,
    pub sale_id: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReservationConsumption {
    pub reservation_id: String,
    pub sale_id: String,
    #[serde(rename = "quantity_milesimas")]
    pub quantity: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StockTransfer {
    pub id: String,
    pub product_id: String,
    pub from_branch_id: String,
    pub to_branch_id: String,
    #[serde(rename = "quantity_milesimas")]
    pub quantity: i64,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BackupUser {
    pub id: String,
    pub username: String,
    pub password_hash: String,
    pub role: String,
    pub active: bool,
    pub created_at: DateTime<Utc>,
    #[serde(default)]
    pub branch_ids: Vec<String>,
    /// `null` hereda el rol; una cadena JSON guarda el override efectivo.
    /// El campo es opcional para aceptar respaldos legacy.
    #[serde(default)]
    pub permission_overrides: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OperationReceipt {
    pub operation_key: String,
    pub request_body: Option<String>,
    pub response_body: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Backup {
    pub format_version: u32,
    pub created_at: DateTime<Utc>,
    pub products: Vec<crate::model::Product>,
    pub sales: Vec<SaleDetail>,
    pub customers: Vec<Contact>,
    pub settings: Settings,
    #[serde(default)]
    pub business_records: Vec<BusinessRecord>,
    #[serde(default)]
    pub branches: Vec<Branch>,
    #[serde(default)]
    pub stock_movements: Vec<StockMovement>,
    #[serde(default)]
    pub reservations: Vec<StockReservation>,
    #[serde(default)]
    pub transfers: Vec<StockTransfer>,
    #[serde(default)]
    pub reservation_consumptions: Vec<ReservationConsumption>,
    #[serde(default)]
    pub users: Vec<BackupUser>,
    #[serde(default)]
    pub audit_events: Vec<AuditEvent>,
    #[serde(default)]
    pub operation_receipts: Vec<OperationReceipt>,
}
