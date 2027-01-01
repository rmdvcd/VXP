//! Registrosversionados de los módulos operativos nuevos.
//!
//! El contenido específico se valida en el servidor antes de persistirse. El
//! DTO mantiene `data` como JSON para poder evolucionar cada módulo sin mezclar
//! escalas o estructuras legacy en una sola tabla.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BusinessRecord {
    pub module: String,
    pub id: String,
    pub branch_id: String,
    pub data: Value,
    pub revision: u64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    #[serde(default)]
    pub deleted_at: Option<DateTime<Utc>>,
}

impl BusinessRecord {
    pub fn new(module: String, branch_id: String, data: Value) -> Self {
        let now = Utc::now();
        Self {
            module,
            id: uuid::Uuid::new_v4().to_string(),
            branch_id,
            data,
            revision: 1,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        }
    }
}
