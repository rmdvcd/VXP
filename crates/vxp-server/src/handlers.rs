use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{any, get, post},
    Json, Router,
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::json;
use vxp_core::{
    extra::{
        AdvancedReport, AuditEvent, Backup, CancelSaleInput, Contact, ContactInput,
        PurchaseOrder, PurchaseOrderInput, SaleDetail, Settings,
    },
    model::{NewProduct, Product, Role, Sale, SaleLineInput},
};

use crate::{
    auth::{
        authenticate, authenticate_admin, create_session, hash_password, hash_token, require_role,
        verify_password, AuthUser,
    },
    db::{Summary, UserRecord},
    error::{AppError, AppResult},
    extended::{ContactKind, ExtendedSyncChanges, RestoreResult},
    AppState,
};

#[derive(Debug, Deserialize)]
struct CredentialsRequest {
    username: String,
    password: String,
}

#[derive(Debug, Deserialize)]
struct ProductRequest {
    sku: String,
    name: String,
    category: Option<String>,
    price_cents: i64,
    stock_on_hand: i64,
    low_stock_threshold: i64,
    expected_revision: Option<u64>,
}

impl ProductRequest {
    fn into_new_product(self) -> NewProduct {
        NewProduct {
            sku: self.sku,
            name: self.name,
            category: self.category,
            price_cents: self.price_cents,
            stock_on_hand: self.stock_on_hand,
            low_stock_threshold: self.low_stock_threshold,
        }
    }
}

#[derive(Debug, Deserialize)]
struct StockRequest {
    delta: i64,
    reason: String,
    expected_revision: u64,
}

#[derive(Debug, Deserialize)]
struct SaleRequest {
    lines: Vec<SaleLineInput>,
    #[serde(flatten)]
    options: vxp_core::extra::SaleOptions,
}

fn decode_body<T: DeserializeOwned>(body: &serde_json::Value) -> AppResult<T> {
    serde_json::from_value(body.clone())
        .map_err(|error| AppError::Validation(format!("Solicitud JSON no válida: {error}")))
}

async fn offload_blocking<T, F>(operation: F) -> AppResult<T>
where
    T: Send + 'static,
    F: FnOnce() -> AppResult<T> + Send + 'static,
{
    tokio::task::spawn_blocking(operation)
        .await
        .map_err(|_| AppError::Internal("No se pudo completar la operación segura".into()))?
}

#[derive(Debug, Deserialize)]
struct RevisionQuery {
    expected_revision: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct ContactQuery {
    #[serde(default)]
    include_inactive: bool,
}

#[derive(Debug, Deserialize)]
struct AdvancedReportQuery {
    from: Option<i64>,
    to: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct ProductQuery {
    search: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SyncQuery {
    since: Option<i64>,
    #[serde(default)]
    all_now: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct UserRequest {
    username: String,
    password: String,
    role: String,
}

#[derive(Debug, Serialize)]
struct UserResponse {
    id: String,
    username: String,
    role: Role,
}

#[derive(Debug, Serialize)]
struct AuthResponse {
    token: String,
    user: UserResponse,
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/healthz", get(health))
        .route("/api/auth/status", get(auth_status))
        .route("/api/auth/setup", post(setup))
        .route("/api/auth/login", post(login))
        .route("/api/auth/logout", post(logout))
        .route("/api/me", get(me))
        .route("/api/products", get(list_products).post(create_product))
        .route(
            "/api/products/{id}",
            get(get_product).put(update_product).delete(delete_product),
        )
        .route("/api/products/{id}/stock", post(adjust_stock))
        .route("/api/sales", get(list_sales).post(create_sale))
        .route("/api/sales/{id}", get(get_sale))
        .route("/api/sales/{id}/cancel", post(cancel_sale))
        .route("/api/customers", get(list_customers).post(create_customer))
        .route(
            "/api/customers/{id}",
            get(get_customer).put(update_customer).delete(delete_customer),
        )
        .route("/api/suppliers", get(list_suppliers).post(create_supplier))
        .route(
            "/api/suppliers/{id}",
            get(get_supplier).put(update_supplier).delete(delete_supplier),
        )
        .route("/api/purchase-orders", get(list_purchase_orders).post(create_purchase_order))
        .route("/api/purchase-orders/{id}", get(get_purchase_order))
        .route("/api/purchase-orders/{id}/receive", post(receive_purchase_order))
        .route("/api/settings", get(get_settings).put(update_settings))
        .route("/api/reports/advanced", get(advanced_report))
        .route("/api/audit", get(list_audit))
        .route("/api/backup", get(backup))
        .route("/api/backup/restore", post(restore_backup))
        .route("/api/reports/summary", get(summary))
        .route("/api/reports/low-stock", get(low_stock))
        .route("/api/export/products.csv", get(export_products))
        .route("/api/export/sales.csv", get(export_sales))
        .route("/api/export/products.json", get(export_products_json))
        .route("/api/export/sales.json", get(export_sales_json))
        .route("/api/sync/changes", get(sync_changes))
        .route("/api/users", get(list_users).post(create_user))
        .route("/api/openapi.json", get(openapi))
        // Estos fallbacks internos impiden que el static-web devuelva HTML para API desconocidas.
        .route("/api", any(api_not_found))
        .route("/api/{*path}", any(api_not_found))
        .with_state(state)
}

async fn api_not_found() -> StatusCode {
    StatusCode::NOT_FOUND
}

async fn health(State(state): State<AppState>) -> AppResult<Json<serde_json::Value>> {
    let db = state.db()?;
    let _: i64 = db.conn().query_row("SELECT 1", [], |row| row.get(0))?;
    Ok(Json(json!({
        "status": "ok",
        "database": "ok",
        "time": chrono::Utc::now().to_rfc3339(),
    })))
}

async fn auth_status(State(state): State<AppState>) -> AppResult<Json<serde_json::Value>> {
    let db = state.db()?;
    Ok(Json(json!({ "needs_setup": db.user_count()? == 0 })))
}

async fn setup(
    State(state): State<AppState>,
    Json(request): Json<CredentialsRequest>,
) -> AppResult<(StatusCode, Json<AuthResponse>)> {
    {
        let db = state.db()?;
        if db.user_count()? != 0 {
            return Err(AppError::Conflict(
                "Ya existe una instalación configurada".into(),
            ));
        }
    }
    // No mantenemos el Mutex de SQLite mientras Argon2 ocupa un worker.
    let password_hash = offload_blocking({
        let password = request.password.clone();
        move || hash_password(&password)
    })
    .await?;
    let mut db = state.db()?;
    // La segunda comprobación cierra la carrera entre dos instalaciones.
    if db.user_count()? != 0 {
        return Err(AppError::Conflict(
            "Ya existe una instalación configurada".into(),
        ));
    }
    let user = db.create_user(&request.username, password_hash, "admin")?;
    let token = create_session(&mut db, &user.id)?;
    Ok((
        StatusCode::CREATED,
        Json(AuthResponse {
            token,
            user: user_response(user)?,
        }),
    ))
}

async fn login(
    State(state): State<AppState>,
    Json(request): Json<CredentialsRequest>,
) -> AppResult<Json<AuthResponse>> {
    let user = {
        let db = state.db()?;
        db.find_user_by_username(request.username.trim())?
            .ok_or(AppError::Unauthorized)?
    };
    let valid = offload_blocking({
        let password = request.password.clone();
        let password_hash = user.password_hash.clone();
        move || Ok(verify_password(&password, &password_hash))
    })
    .await?;
    if !valid {
        return Err(AppError::Unauthorized);
    }
    let mut db = state.db()?;
    let token = create_session(&mut db, &user.id)?;
    Ok(Json(AuthResponse {
        token,
        user: user_response(user)?,
    }))
}

async fn logout(State(state): State<AppState>, headers: HeaderMap) -> AppResult<StatusCode> {
    let db = state.db()?;
    let _user = authorize(&db, &headers)?;
    let token = bearer(&headers).ok_or(AppError::Unauthorized)?;
    db.conn().execute(
        "DELETE FROM sessions WHERE token_hash=?1",
        rusqlite::params![hash_token(token)],
    )?;
    Ok(StatusCode::NO_CONTENT)
}

async fn me(State(state): State<AppState>, headers: HeaderMap) -> AppResult<Json<UserResponse>> {
    let db = state.db()?;
    let user = authorize(&db, &headers)?;
    Ok(Json(UserResponse {
        id: user.id,
        username: user.username,
        role: user.role,
    }))
}

async fn list_products(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ProductQuery>,
) -> AppResult<Json<Vec<Product>>> {
    let db = state.db()?;
    let _user = authorize(&db, &headers)?;
    let mut products = db.list_products()?;
    if let Some(search) = query.search.filter(|value| !value.trim().is_empty()) {
        let needle = search.to_lowercase();
        products.retain(|product| {
            product.name.to_lowercase().contains(&needle)
                || product.sku.to_lowercase().contains(&needle)
                || product
                    .category
                    .as_deref()
                    .unwrap_or_default()
                    .to_lowercase()
                    .contains(&needle)
        });
    }
    Ok(Json(products))
}

async fn get_product(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> AppResult<Json<Product>> {
    let db = state.db()?;
    let _user = authorize(&db, &headers)?;
    Ok(Json(db.get_product(&id)?.ok_or(AppError::NotFound)?))
}

async fn create_product(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> AppResult<(StatusCode, Json<Product>)> {
    let request: ProductRequest = decode_body(&body)?;
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_role(&user, &[Role::Admin, Role::Manager])?;
    let operation_key = operation_key(&user, &headers)?;
    let product = db.create_product_with_raw_body(
        request.into_new_product(),
        operation_key.as_deref(),
        &body,
    )?;
    Ok((StatusCode::CREATED, Json(product)))
}

async fn update_product(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> AppResult<Json<Product>> {
    let request: ProductRequest = decode_body(&body)?;
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_role(&user, &[Role::Admin, Role::Manager])?;
    let expected = request
        .expected_revision
        .ok_or_else(|| AppError::Validation("expected_revision es obligatorio".into()))?;
    let operation_key = operation_key(&user, &headers)?;
    let product = db.update_product_with_raw_body(
        &id,
        request.into_new_product(),
        expected,
        operation_key.as_deref(),
        &body,
    )?;
    Ok(Json(product))
}

async fn delete_product(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(query): Query<RevisionQuery>,
) -> AppResult<StatusCode> {
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_role(&user, &[Role::Admin, Role::Manager])?;
    let expected = query
        .expected_revision
        .ok_or_else(|| AppError::Validation("expected_revision es obligatorio".into()))?;
    let operation_key = operation_key(&user, &headers)?;
    db.delete_product(&id, expected, operation_key.as_deref())?;
    // El reintento idempotente conserva la respuesta original: 204 sin cuerpo.
    Ok(StatusCode::NO_CONTENT)
}

async fn adjust_stock(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> AppResult<Json<Product>> {
    let request: StockRequest = decode_body(&body)?;
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_role(&user, &[Role::Admin, Role::Manager, Role::Operator])?;
    let operation_key = operation_key(&user, &headers)?;
    let product = db.adjust_stock_with_raw_body(
        &id,
        request.delta,
        &request.reason,
        request.expected_revision,
        operation_key.as_deref(),
        &body,
    )?;
    Ok(Json(product))
}

async fn list_sales(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> AppResult<Json<Vec<Sale>>> {
    let db = state.db()?;
    let _user = authorize(&db, &headers)?;
    Ok(Json(db.list_sales()?))
}

async fn create_sale(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> AppResult<(StatusCode, Json<Sale>)> {
    let request: SaleRequest = decode_body(&body)?;
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_role(&user, &[Role::Admin, Role::Manager, Role::Operator])?;
    let operation_key = operation_key(&user, &headers)?;
    let sale = db.create_sale_with_options_and_raw_body(
        request.lines,
        request.options,
        operation_key.as_deref(),
        &body,
    )?;
    Ok((StatusCode::CREATED, Json(sale)))
}

async fn summary(State(state): State<AppState>, headers: HeaderMap) -> AppResult<Json<Summary>> {
    let db = state.db()?;
    let _user = authorize(&db, &headers)?;
    Ok(Json(db.summary()?))
}

async fn low_stock(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> AppResult<Json<Vec<Product>>> {
    let db = state.db()?;
    let _user = authorize(&db, &headers)?;
    Ok(Json(db.low_stock_products()?))
}

async fn export_products(State(state): State<AppState>, headers: HeaderMap) -> AppResult<Response> {
    let db = state.db()?;
    let _user = authorize(&db, &headers)?;
    let products = db.list_products()?;
    let mut csv =
        String::from("id,sku,nombre,categoria,precio_centavos,existencias,reservadas,revision\n");
    for product in products {
        csv.push_str(&format!(
            "{},{},{},{},{},{},{},{}\n",
            csv_cell(&product.id),
            csv_cell(&product.sku),
            csv_cell(&product.name),
            csv_cell(product.category.as_deref().unwrap_or("")),
            product.price_cents,
            product.stock_on_hand,
            product.stock_reserved,
            product.revision,
        ));
    }
    Ok(csv_response("vxp-productos.csv", csv))
}

async fn export_sales(State(state): State<AppState>, headers: HeaderMap) -> AppResult<Response> {
    let db = state.db()?;
    let _user = authorize(&db, &headers)?;
    let sales = db.list_sales()?;
    let mut csv = String::from("id,fecha,total_centavos,lineas\n");
    for sale in sales {
        csv.push_str(&format!(
            "{},{},{},{}\n",
            csv_cell(&sale.id),
            sale.created_at.to_rfc3339(),
            sale.total_cents,
            sale.lines.len(),
        ));
    }
    Ok(csv_response("vxp-ventas.csv", csv))
}

async fn export_products_json(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> AppResult<Response> {
    let db = state.db()?;
    let _user = authorize(&db, &headers)?;
    Ok(json_download("vxp-productos.json", db.list_products()?))
}

async fn export_sales_json(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> AppResult<Response> {
    let db = state.db()?;
    let _user = authorize(&db, &headers)?;
    Ok(json_download("vxp-ventas.json", db.list_sales()?))
}

async fn sync_changes(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<SyncQuery>,
) -> AppResult<Json<ExtendedSyncChanges>> {
    let db = state.db()?;
    let _user = authorize(&db, &headers)?;
    let since = if query.all_now.unwrap_or(false) {
        // Una instantánea completa no depende de una marca temporal previa.
        i64::MIN
    } else {
        query.since.unwrap_or(0)
    };
    Ok(Json(db.sync_changes_extended(since)?))
}

async fn list_users(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> AppResult<Json<Vec<UserResponse>>> {
    let db = state.db()?;
    let _user = authenticate_admin(&db, authorization(&headers))?;
    db.list_users()?
        .into_iter()
        .map(user_response)
        .collect::<AppResult<Vec<_>>>()
        .map(Json)
}

async fn create_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<UserRequest>,
) -> AppResult<(StatusCode, Json<UserResponse>)> {
    {
        let db = state.db()?;
        authenticate_admin(&db, authorization(&headers))?;
    }
    let password_hash = offload_blocking({
        let password = request.password.clone();
        move || hash_password(&password)
    })
    .await?;
    let mut db = state.db()?;
    authenticate_admin(&db, authorization(&headers))?;
    let created = db.create_user(&request.username, password_hash, &request.role)?;
    Ok((StatusCode::CREATED, Json(user_response(created)?)))
}

async fn list_contacts_impl(
    state: AppState,
    headers: HeaderMap,
    query: ContactQuery,
    kind: ContactKind,
) -> AppResult<Json<Vec<Contact>>> {
    let db = state.db()?;
    let _user = authorize(&db, &headers)?;
    Ok(Json(db.list_contacts(kind, query.include_inactive)?))
}

async fn list_customers(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ContactQuery>,
) -> AppResult<Json<Vec<Contact>>> {
    list_contacts_impl(state, headers, query, ContactKind::Customer).await
}

async fn list_suppliers(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ContactQuery>,
) -> AppResult<Json<Vec<Contact>>> {
    list_contacts_impl(state, headers, query, ContactKind::Supplier).await
}

async fn get_contact_impl(
    state: AppState,
    headers: HeaderMap,
    id: String,
    kind: ContactKind,
) -> AppResult<Json<Contact>> {
    let db = state.db()?;
    let _user = authorize(&db, &headers)?;
    Ok(Json(db.get_contact(kind, &id)?.ok_or(AppError::NotFound)?))
}

async fn get_customer(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> AppResult<Json<Contact>> {
    get_contact_impl(state, headers, id, ContactKind::Customer).await
}

async fn get_supplier(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> AppResult<Json<Contact>> {
    get_contact_impl(state, headers, id, ContactKind::Supplier).await
}

async fn create_contact_impl(
    state: AppState,
    headers: HeaderMap,
    body: serde_json::Value,
    kind: ContactKind,
) -> AppResult<(StatusCode, Json<Contact>)> {
    let input: ContactInput = decode_body(&body)?;
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_role(&user, &[Role::Admin, Role::Manager])?;
    let operation_key = operation_key(&user, &headers)?;
    let contact = db.create_contact(
        kind,
        input,
        operation_key.as_deref(),
        &body,
        &user.id,
    )?;
    Ok((StatusCode::CREATED, Json(contact)))
}

async fn create_customer(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> AppResult<(StatusCode, Json<Contact>)> {
    create_contact_impl(state, headers, body, ContactKind::Customer).await
}

async fn create_supplier(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> AppResult<(StatusCode, Json<Contact>)> {
    create_contact_impl(state, headers, body, ContactKind::Supplier).await
}

async fn update_contact_impl(
    state: AppState,
    headers: HeaderMap,
    id: String,
    body: serde_json::Value,
    kind: ContactKind,
) -> AppResult<Json<Contact>> {
    let input: ContactInput = decode_body(&body)?;
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_role(&user, &[Role::Admin, Role::Manager])?;
    let operation_key = operation_key(&user, &headers)?;
    let contact = db.update_contact(
        kind,
        &id,
        input,
        operation_key.as_deref(),
        &body,
        &user.id,
    )?;
    Ok(Json(contact))
}

async fn update_customer(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> AppResult<Json<Contact>> {
    update_contact_impl(state, headers, id, body, ContactKind::Customer).await
}

async fn update_supplier(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> AppResult<Json<Contact>> {
    update_contact_impl(state, headers, id, body, ContactKind::Supplier).await
}

async fn delete_contact_impl(
    state: AppState,
    headers: HeaderMap,
    id: String,
    query: RevisionQuery,
    kind: ContactKind,
) -> AppResult<StatusCode> {
    let expected = query
        .expected_revision
        .ok_or_else(|| AppError::Validation("expected_revision es obligatorio".into()))?;
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_role(&user, &[Role::Admin, Role::Manager])?;
    let operation_key = operation_key(&user, &headers)?;
    let body = serde_json::json!({ "expected_revision": expected });
    db.deactivate_contact(
        kind,
        &id,
        expected,
        operation_key.as_deref(),
        &body,
        &user.id,
    )?;
    Ok(StatusCode::NO_CONTENT)
}

async fn delete_customer(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(query): Query<RevisionQuery>,
) -> AppResult<StatusCode> {
    delete_contact_impl(state, headers, id, query, ContactKind::Customer).await
}

async fn delete_supplier(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(query): Query<RevisionQuery>,
) -> AppResult<StatusCode> {
    delete_contact_impl(state, headers, id, query, ContactKind::Supplier).await
}

async fn list_purchase_orders(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> AppResult<Json<Vec<PurchaseOrder>>> {
    let db = state.db()?;
    let _user = authorize(&db, &headers)?;
    Ok(Json(db.list_purchase_orders()?))
}

async fn get_purchase_order(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> AppResult<Json<PurchaseOrder>> {
    let db = state.db()?;
    let _user = authorize(&db, &headers)?;
    Ok(Json(db.get_purchase_order(&id)?))
}

async fn create_purchase_order(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> AppResult<(StatusCode, Json<PurchaseOrder>)> {
    let input: PurchaseOrderInput = decode_body(&body)?;
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_role(&user, &[Role::Admin, Role::Manager])?;
    let operation_key = operation_key(&user, &headers)?;
    let order = db.create_purchase_order(
        input,
        operation_key.as_deref(),
        &body,
        &user.id,
    )?;
    Ok((StatusCode::CREATED, Json(order)))
}

async fn receive_purchase_order(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> AppResult<Json<PurchaseOrder>> {
    let query: RevisionQuery = decode_body(&body)?;
    let expected = query
        .expected_revision
        .ok_or_else(|| AppError::Validation("expected_revision es obligatorio".into()))?;
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_role(&user, &[Role::Admin, Role::Manager])?;
    let operation_key = operation_key(&user, &headers)?;
    let order = db.receive_purchase_order(
        &id,
        expected,
        operation_key.as_deref(),
        &body,
        &user.id,
    )?;
    Ok(Json(order))
}

async fn get_sale(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> AppResult<Json<SaleDetail>> {
    let db = state.db()?;
    let _user = authorize(&db, &headers)?;
    Ok(Json(db.get_sale_detail(&id)?))
}

async fn cancel_sale(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> AppResult<Json<SaleDetail>> {
    let input: CancelSaleInput = decode_body(&body)?;
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_role(&user, &[Role::Admin, Role::Manager])?;
    let operation_key = operation_key(&user, &headers)?;
    let detail = db.cancel_sale(
        &id,
        input.expected_revision,
        &input.reason,
        operation_key.as_deref(),
        &body,
        &user.id,
    )?;
    Ok(Json(detail))
}

async fn get_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> AppResult<Json<Settings>> {
    let db = state.db()?;
    let _user = authorize(&db, &headers)?;
    Ok(Json(db.get_settings()?))
}

async fn update_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> AppResult<Json<Settings>> {
    let settings: Settings = decode_body(&body)?;
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_role(&user, &[Role::Admin])?;
    let operation_key = operation_key(&user, &headers)?;
    Ok(Json(db.update_settings(
        settings,
        operation_key.as_deref(),
        &body,
        &user.id,
    )?))
}

async fn advanced_report(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<AdvancedReportQuery>,
) -> AppResult<Json<AdvancedReport>> {
    let db = state.db()?;
    let _user = authorize(&db, &headers)?;
    let to = query.to.unwrap_or_else(|| chrono::Utc::now().timestamp_millis());
    let from = query
        .from
        .unwrap_or_else(|| to - chrono::Duration::days(30).num_milliseconds());
    Ok(Json(db.advanced_report(from, to)?))
}

async fn list_audit(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> AppResult<Json<Vec<AuditEvent>>> {
    let db = state.db()?;
    authenticate_admin(&db, authorization(&headers))?;
    Ok(Json(db.list_audit_events()?))
}

async fn backup(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> AppResult<Response> {
    let db = state.db()?;
    authenticate_admin(&db, authorization(&headers))?;
    Ok(json_download("vxp-backup.json", db.backup()?))
}

async fn restore_backup(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> AppResult<Json<RestoreResult>> {
    let backup: Backup = decode_body(&body)?;
    let mut db = state.db()?;
    let user = authenticate_admin(&db, authorization(&headers))?;
    let operation_key = operation_key(&user, &headers)?;
    Ok(Json(db.restore_backup(
        backup,
        operation_key.as_deref(),
        &body,
        &user.id,
    )?))
}

async fn openapi() -> Json<serde_json::Value> {
    let document = serde_json::from_str(include_str!("../../../packages/api/openapi.json"))
        .unwrap_or_else(|_| {
            json!({
                "openapi": "3.1.0",
                "info": { "title": "VXP API", "version": "0.1.0" }
            })
        });
    Json(document)
}

fn operation_key(user: &AuthUser, headers: &HeaderMap) -> AppResult<Option<String>> {
    let Some(key) = headers.get("Idempotency-Key") else {
        return Ok(None);
    };
    let key = key
        .to_str()
        .map_err(|_| {
            AppError::Validation("Idempotency-Key no es una cabecera ASCII válida".into())
        })?
        .trim();
    if key.is_empty() || key.len() > 128 {
        return Err(AppError::Validation(
            "Idempotency-Key debe tener entre 1 y 128 caracteres".into(),
        ));
    }
    // La clave se guarda por usuario; método y ruta forman parte de la
    // solicitud guardada para detectar también una operación diferente.
    Ok(Some(format!("{}:{key}", user.id)))
}

fn authorize(db: &crate::db::Database, headers: &HeaderMap) -> AppResult<AuthUser> {
    authenticate(db, authorization(headers))
}

fn authorization(headers: &HeaderMap) -> Option<&str> {
    headers.get(header::AUTHORIZATION)?.to_str().ok()
}

fn bearer(headers: &HeaderMap) -> Option<&str> {
    crate::auth::bearer_token(authorization(headers))
}

fn user_response(user: UserRecord) -> AppResult<UserResponse> {
    Ok(UserResponse {
        id: user.id,
        username: user.username,
        role: parse_role(&user.role)?,
    })
}

fn parse_role(value: &str) -> AppResult<Role> {
    match value {
        "admin" => Ok(Role::Admin),
        "manager" => Ok(Role::Manager),
        "operator" => Ok(Role::Operator),
        "reader" => Ok(Role::Reader),
        _ => Err(AppError::Internal("Rol desconocido".into())),
    }
}

fn csv_cell(value: &str) -> String {
    let formula = value.starts_with('=')
        || value.starts_with('+')
        || value.starts_with('-')
        || value.starts_with('@')
        || value.starts_with('\t')
        || value.starts_with('\r');
    let value = if formula {
        format!("'{value}")
    } else {
        value.to_owned()
    };
    if value.contains(',') || value.contains('"') || value.contains('\n') || value.contains('\r') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value
    }
}

fn json_download<T: Serialize>(filename: &str, value: T) -> Response {
    let mut response = Json(value).into_response();
    response.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&format!("attachment; filename=\"{filename}\""))
            .unwrap_or_else(|_| HeaderValue::from_static("attachment")),
    );
    response
}

fn csv_response(filename: &str, body: String) -> Response {
    let mut response = body.into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    response.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&format!("attachment; filename=\"{filename}\""))
            .unwrap_or_else(|_| HeaderValue::from_static("attachment")),
    );
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Database;

    #[test]
    fn csv_cells_escape_special_characters() {
        assert_eq!(csv_cell("simple"), "simple");
        assert_eq!(csv_cell("a,b"), "\"a,b\"");
        assert_eq!(csv_cell("a\"b"), "\"a\"\"b\"");
        assert_eq!(csv_cell("=1+1"), "'=1+1");
        assert_eq!(csv_cell("a\rb"), "\"a\rb\"");
    }

    #[test]
    fn idempotency_keys_are_scoped_to_user_and_validated() {
        let user = AuthUser {
            id: "user-1".into(),
            username: "admin".into(),
            role: Role::Admin,
        };
        let mut headers = HeaderMap::new();
        assert_eq!(operation_key(&user, &headers).unwrap(), None);
        headers.insert("Idempotency-Key", HeaderValue::from_static(" retry-key "));
        assert_eq!(
            operation_key(&user, &headers).unwrap().as_deref(),
            Some("user-1:retry-key")
        );
        let too_long = HeaderValue::from_str(&"x".repeat(129)).unwrap();
        headers.insert("Idempotency-Key", too_long);
        assert!(operation_key(&user, &headers).is_err());
    }

    #[test]
    fn bearer_token_authorizes_session() {
        let mut db = Database::in_memory().unwrap();
        let user = db
            .create_user(
                "admin",
                hash_password("ClavePrueba-2026!").unwrap(),
                "admin",
            )
            .unwrap();
        let token = create_session(&mut db, &user.id).unwrap();
        let mut headers = HeaderMap::new();
        headers.insert(
            header::AUTHORIZATION,
            HeaderValue::from_str(&format!("Bearer {token}")).unwrap(),
        );
        let authenticated = authorize(&db, &headers).unwrap();
        assert_eq!(authenticated.username, "admin");
    }
}
