use std::str::FromStr as _;

use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use vxp_core::model::{DeviceRole, NewProduct, Product, Role, Sale, SaleLineInput};

use crate::{
    auth::{
        authenticate, authenticate_connection_admin, create_device_session, create_session,
        hash_password, hash_token, require_role, verify_password, AuthUser,
    },
    db::{DeviceInfo, PairingChallenge, Summary, UserRecord},
    error::{AppError, AppResult},
    AppState,
};

#[derive(Debug, Deserialize)]
struct CredentialsRequest {
    username: String,
    password: String,
    /// Token de conexión emitido por el emparejamiento; no es el bearer comercial.
    device_token: Option<String>,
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
}

#[derive(Debug, Deserialize)]
struct RevisionQuery {
    expected_revision: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct ProductQuery {
    search: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SyncQuery {
    since: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct PairingChallengeRequest {
    base_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct PairingCompleteRequest {
    token: String,
    name: String,
    #[serde(default = "default_device_role")]
    role: DeviceRole,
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

#[derive(Debug, Serialize)]
struct DeviceCredentialsResponse {
    id: String,
    name: String,
    role: DeviceRole,
    token: String,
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
        .route("/api/reports/summary", get(summary))
        .route("/api/reports/low-stock", get(low_stock))
        .route("/api/export/products.csv", get(export_products))
        .route("/api/export/sales.csv", get(export_sales))
        .route("/api/export/products.json", get(export_products_json))
        .route("/api/export/sales.json", get(export_sales_json))
        .route("/api/sync/changes", get(sync_changes))
        .route("/api/pairing/challenge", post(pairing_challenge))
        .route("/api/pairing/complete", post(complete_pairing))
        .route("/api/devices", get(list_devices))
        .route("/api/devices/{id}", axum::routing::delete(revoke_device))
        .route("/api/users", get(list_users).post(create_user))
        .route("/api/openapi.json", get(openapi))
        .with_state(state)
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
    let mut db = state.db()?;
    if db.user_count()? != 0 {
        return Err(AppError::Conflict("Ya existe una instalación configurada".into()));
    }
    let device_id = match request.device_token.as_deref() {
        Some(device_token) => Some(
            db.device_id_for_token(device_token)?
                .ok_or(AppError::Unauthorized)?,
        ),
        None => None,
    };
    let password_hash = hash_password(&request.password)?;
    let user = db.create_user(&request.username, password_hash, "admin")?;
    let token = match device_id {
        Some(device_id) => create_device_session(&mut *db, &user.id, &device_id)?,
        None => create_session(&mut *db, &user.id)?,
    };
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
    let mut db = state.db()?;
    let user = db
        .find_user_by_username(request.username.trim())?
        .ok_or(AppError::Unauthorized)?;
    if !verify_password(&request.password, &user.password_hash) {
        return Err(AppError::Unauthorized);
    }
    let token = match request.device_token.as_deref() {
        Some(device_token) => {
            let device_id = db
                .device_id_for_token(device_token)?
                .ok_or(AppError::Unauthorized)?;
            create_device_session(&mut *db, &user.id, &device_id)?
        }
        None => create_session(&mut *db, &user.id)?,
    };
    Ok(Json(AuthResponse {
        token,
        user: user_response(user)?,
    }))
}

async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> AppResult<StatusCode> {
    let db = state.db()?;
    let _user = authorize(&db, &headers)?;
    let token = bearer(&headers).ok_or(AppError::Unauthorized)?;
    db.conn().execute(
        "DELETE FROM sessions WHERE token_hash=?1",
        rusqlite::params![hash_token(token)],
    )?;
    Ok(StatusCode::NO_CONTENT)
}

async fn me(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> AppResult<Json<UserResponse>> {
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
    Json(request): Json<ProductRequest>,
) -> AppResult<(StatusCode, Json<Product>)> {
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_role(&user, &[Role::Admin, Role::Manager])?;
    let product = db.create_product(request.into_new_product())?;
    Ok((StatusCode::CREATED, Json(product)))
}

async fn update_product(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<ProductRequest>,
) -> AppResult<Json<Product>> {
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_role(&user, &[Role::Admin, Role::Manager])?;
    let expected = request
        .expected_revision
        .ok_or_else(|| AppError::Validation("expected_revision es obligatorio".into()))?;
    let product = db.update_product(&id, request.into_new_product(), expected)?;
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
    db.delete_product(&id, expected)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn adjust_stock(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<StockRequest>,
) -> AppResult<Json<Product>> {
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_role(&user, &[Role::Admin, Role::Manager, Role::Operator])?;
    let product = db.adjust_stock(&id, request.delta, &request.reason, request.expected_revision)?;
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
    Json(request): Json<SaleRequest>,
) -> AppResult<(StatusCode, Json<Sale>)> {
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_role(&user, &[Role::Admin, Role::Manager, Role::Operator])?;
    let sale = db.create_sale(request.lines)?;
    Ok((StatusCode::CREATED, Json(sale)))
}

async fn summary(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> AppResult<Json<Summary>> {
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

async fn export_products(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> AppResult<Response> {
    let db = state.db()?;
    let _user = authorize(&db, &headers)?;
    let products = db.list_products()?;
    let mut csv = String::from(
        "id,sku,nombre,categoria,precio_centavos,existencias,reservadas,revision\n",
    );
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

async fn export_sales(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> AppResult<Response> {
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
) -> AppResult<Json<crate::db::SyncChanges>> {
    let db = state.db()?;
    let _user = authorize(&db, &headers)?;
    Ok(Json(db.sync_changes(query.since.unwrap_or(0))?))
}

async fn pairing_challenge(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<PairingChallengeRequest>,
) -> AppResult<Json<PairingChallenge>> {
    let mut db = state.db()?;
    let _user = authenticate_connection_admin(&db, authorization(&headers))?;
    let base_url = request
        .base_url
        .or_else(|| std::env::var("VXP_PUBLIC_URL").ok())
        .or_else(|| {
            headers
                .get(header::HOST)
                .and_then(|value| value.to_str().ok())
                .map(|host| format!("http://{host}"))
        })
        .unwrap_or_else(|| "http://127.0.0.1:8787".into());
    db.create_pairing_challenge(&base_url).map(Json)
}

async fn complete_pairing(
    State(state): State<AppState>,
    Json(request): Json<PairingCompleteRequest>,
) -> AppResult<Json<DeviceCredentialsResponse>> {
    let mut db = state.db()?;
    let credentials = db.complete_pairing(&request.token, &request.name, request.role)?;
    Ok(Json(DeviceCredentialsResponse {
        id: credentials.id,
        name: credentials.name,
        role: credentials.role,
        token: credentials.token,
    }))
}

async fn list_devices(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> AppResult<Json<Vec<DeviceInfo>>> {
    let db = state.db()?;
    let _user = authenticate_connection_admin(&db, authorization(&headers))?;
    db.list_devices().map(Json)
}

async fn list_users(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> AppResult<Json<Vec<UserResponse>>> {
    let db = state.db()?;
    let _user = authenticate_connection_admin(&db, authorization(&headers))?;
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
    let mut db = state.db()?;
    let _user = authenticate_connection_admin(&db, authorization(&headers))?;
    let password_hash = hash_password(&request.password)?;
    let created = db.create_user(&request.username, password_hash, &request.role)?;
    Ok((StatusCode::CREATED, Json(user_response(created)?)))
}

async fn revoke_device(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    let mut db = state.db()?;
    let _user = authenticate_connection_admin(&db, authorization(&headers))?;
    db.revoke_device(&id)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn openapi() -> Json<serde_json::Value> {
    let document = serde_json::from_str(include_str!("../../../packages/api/openapi.json"))
        .unwrap_or_else(|_| json!({
            "openapi": "3.1.0",
            "info": { "title": "VXP API", "version": "0.1.0" }
        }));
    Json(document)
}

fn authorize(db: &crate::db::Database, headers: &HeaderMap) -> AppResult<AuthUser> {
    authenticate(db, authorization(headers))
}

fn authorization(headers: &HeaderMap) -> Option<&str> {
    headers.get(header::AUTHORIZATION)?.to_str().ok()
}

fn bearer(headers: &HeaderMap) -> Option<&str> {
    authorization(headers)?.strip_prefix("Bearer ")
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

fn default_device_role() -> DeviceRole {
    DeviceRole::Secondary
}

fn csv_cell(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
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
    }

    #[test]
    fn bearer_token_authorizes_session() {
        let mut db = Database::in_memory().unwrap();
        let user = db
            .create_user("admin", hash_password("ClavePrueba-2026!").unwrap(), "admin")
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
