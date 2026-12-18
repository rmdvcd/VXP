//! Pequeña superficie UniFFI para que Kotlin y Swift reutilicen reglas Rust.
//! Los modelos completos se intercambian mediante la API JSON del servidor.

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum FfiError {
    #[error("Entrada no válida")]
    InvalidInput,
    #[error("La operación excede el rango numérico")]
    Overflow,
}

#[uniffi::export]
pub fn normalize_sku_ffi(value: &str) -> String {
    crate::model::normalize_sku(value)
}

#[uniffi::export]
pub fn available_stock_ffi(on_hand: i64, reserved: i64) -> i64 {
    on_hand.saturating_sub(reserved)
}

#[uniffi::export]
pub fn is_low_stock_ffi(on_hand: i64, reserved: i64, threshold: i64) -> bool {
    on_hand.saturating_sub(reserved) <= threshold
}

#[uniffi::export]
pub fn sale_total_cents_ffi(unit_price_cents: i64, quantity: i64) -> Result<i64, FfiError> {
    if unit_price_cents < 0 || quantity <= 0 {
        return Err(FfiError::InvalidInput);
    }
    unit_price_cents
        .checked_mul(quantity)
        .ok_or(FfiError::Overflow)
}

#[uniffi::export]
pub fn next_revision_ffi(current: u64) -> u64 {
    crate::sync::next_revision(current)
}

#[uniffi::export]
pub fn revisions_conflict_ffi(local: u64, remote: u64) -> bool {
    crate::sync::revisions_conflict(local, remote)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ffi_functions_share_domain_rules() {
        assert_eq!(normalize_sku_ffi(" ab-1 "), "AB-1");
        assert_eq!(available_stock_ffi(10, 3), 7);
        assert!(is_low_stock_ffi(5, 3, 2));
        assert_eq!(sale_total_cents_ffi(125, 4).unwrap(), 500);
        assert!(sale_total_cents_ffi(125, 0).is_err());
        assert_eq!(next_revision_ffi(8), 9);
        assert!(revisions_conflict_ffi(8, 9));
    }
}
