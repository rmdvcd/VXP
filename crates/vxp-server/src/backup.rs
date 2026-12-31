//! Normalización checked de respaldos v1/v2/v3.
//!
//! v1/v2 guardan unidades enteras y los nombres legacy. v3 guarda milésimas y
//! los nombres `_milesimas`. La normalización ocurre antes de deserializar el
//! DTO para que una clave legacy nunca se interprete accidentalmente como
//! milésimas. Las mezclas de ambos contratos se rechazan.

use serde_json::{json, Map, Value};
use vxp_web_core::extra::Backup;

use crate::error::{AppError, AppResult};

pub const BACKUP_FORMAT_VERSION: u32 = 3;
const FACTOR: i64 = 1_000;

fn invalid(message: impl Into<String>) -> AppError {
    AppError::Validation(message.into())
}

fn object_mut<'a>(value: &'a mut Value, label: &str) -> AppResult<&'a mut Map<String, Value>> {
    value
        .as_object_mut()
        .ok_or_else(|| invalid(format!("{label} debe ser un objeto")))
}

fn integer(record: &Map<String, Value>, field: &str, label: &str) -> AppResult<i64> {
    record
        .get(field)
        .and_then(Value::as_i64)
        .ok_or_else(|| invalid(format!("{label}.{field} debe ser un entero")))
}

#[allow(clippy::too_many_arguments)]
fn normalize_field(
    record: &mut Map<String, Value>,
    legacy_name: &str,
    current_name: &str,
    required: bool,
    default_value: Option<i64>,
    legacy: bool,
    label: &str,
) -> AppResult<()> {
    let has_legacy = record.contains_key(legacy_name);
    let has_current = record.contains_key(current_name);
    if legacy {
        if has_current {
            return Err(invalid(format!(
                "{label} mezcla {legacy_name} y {current_name}; no se adivina la escala"
            )));
        }
        if has_legacy {
            let units = integer(record, legacy_name, label)?;
            let milesimas = units
                .checked_mul(FACTOR)
                .ok_or_else(|| invalid(format!("{label}.{legacy_name} desborda la escala 3")))?;
            record.remove(legacy_name);
            record.insert(current_name.to_owned(), Value::from(milesimas));
        } else if let Some(default) = default_value {
            record.insert(current_name.to_owned(), Value::from(default));
        } else if required {
            return Err(invalid(format!("{label} falta {legacy_name}")));
        }
        return Ok(());
    }

    if has_legacy {
        return Err(invalid(format!(
            "{label} usa {legacy_name} en un Backup v3"
        )));
    }
    if has_current {
        integer(record, current_name, label)?;
    } else if let Some(default) = default_value {
        record.insert(current_name.to_owned(), Value::from(default));
    } else if required {
        return Err(invalid(format!("{label} falta {current_name}")));
    }
    Ok(())
}

fn normalize_array<F>(
    record: &mut Map<String, Value>,
    key: &str,
    label: &str,
    mut normalize: F,
) -> AppResult<()>
where
    F: FnMut(&mut Map<String, Value>, &str) -> AppResult<()>,
{
    let Some(value) = record.get_mut(key) else {
        return Ok(());
    };
    let array = value
        .as_array_mut()
        .ok_or_else(|| invalid(format!("{label}.{key} debe ser un array")))?;
    for (index, item) in array.iter_mut().enumerate() {
        let item_label = format!("{label}.{key}[{index}]");
        let item = object_mut(item, &item_label)?;
        normalize(item, &item_label)?;
    }
    Ok(())
}

fn normalize_product(product: &mut Map<String, Value>, legacy: bool, label: &str) -> AppResult<()> {
    if legacy && product.contains_key("codigo_barras") {
        return Err(invalid(format!(
            "{label} incluye codigo_barras en un Backup legacy"
        )));
    }
    for (legacy_name, current_name) in [
        ("stock_on_hand", "stock_on_hand_milesimas"),
        ("stock_reserved", "stock_reserved_milesimas"),
        ("low_stock_threshold", "low_stock_threshold_milesimas"),
    ] {
        normalize_field(
            product,
            legacy_name,
            current_name,
            true,
            None,
            legacy,
            label,
        )?;
    }
    Ok(())
}

fn normalize_sale_line(line: &mut Map<String, Value>, legacy: bool, label: &str) -> AppResult<()> {
    if legacy && line.contains_key("product_codigo_barras") {
        return Err(invalid(format!(
            "{label} incluye product_codigo_barras en un Backup legacy"
        )));
    }
    normalize_field(
        line,
        "quantity",
        "quantity_milesimas",
        true,
        None,
        legacy,
        label,
    )?;
    let quantity = integer(line, "quantity_milesimas", label)?;
    let price = integer(line, "unit_price_cents", label)?;
    let total = integer(line, "line_total_cents", label)?;
    if quantity <= 0 || price < 0 || total < 0 {
        return Err(invalid(format!(
            "{label} tiene cantidad, precio o subtotal no válido"
        )));
    }
    let expected = if legacy {
        if quantity % FACTOR != 0 {
            return Err(invalid(format!(
                "{label}.quantity_milesimas no conserva unidades enteras"
            )));
        }
        (quantity / FACTOR).checked_mul(price).ok_or_else(|| {
            invalid(format!(
                "{label}.line_total_cents desborda el cálculo legacy"
            ))
        })?
    } else {
        vxp_contracts::subtotal_centavos(price, quantity)
            .map_err(|_| invalid(format!("{label}.line_total_cents desborda el cálculo")))?
    };
    if expected != total {
        return Err(invalid(format!(
            "{label}.line_total_cents no coincide con cantidad y precio"
        )));
    }
    Ok(())
}

fn normalize_sale_detail(
    detail: &mut Map<String, Value>,
    legacy: bool,
    label: &str,
) -> AppResult<()> {
    let sale_label = format!("{label}.sale");
    {
        let sale = detail
            .get_mut("sale")
            .ok_or_else(|| invalid(format!("{label} falta sale")))?;
        let sale = object_mut(sale, &sale_label)?;
        normalize_array(sale, "lines", &sale_label, |line, line_label| {
            normalize_sale_line(line, legacy, line_label)
        })?;
    }
    {
        let metadata_label = format!("{label}.metadata");
        let metadata = detail
            .get_mut("metadata")
            .ok_or_else(|| invalid(format!("{label} falta metadata")))?;
        let metadata = object_mut(metadata, &metadata_label)?;
        // Los metadatos legacy previos a descuentos/impuestos no traían estos
        // campos. Los materializamos antes de validar y deserializar v3.
        metadata
            .entry("discount_cents".to_owned())
            .or_insert_with(|| json!(0));
        metadata
            .entry("tax_cents".to_owned())
            .or_insert_with(|| json!(0));
    }
    validate_sale_total(detail, label)
}

fn validate_sale_total(detail: &Map<String, Value>, label: &str) -> AppResult<()> {
    let sale_label = format!("{label}.sale");
    let sale = detail
        .get("sale")
        .and_then(Value::as_object)
        .ok_or_else(|| invalid(format!("{sale_label} debe ser un objeto")))?;
    let lines = sale
        .get("lines")
        .and_then(Value::as_array)
        .ok_or_else(|| invalid(format!("{sale_label}.lines debe ser un array")))?;
    let mut subtotal = 0i64;
    for (index, line) in lines.iter().enumerate() {
        let line_label = format!("{sale_label}.lines[{index}]");
        let line = line
            .as_object()
            .ok_or_else(|| invalid(format!("{line_label} debe ser un objeto")))?;
        let line_total = integer(line, "line_total_cents", &line_label)?;
        subtotal = subtotal
            .checked_add(line_total)
            .ok_or_else(|| invalid(format!("{sale_label} desborda el subtotal")))?;
    }
    let metadata_label = format!("{label}.metadata");
    let metadata = detail
        .get("metadata")
        .and_then(Value::as_object)
        .ok_or_else(|| invalid(format!("{metadata_label} debe ser un objeto")))?;
    let discount = integer(metadata, "discount_cents", &metadata_label)?;
    let tax = integer(metadata, "tax_cents", &metadata_label)?;
    if discount < 0 || tax < 0 {
        return Err(invalid(format!(
            "{metadata_label} descuento e impuesto no pueden ser negativos"
        )));
    }
    let expected = subtotal
        .checked_add(tax)
        .and_then(|value| value.checked_sub(discount))
        .ok_or_else(|| invalid(format!("{sale_label} desborda el total")))?;
    let total = integer(sale, "total_cents", &sale_label)?;
    if expected < 0 || expected != total {
        return Err(invalid(format!(
            "{sale_label}.total_cents no coincide con líneas, descuento e impuesto"
        )));
    }
    Ok(())
}

fn normalize_movement(
    movement: &mut Map<String, Value>,
    legacy: bool,
    label: &str,
) -> AppResult<()> {
    normalize_field(
        movement,
        "quantity_delta",
        "quantity_delta_milesimas",
        true,
        None,
        legacy,
        label,
    )
}

fn normalize_reservation(
    reservation: &mut Map<String, Value>,
    legacy: bool,
    label: &str,
) -> AppResult<()> {
    normalize_field(
        reservation,
        "quantity",
        "quantity_milesimas",
        true,
        None,
        legacy,
        label,
    )?;
    normalize_field(
        reservation,
        "consumed_quantity",
        "consumed_quantity_milesimas",
        false,
        Some(0),
        legacy,
        label,
    )
}

fn normalize_consumption(
    consumption: &mut Map<String, Value>,
    legacy: bool,
    label: &str,
) -> AppResult<()> {
    normalize_field(
        consumption,
        "quantity",
        "quantity_milesimas",
        true,
        None,
        legacy,
        label,
    )
}

fn normalize_transfer(
    transfer: &mut Map<String, Value>,
    legacy: bool,
    label: &str,
) -> AppResult<()> {
    normalize_field(
        transfer,
        "quantity",
        "quantity_milesimas",
        true,
        None,
        legacy,
        label,
    )
}

fn normalize_value(mut value: Value, legacy: bool) -> AppResult<Value> {
    let root = object_mut(&mut value, "backup")?;
    normalize_array(root, "products", "backup", |product, label| {
        normalize_product(product, legacy, label)
    })?;
    normalize_array(root, "sales", "backup", |detail, label| {
        normalize_sale_detail(detail, legacy, label)
    })?;
    normalize_array(root, "stock_movements", "backup", |movement, label| {
        normalize_movement(movement, legacy, label)
    })?;
    normalize_array(root, "reservations", "backup", |reservation, label| {
        normalize_reservation(reservation, legacy, label)
    })?;
    normalize_array(
        root,
        "reservation_consumptions",
        "backup",
        |consumption, label| normalize_consumption(consumption, legacy, label),
    )?;
    normalize_array(root, "transfers", "backup", |transfer, label| {
        normalize_transfer(transfer, legacy, label)
    })?;
    root.insert("format_version".to_owned(), json!(BACKUP_FORMAT_VERSION));
    Ok(value)
}

/// Parsea un respaldo HTTP y devuelve siempre el DTO interno v3.
pub fn parse_backup(body: &Value) -> AppResult<Backup> {
    let version = body
        .get("format_version")
        .and_then(Value::as_u64)
        .ok_or_else(|| invalid("backup.format_version debe ser 1, 2 o 3"))?;
    let legacy = match version {
        1 | 2 => true,
        3 => false,
        _ => {
            return Err(invalid(format!(
                "formato de respaldo {version} no compatible"
            )))
        }
    };
    let normalized = normalize_value(body.clone(), legacy)?;
    serde_json::from_value(normalized)
        .map_err(|error| invalid(format!("Solicitud JSON no válida: {error}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn legacy_backup() -> Value {
        json!({
            "format_version": 2,
            "created_at": "2026-12-18T12:00:00Z",
            "products": [{
                "id": "p1", "sku": "A-1", "name": "Producto", "category": null,
                "price_cents": 100, "standard_cost_cents": 50,
                "stock_on_hand": 4, "stock_reserved": 1,
                "low_stock_threshold": 2, "active": true, "revision": 1,
                "updated_at": "2026-12-18T12:00:00Z"
            }],
            "sales": [{
                "sale": {
                    "id": "s1", "branch_id": "main", "total_cents": 300,
                    "revision": 1, "created_at": "2026-12-18T12:00:00Z",
                    "lines": [{
                        "id": "l1", "product_id": "p1", "quantity": 3,
                        "unit_price_cents": 100, "line_total_cents": 300
                    }]
                },
                "metadata": {
                    "sale_id": "s1", "status": "completed", "customer_id": null,
                    "payment_method": null, "notes": null, "discount_cents": 0,
                    "tax_cents": 0, "revision": 1,
                    "updated_at": "2026-12-18T12:00:00Z", "cancelled_at": null,
                    "cancellation_reason": null
                }
            }],
            "customers": [],
            "settings": {
                "currency": "USD", "locale": "es-ES", "time_zone": "UTC",
                "utc_offset_minutes": 0
            },
            "stock_movements": [{
                "id": "m1", "product_id": "p1", "quantity_delta": -2,
                "reason": "venta", "created_at": "2026-12-18T12:00:00Z"
            }],
            "reservations": [{
                "id": "r1", "product_id": "p1", "quantity": 2,
                "consumed_quantity": 1, "status": "active", "sale_id": "s1",
                "created_at": "2026-12-18T12:00:00Z",
                "updated_at": "2026-12-18T12:00:00Z"
            }],
            "reservation_consumptions": [{
                "reservation_id": "r1", "sale_id": "s1", "quantity": 1
            }],
            "transfers": [{
                "id": "t1", "product_id": "p1", "from_branch_id": "main",
                "to_branch_id": "branch-2", "quantity": 1, "status": "pending",
                "created_at": "2026-12-18T12:00:00Z", "completed_at": null
            }]
        })
    }

    #[test]
    fn legacy_v2_converts_all_physical_fields_without_changing_money() {
        let backup = parse_backup(&legacy_backup()).unwrap();
        assert_eq!(backup.format_version, BACKUP_FORMAT_VERSION);
        assert_eq!(backup.products[0].stock_on_hand, 4_000);
        assert_eq!(backup.products[0].stock_reserved, 1_000);
        assert_eq!(backup.products[0].low_stock_threshold, 2_000);
        assert_eq!(backup.sales[0].sale.lines[0].quantity, 3_000);
        assert_eq!(backup.sales[0].sale.lines[0].line_total_cents, 300);
        assert_eq!(backup.stock_movements[0].quantity_delta, -2_000);
        assert_eq!(backup.reservations[0].quantity, 2_000);
        assert_eq!(backup.reservations[0].consumed_quantity, 1_000);
        assert_eq!(backup.reservation_consumptions[0].quantity, 1_000);
        assert_eq!(backup.transfers[0].quantity, 1_000);
    }

    #[test]
    fn defaults_missing_legacy_monetary_adjustments() {
        let mut backup = legacy_backup();
        let metadata = backup["sales"][0]["metadata"].as_object_mut().unwrap();
        metadata.remove("discount_cents");
        metadata.remove("tax_cents");
        let parsed = parse_backup(&backup).unwrap();
        assert_eq!(parsed.sales[0].metadata.discount_cents, 0);
        assert_eq!(parsed.sales[0].metadata.tax_cents, 0);
    }

    #[test]
    fn rejects_mixed_or_legacy_fields_in_v3() {
        let mut mixed = legacy_backup();
        mixed["products"][0]["stock_on_hand_milesimas"] = json!(4_000);
        assert!(parse_backup(&mixed).is_err());

        let mut v3 = legacy_backup();
        v3["format_version"] = json!(3);
        assert!(parse_backup(&v3).is_err());

        let normalized = normalize_value(legacy_backup(), true).unwrap();
        assert!(parse_backup(&normalized).is_ok());

        let mut wrong_total = legacy_backup();
        wrong_total["sales"][0]["sale"]["total_cents"] = json!(301);
        assert!(parse_backup(&wrong_total).is_err());
    }

    #[test]
    fn rejects_unknown_versions_and_overflow() {
        let mut unknown = legacy_backup();
        unknown["format_version"] = json!(9);
        assert!(parse_backup(&unknown).is_err());

        let mut overflow = legacy_backup();
        overflow["products"][0]["stock_on_hand"] = json!(i64::MAX);
        assert!(parse_backup(&overflow).is_err());
    }
}
