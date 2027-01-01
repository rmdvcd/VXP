use axum::{
    body::Bytes,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{header, HeaderMap, HeaderName, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{any, delete, get, post, put},
    Json, Router,
};
use rusqlite::OptionalExtension;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::json;
use vxp_web_core::{
    extra::{
        AdvancedReport, AuditEvent, Branch, CancelSaleInput, Contact, ContactInput, SaleDetail,
        Settings, StockReservation, StockTransfer,
    },
    model::{Capability, NewProduct, Permission, Product, Role, Sale, SaleLineInput},
};

use crate::{
    auth::{
        authenticate, authenticate_admin, capabilities_for, create_session, encode_capabilities,
        encode_permissions, ensure_capability_delegation, ensure_override_delegation,
        hash_password, hash_token, require_any_capability, require_capability, verify_password,
        AuthUser, BOOTSTRAP_ADMIN_PIN, BOOTSTRAP_ADMIN_USERNAME, DUMMY_PASSWORD_HASH,
    },
    business::{self, CashAction, Module},
    db::{Summary, UserRecord},
    error::{AppError, AppResult},
    extended::{record_audit_conn, ContactKind, ExtendedSyncChanges, RestoreResult},
    AppState,
};

#[derive(Debug, Deserialize)]
struct CredentialsRequest {
    username: String,
    password: String,
}

#[derive(Debug, Deserialize)]
struct OwnerSetupRequest {
    admin_username: String,
    admin_password: String,
    username: String,
    password: String,
    #[serde(default)]
    password_confirmation: Option<String>,
}

const MAX_USERNAME_CHARS: usize = 64;
const MAX_PASSWORD_CHARS: usize = 128;
const AUTH_BODY_BYTES: usize = 4_096;
/// Backup/restore puede contener varios años de movimientos; 64 MiB es un
/// límite explícito amplia, no el default de Axum de 2 MiB.
pub const MAX_BODY_BYTES: usize = 64 * 1024 * 1024;

fn is_pin(value: &str, digits: u8) -> bool {
    value.chars().count() == usize::from(digits) && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn validate_credentials(request: &CredentialsRequest, setup: bool) -> AppResult<()> {
    let username_length = request.username.trim().chars().count();
    if username_length == 0 || username_length > MAX_USERNAME_CHARS {
        return Err(AppError::Validation(format!(
            "El usuario debe tener entre 1 y {MAX_USERNAME_CHARS} caracteres"
        )));
    }
    let password_length = request.password.chars().count();
    if password_length > MAX_PASSWORD_CHARS || (setup && !is_pin(&request.password, 6)) {
        return Err(AppError::Validation(if setup {
            "El PIN del administrador debe tener 6 dígitos numéricos".to_owned()
        } else {
            format!("La contraseña no puede superar {MAX_PASSWORD_CHARS} caracteres")
        }));
    }
    Ok(())
}

fn validate_bootstrap_credentials(request: &CredentialsRequest) -> AppResult<()> {
    validate_credentials(request, true)?;
    if !request
        .username
        .trim()
        .eq_ignore_ascii_case(BOOTSTRAP_ADMIN_USERNAME)
        || request.password != BOOTSTRAP_ADMIN_PIN
    {
        return Err(AppError::Validation(
            "Las credenciales de configuración inicial no son válidas".into(),
        ));
    }
    Ok(())
}

fn validate_owner_setup(request: &OwnerSetupRequest) -> AppResult<()> {
    validate_credentials(
        &CredentialsRequest {
            username: request.admin_username.clone(),
            password: request.admin_password.clone(),
        },
        false,
    )?;
    validate_credentials(
        &CredentialsRequest {
            username: request.username.clone(),
            password: request.password.clone(),
        },
        true,
    )?;
    if request
        .password_confirmation
        .as_deref()
        .is_some_and(|confirmation| confirmation != request.password)
    {
        return Err(AppError::Validation(
            "La confirmación del PIN del Jefe no coincide".into(),
        ));
    }
    Ok(())
}

fn validate_password_for_role(password: &str, role: Role) -> AppResult<()> {
    // Las contraseñas legacy ya almacenadas siguen funcionando al iniciar
    // sesión. Toda contraseña nueva o cambiada debe ser el PIN exacto del rol.
    if is_pin(password, role.pin_digits()) {
        return Ok(());
    }
    Err(AppError::Validation(format!(
        "El PIN de {role:?} debe tener {} dígitos numéricos",
        role.pin_digits()
    )))
}

fn validate_new_user(request: &UserRequest) -> AppResult<()> {
    let username_length = request.username.trim().chars().count();
    if username_length == 0 || username_length > MAX_USERNAME_CHARS {
        return Err(AppError::Validation(format!(
            "El usuario debe tener entre 1 y {MAX_USERNAME_CHARS} caracteres"
        )));
    }
    let role =
        Role::parse(&request.role).ok_or_else(|| AppError::Validation("Rol no válido".into()))?;
    if role.is_legacy() {
        return Err(AppError::Validation(
            "Las altas nuevas solo admiten los ocho roles de la matriz".into(),
        ));
    }
    validate_password_for_role(&request.password, role)
}

fn auth_key(username: &str) -> String {
    format!("auth:{}", username.trim().to_lowercase())
}

const DEFAULT_PAGE_SIZE: usize = 50;
const MAX_PAGE_SIZE: usize = 100;
const RESERVATION_WRITE_CAPABILITIES: &[Capability] =
    &[Capability::SalesWrite, Capability::StockAdjust];

struct Page<T> {
    items: Vec<T>,
    total: usize,
    limit: usize,
    offset: usize,
    requested: bool,
}

impl PaginationQuery {
    fn requested(&self) -> bool {
        self.limit.is_some() || self.offset.is_some()
    }

    fn limit(&self) -> usize {
        self.limit
            .unwrap_or(DEFAULT_PAGE_SIZE)
            .clamp(1, MAX_PAGE_SIZE)
    }

    fn offset(&self) -> usize {
        self.offset.unwrap_or(0)
    }
}

fn page_from_parts<T>(items: Vec<T>, total: usize, query: &PaginationQuery) -> Page<T> {
    Page {
        items,
        total,
        limit: query.limit(),
        offset: query.offset(),
        requested: query.requested(),
    }
}

fn paginate<T>(items: Vec<T>, query: &PaginationQuery) -> Page<T> {
    let total = items.len();
    if !query.requested() {
        // Compatibilidad: los clientes que no piden página reciben todo.
        return page_from_parts(items, total, query);
    }
    let page = page_from_parts(Vec::new(), total, query);
    Page {
        items: items
            .into_iter()
            .skip(page.offset)
            .take(page.limit)
            .collect(),
        ..page
    }
}

fn pagination_response<T: Serialize>(page: Page<T>) -> AppResult<Response> {
    let Page {
        items,
        total,
        limit,
        offset,
        requested,
    } = page;
    let mut response = (StatusCode::OK, Json(items)).into_response();
    let headers = response.headers_mut();
    headers.insert(
        HeaderName::from_static("x-total-count"),
        HeaderValue::from_str(&total.to_string()).unwrap_or_else(|_| HeaderValue::from_static("0")),
    );
    if requested {
        headers.insert(
            HeaderName::from_static("x-limit"),
            HeaderValue::from_str(&limit.to_string())
                .unwrap_or_else(|_| HeaderValue::from_static("50")),
        );
        headers.insert(
            HeaderName::from_static("x-offset"),
            HeaderValue::from_str(&offset.to_string())
                .unwrap_or_else(|_| HeaderValue::from_static("0")),
        );
    }
    Ok(response)
}

fn record_auth_audit(state: &AppState, actor_id: &str, action: &str, username: &str) {
    // La auditoría es best-effort: un fallo de escritura no convierte un 401
    // esperado en un error interno ni expone la contraseña.
    if let Ok(db) = state.db() {
        let _ = record_audit_conn(db.conn(), actor_id, action, "auth", username);
    }
}

fn register_auth_failure(
    state: &AppState,
    key: &str,
    actor_id: &str,
    username: &str,
    operation: &str,
) -> AppResult<Option<u64>> {
    let retry_after = state.auth_rate()?.record_failure(key);
    let action = if retry_after.is_some() {
        format!("{operation}_blocked")
    } else {
        format!("{operation}_failed")
    };
    record_auth_audit(state, actor_id, &action, username);
    Ok(retry_after)
}

#[derive(Debug, Deserialize)]
struct ProductRequest {
    sku: String,
    #[serde(default)]
    codigo_barras: Option<String>,
    name: String,
    category: Option<String>,
    price_cents: i64,
    #[serde(default)]
    standard_cost_cents: i64,
    #[serde(rename = "stock_on_hand_milesimas")]
    stock_on_hand: i64,
    #[serde(rename = "low_stock_threshold_milesimas")]
    low_stock_threshold: i64,
    expected_revision: Option<u64>,
}

impl ProductRequest {
    fn into_new_product(self) -> NewProduct {
        NewProduct {
            sku: self.sku,
            codigo_barras: self.codigo_barras,
            name: self.name,
            category: self.category,
            price_cents: self.price_cents,
            standard_cost_cents: self.standard_cost_cents,
            stock_on_hand: self.stock_on_hand,
            low_stock_threshold: self.low_stock_threshold,
        }
    }
}

#[derive(Debug, Deserialize)]
struct StockRequest {
    #[serde(rename = "delta_milesimas")]
    delta: i64,
    reason: String,
    expected_revision: u64,
}

#[derive(Debug, Deserialize)]
struct ReservationRequest {
    #[serde(rename = "quantity_milesimas")]
    quantity: i64,
    expected_revision: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct TransferRequest {
    product_id: String,
    to_branch_id: String,
    #[serde(rename = "quantity_milesimas")]
    quantity: i64,
    expected_revision: u64,
}

#[derive(Debug, Deserialize)]
struct TransferCompleteRequest {
    expected_revision: u64,
}

#[derive(Debug, Deserialize)]
struct SaleRequest {
    lines: Vec<SaleLineInput>,
    #[serde(flatten)]
    options: vxp_web_core::extra::SaleOptions,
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
    limit: Option<usize>,
    offset: Option<usize>,
}

#[derive(Debug, Deserialize)]
struct AdvancedReportQuery {
    from: Option<i64>,
    to: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct ProductQuery {
    search: Option<String>,
    limit: Option<usize>,
    offset: Option<usize>,
}

#[derive(Debug, Default, Deserialize)]
struct PaginationQuery {
    limit: Option<usize>,
    offset: Option<usize>,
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
    /// Omiso hereda el rol; una lista vacía concede ningún módulo.
    permissions: Option<Vec<String>>,
    /// Capacidades granulares; no se combina con `permissions` en una misma solicitud.
    #[serde(default)]
    capabilities: Option<Vec<String>>,
}

/// Distingue una actualización omitida de un `null` explícito. En la API de
/// usuarios, omitido y `null` conservan el override; `reset_permissions`
/// quita el override y una lista combinada con reset se rechaza.
#[derive(Debug, Default)]
enum PermissionUpdate {
    #[default]
    Omitted,
    Null,
    Values(Vec<String>),
}

impl<'de> Deserialize<'de> for PermissionUpdate {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let values = Option::<Vec<String>>::deserialize(deserializer)?;
        Ok(match values {
            Some(values) => Self::Values(values),
            None => Self::Null,
        })
    }
}

#[derive(Debug, Deserialize)]
struct UserUpdateRequest {
    role: Option<String>,
    active: Option<bool>,
    password: Option<String>,
    #[serde(default)]
    permissions: PermissionUpdate,
    #[serde(default)]
    capabilities: PermissionUpdate,
    #[serde(default)]
    reset_permissions: bool,
}

/// `None` conserva el override; `Some(None)` restaura la herencia; una cadena
/// dentro del segundo `Some` guarda una lista normalizada.
fn resolve_permission_update(
    permissions: PermissionUpdate,
    reset_permissions: bool,
) -> AppResult<Option<Option<String>>> {
    match (permissions, reset_permissions) {
        (PermissionUpdate::Values(values), false) => Ok(Some(Some(encode_permissions(&values)?))),
        (PermissionUpdate::Values(_), true) => Err(AppError::Validation(
            "No combina una lista de permisos con reset_permissions".into(),
        )),
        (PermissionUpdate::Null, false) | (PermissionUpdate::Omitted, false) => Ok(None),
        (PermissionUpdate::Null, true) | (PermissionUpdate::Omitted, true) => Ok(Some(None)),
    }
}

fn resolve_authorization_update(
    permissions: PermissionUpdate,
    capabilities: PermissionUpdate,
    reset_permissions: bool,
) -> AppResult<Option<Option<String>>> {
    let has_legacy_values = matches!(&permissions, PermissionUpdate::Values(_));
    let has_granular_values = matches!(&capabilities, PermissionUpdate::Values(_));
    if has_legacy_values && has_granular_values {
        return Err(AppError::Validation(
            "No combines permissions y capabilities en una misma actualización".into(),
        ));
    }
    if has_granular_values {
        return match (capabilities, reset_permissions) {
            (PermissionUpdate::Values(values), false) => {
                Ok(Some(Some(encode_capabilities(&values)?)))
            }
            (PermissionUpdate::Values(_), true) => Err(AppError::Validation(
                "No combina una lista de capacidades con reset_permissions".into(),
            )),
            _ => Ok(None),
        };
    }
    if has_legacy_values {
        return resolve_permission_update(permissions, reset_permissions);
    }
    // Null y omisión conservan el override; reset_permissions es la única
    // forma de volver a heredar cuando no se envía una lista.
    if reset_permissions {
        Ok(Some(None))
    } else {
        Ok(None)
    }
}

#[derive(Debug, Serialize)]
struct UserResponse {
    id: String,
    username: String,
    role: Role,
    active: bool,
    branch_ids: Vec<String>,
    permissions: Vec<Permission>,
    capabilities: Vec<Capability>,
    permissions_overridden: bool,
}

#[derive(Debug, Serialize)]
struct AuthResponse {
    token: String,
    user: UserResponse,
}

#[derive(Debug, Serialize)]
struct BranchListResponse {
    branches: Vec<Branch>,
    active_branch_id: String,
}

#[derive(Debug, Deserialize)]
struct BranchRequest {
    name: String,
}

#[derive(Debug, Deserialize)]
struct BranchAssignmentsRequest {
    branch_ids: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct BusinessDataRequest {
    data: serde_json::Value,
    expected_revision: Option<u64>,
}

#[derive(Debug, Default, Deserialize)]
struct BusinessListQuery {
    include_deleted: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
struct BusinessDeleteQuery {
    expected_revision: Option<u64>,
    permanent: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct BusinessActionRequest {
    expected_revision: u64,
}

#[derive(Debug, Deserialize)]
struct FiadoMovementRequest {
    kind: String,
    amount_cents: i64,
    reason: String,
    expected_revision: u64,
}

#[derive(Debug, Deserialize)]
struct ConvertRequest {
    amount_cents: i64,
}

#[derive(Debug, Default, Deserialize)]
struct MovementListQuery {
    include_deleted: Option<bool>,
}

pub fn router(state: AppState) -> Router {
    // El límite se aplica solo a credenciales; backups y demás cuerpos
    // conservan su límite global independiente.
    let auth_routes = Router::new()
        .route("/api/auth/setup", post(setup))
        .route("/api/auth/owner-setup", post(owner_setup))
        .route("/api/auth/login", post(login))
        .layer(DefaultBodyLimit::max(AUTH_BODY_BYTES));
    Router::new()
        .merge(auth_routes)
        .route("/healthz", get(health))
        .route("/api/auth/status", get(auth_status))
        .route("/api/auth/logout", post(logout))
        .route("/api/me", get(me))
        .route("/api/branches", get(list_branches).post(create_branch))
        .route("/api/users/{id}/branches", put(update_user_branches))
        .route("/api/products", get(list_products).post(create_product))
        .route("/api/products/trash", get(list_product_trash))
        .route(
            "/api/products/{id}",
            get(get_product).put(update_product).delete(delete_product),
        )
        .route("/api/products/{id}/restore", post(restore_product))
        .route("/api/products/{id}/purge", delete(purge_product))
        .route("/api/products/{id}/stock", post(adjust_stock))
        .route("/api/products/{id}/reservations", post(create_reservation))
        .route("/api/reservations", get(list_reservations))
        .route("/api/reservations/{id}", delete(release_reservation))
        .route("/api/movements", get(list_movements))
        .route(
            "/api/movements/{id}",
            get(get_movement).delete(delete_movement),
        )
        .route("/api/movements/{id}/restore", post(restore_movement))
        .route("/api/movements/{id}/purge", delete(purge_movement))
        .route(
            "/api/stock/transfers",
            get(list_transfers).post(create_transfer),
        )
        .route(
            "/api/stock/transfers/{id}/complete",
            post(complete_transfer),
        )
        .route("/api/sales", get(list_sales).post(create_sale))
        .route("/api/sales/{id}", get(get_sale))
        .route("/api/sales/{id}/cancel", post(cancel_sale))
        .route("/api/customers", get(list_customers).post(create_customer))
        .route(
            "/api/customers/{id}",
            get(get_customer)
                .put(update_customer)
                .delete(delete_customer),
        )
        .route("/api/settings", get(get_settings).put(update_settings))
        .route("/api/reports/advanced", get(advanced_report))
        .route("/api/audit", get(list_audit))
        .route("/api/backup", get(backup).post(create_backup))
        .route("/api/backup/restore", post(restore_backup))
        .route("/api/system/health", get(system_health))
        .route(
            "/api/business/{module}",
            get(list_business).post(create_business),
        )
        .route(
            "/api/business/{module}/{id}",
            get(get_business)
                .put(update_business)
                .delete(delete_business),
        )
        .route(
            "/api/business/{module}/{id}/restore",
            post(restore_business),
        )
        .route("/api/business/{module}/{id}/close", post(close_business))
        .route("/api/business/{module}/{id}/reopen", post(reopen_business))
        .route(
            "/api/business/fiados/{id}/movements",
            post(add_fiado_movement),
        )
        .route(
            "/api/business/monedas/{id}/convert",
            post(convert_business_money),
        )
        .route("/api/business/impresiones/{id}/print", get(print_business))
        .route("/api/reports/summary", get(summary))
        .route("/api/reports/low-stock", get(low_stock))
        .route("/api/export/products.csv", get(export_products))
        .route("/api/export/sales.csv", get(export_sales))
        .route("/api/export/products.json", get(export_products_json))
        .route("/api/export/sales.json", get(export_sales_json))
        .route("/api/sync/changes", get(sync_changes))
        .route("/api/users", get(list_users).post(create_user))
        .route("/api/users/{id}", put(update_user))
        .route("/api/openapi.json", get(openapi))
        // Estos fallbacks internos impiden que el static-web devuelva HTML para
        // rutas de API o health checks desconocidas.
        .route("/api", any(api_not_found))
        .route("/api/{*path}", any(api_not_found))
        .route("/healthz/{*path}", any(api_not_found))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .with_state(state)
}

async fn api_not_found(_body: Bytes) -> StatusCode {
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
    Ok(Json(json!({
        "needs_setup": db.user_count()? == 0,
        "needs_owner_setup": !db.has_active_role(Role::Jefe)?
    })))
}

async fn setup(
    State(state): State<AppState>,
    Json(request): Json<CredentialsRequest>,
) -> AppResult<(StatusCode, Json<AuthResponse>)> {
    validate_bootstrap_credentials(&request)?;
    let key = auth_key(&request.username);
    state.auth_rate()?.check(&key)?;
    {
        let db = state.db()?;
        if db.user_count()? != 0 {
            let normalized = request.username.trim().to_lowercase();
            if let Some(retry_after) =
                register_auth_failure(&state, &key, "anonymous", &normalized, "setup")?
            {
                return Err(AppError::TooManyRequests { retry_after });
            }
            return Err(AppError::Conflict(
                "Ya existe una instalación configurada".into(),
            ));
        }
    }
    // No mantenemos el Mutex de SQLite mientras Argon2 ocupa un worker.
    let password_hash = offload_blocking(|| hash_password(BOOTSTRAP_ADMIN_PIN)).await?;
    let mut db = state.db()?;
    // La segunda comprobación cierra la carrera entre dos instalaciones.
    if db.user_count()? != 0 {
        return Err(AppError::Conflict(
            "Ya existe una instalación configurada".into(),
        ));
    }
    let user = db.create_user(BOOTSTRAP_ADMIN_USERNAME, password_hash, "admin")?;
    let token = create_session(&mut db, &user.id)?;
    state.auth_rate()?.reset(&key);
    Ok((
        StatusCode::CREATED,
        Json(AuthResponse {
            token,
            user: user_response(&db, user)?,
        }),
    ))
}

async fn owner_setup(
    State(state): State<AppState>,
    Json(request): Json<OwnerSetupRequest>,
) -> AppResult<(StatusCode, Json<AuthResponse>)> {
    validate_owner_setup(&request)?;
    let key = auth_key(&request.admin_username);
    state.auth_rate()?.check(&key)?;
    let normalized = request.admin_username.trim().to_lowercase();

    // Una base legacy sin usuarios puede completar el mismo arranque con el
    // Admin de fábrica. Las bases nuevas ya lo crean al abrir SQLite.
    let needs_bootstrap = {
        let db = state.db()?;
        db.user_count()? == 0
    };
    if needs_bootstrap {
        let bootstrap_request = CredentialsRequest {
            username: request.admin_username.clone(),
            password: request.admin_password.clone(),
        };
        if validate_bootstrap_credentials(&bootstrap_request).is_err() {
            if let Some(retry_after) =
                register_auth_failure(&state, &key, "anonymous", &normalized, "owner_setup")?
            {
                return Err(AppError::TooManyRequests { retry_after });
            }
            return Err(AppError::Unauthorized);
        }
        let password_hash = offload_blocking(|| hash_password(BOOTSTRAP_ADMIN_PIN)).await?;
        let mut db = state.db()?;
        if db.user_count()? == 0 {
            db.create_user(BOOTSTRAP_ADMIN_USERNAME, password_hash, "admin")?;
        }
    }

    let admin_username = if needs_bootstrap {
        BOOTSTRAP_ADMIN_USERNAME
    } else {
        request.admin_username.trim()
    };
    let admin = {
        let db = state.db()?;
        db.find_user_by_username(admin_username)?
    };
    let password_hash = admin
        .as_ref()
        .map(|record| record.password_hash.clone())
        .unwrap_or_else(|| DUMMY_PASSWORD_HASH.to_owned());
    let valid = offload_blocking({
        let password = request.admin_password.clone();
        move || Ok(verify_password(&password, &password_hash))
    })
    .await?;
    let Some(admin) = admin else {
        if let Some(retry_after) =
            register_auth_failure(&state, &key, "anonymous", &normalized, "owner_setup")?
        {
            return Err(AppError::TooManyRequests { retry_after });
        }
        return Err(AppError::Unauthorized);
    };
    if !admin.active || Role::parse(&admin.role) != Some(Role::Admin) || !valid {
        if let Some(retry_after) =
            register_auth_failure(&state, &key, &admin.id, &normalized, "owner_setup")?
        {
            return Err(AppError::TooManyRequests { retry_after });
        }
        return Err(AppError::Unauthorized);
    }
    if !admin.capabilities()?.contains(&Capability::UsersManage) {
        return Err(AppError::Forbidden);
    }

    {
        let db = state.db()?;
        if db.has_active_role(Role::Jefe)? {
            return Err(AppError::Conflict(
                "Ya existe un Jefe activo para este negocio".into(),
            ));
        }
    }
    let password_hash = offload_blocking({
        let password = request.password.clone();
        move || hash_password(&password)
    })
    .await?;

    let mut db = state.db()?;
    // El Mutex de la base mantiene esta comprobación y el alta atomicas para
    // las peticiones del mismo servidor.
    if db.has_active_role(Role::Jefe)? {
        return Err(AppError::Conflict(
            "Ya existe un Jefe activo para este negocio".into(),
        ));
    }
    if db.find_user_by_username(request.username.trim())?.is_some() {
        return Err(AppError::Conflict("El usuario ya existe".into()));
    }
    let user = db.create_user(request.username.trim(), password_hash, "jefe")?;
    record_audit_conn(db.conn(), &user.id, "owner_setup", "user", &user.id)?;
    let token = create_session(&mut db, &user.id)?;
    state.auth_rate()?.reset(&key);
    Ok((
        StatusCode::CREATED,
        Json(AuthResponse {
            token,
            user: user_response(&db, user)?,
        }),
    ))
}

async fn login(
    State(state): State<AppState>,
    Json(request): Json<CredentialsRequest>,
) -> AppResult<Json<AuthResponse>> {
    validate_credentials(&request, false)?;
    let key = auth_key(&request.username);
    state.auth_rate()?.check(&key)?;
    let user = {
        let db = state.db()?;
        db.find_user_by_username(request.username.trim())?
    };
    let normalized = request.username.trim().to_lowercase();
    let password_hash = user
        .as_ref()
        .map(|record| record.password_hash.clone())
        .unwrap_or_else(|| DUMMY_PASSWORD_HASH.to_owned());
    // Tanto usuarios existentes como inexistentes ejecutan Argon2. El
    // resultado del hash dummy se descarta: nunca autenticará a un usuario
    // que no existe.
    let valid = offload_blocking({
        let password = request.password.clone();
        move || Ok(verify_password(&password, &password_hash))
    })
    .await?;
    let Some(user) = user else {
        let actor_id = "anonymous";
        if let Some(retry_after) =
            register_auth_failure(&state, &key, actor_id, &normalized, "login")?
        {
            return Err(AppError::TooManyRequests { retry_after });
        }
        return Err(AppError::Unauthorized);
    };
    if !user.active || !valid {
        if let Some(retry_after) =
            register_auth_failure(&state, &key, &user.id, &normalized, "login")?
        {
            return Err(AppError::TooManyRequests { retry_after });
        }
        return Err(AppError::Unauthorized);
    }
    state.auth_rate()?.reset(&key);
    let mut db = state.db()?;
    let token = create_session(&mut db, &user.id)?;
    Ok(Json(AuthResponse {
        token,
        user: user_response(&db, user)?,
    }))
}

async fn logout(State(state): State<AppState>, headers: HeaderMap) -> AppResult<StatusCode> {
    let db = state.db()?;
    let _user = authenticate(&db, authorization(&headers))?;
    let token = bearer(&headers).ok_or(AppError::Unauthorized)?;
    db.conn().execute(
        "DELETE FROM sessions WHERE token_hash=?1",
        rusqlite::params![hash_token(token)],
    )?;
    Ok(StatusCode::NO_CONTENT)
}

async fn me(State(state): State<AppState>, headers: HeaderMap) -> AppResult<Json<UserResponse>> {
    let db = state.db()?;
    let auth = authenticate(&db, authorization(&headers))?;
    let user = db
        .find_user_by_id(&auth.id)?
        .ok_or(AppError::Unauthorized)?;
    Ok(Json(user_response(&db, user)?))
}

async fn list_branches(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> AppResult<Json<BranchListResponse>> {
    let db = state.db()?;
    let user = authenticate(&db, authorization(&headers))?;
    let assigned = db.branch_ids_for_user(&user.id)?;
    let mut branches = db.list_branches()?;
    branches.retain(|branch| {
        branch.active && (user.role == Role::Admin || assigned.contains(&branch.id))
    });
    let requested = headers
        .get("x-branch-id")
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let active_branch_id = requested
        .filter(|requested| branches.iter().any(|branch| branch.id == *requested))
        .map(str::to_owned)
        .or_else(|| branches.first().map(|branch| branch.id.clone()))
        .unwrap_or_default();
    Ok(Json(BranchListResponse {
        branches,
        active_branch_id,
    }))
}

async fn create_branch(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<BranchRequest>,
) -> AppResult<(StatusCode, Json<Branch>)> {
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::SettingsManage)?;
    let branch = db.create_branch(&request.name)?;
    db.conn().execute(
        "INSERT OR IGNORE INTO user_branch_assignments(user_id,branch_id) VALUES(?1,?2)",
        rusqlite::params![user.id, branch.id],
    )?;
    record_audit_conn(db.conn(), &user.id, "create", "branch", &branch.id)?;
    Ok((StatusCode::CREATED, Json(branch)))
}

async fn update_user_branches(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<BranchAssignmentsRequest>,
) -> AppResult<StatusCode> {
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::UsersManage)?;
    let branch_ids = request
        .branch_ids
        .into_iter()
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    // La capa de persistencia repite la autorización del actuante para que una
    // llamada interna no pueda eludir el aislamiento por sucursal.
    db.set_user_branches(&user.id, &id, &branch_ids)?;
    record_audit_conn(db.conn(), &user.id, "assign_branches", "user", &id)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_products(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ProductQuery>,
) -> AppResult<Response> {
    let db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::InventoryRead)?;
    let search = query
        .search
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let pagination = PaginationQuery {
        limit: query.limit,
        offset: query.offset,
    };
    if pagination.requested() && search.is_none() {
        let (products, total) = db.list_products_page(pagination.limit(), pagination.offset())?;
        return pagination_response(page_from_parts(products, total, &pagination));
    }
    let mut products = db.list_products()?;
    if let Some(search) = search {
        let needle = search.to_lowercase();
        products.retain(|product| {
            product.name.to_lowercase().contains(&needle)
                || product.sku.to_lowercase().contains(&needle)
                || product
                    .codigo_barras
                    .as_deref()
                    .unwrap_or_default()
                    .to_lowercase()
                    .contains(&needle)
                || product
                    .category
                    .as_deref()
                    .unwrap_or_default()
                    .to_lowercase()
                    .contains(&needle)
        });
    }
    // La búsqueda Unicode se filtra como antes; solo después se aplica la página.
    pagination_response(paginate(products, &pagination))
}

async fn get_product(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> AppResult<Json<Product>> {
    let db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::InventoryRead)?;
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
    require_capability(&user, Capability::ProductsWrite)?;
    let operation_key = operation_key(&user, &headers, &db.active_branch())?;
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
    require_capability(&user, Capability::ProductsWrite)?;
    let expected = request
        .expected_revision
        .ok_or_else(|| AppError::Validation("expected_revision es obligatorio".into()))?;
    let operation_key = operation_key(&user, &headers, &db.active_branch())?;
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
    require_capability(&user, Capability::ProductsTrash)?;
    let expected = query
        .expected_revision
        .ok_or_else(|| AppError::Validation("expected_revision es obligatorio".into()))?;
    let operation_key = operation_key(&user, &headers, &db.active_branch())?;
    db.delete_product(&id, expected, operation_key.as_deref())?;
    // El reintento idempotente conserva la respuesta original: 204 sin cuerpo.
    Ok(StatusCode::NO_CONTENT)
}

async fn list_product_trash(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> AppResult<Json<Vec<Product>>> {
    let db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::InventoryRead)?;
    require_any_capability(
        &user,
        &[Capability::ProductsTrash, Capability::ProductsPurge],
    )?;
    Ok(Json(business::list_product_trash(&db)?))
}

async fn restore_product(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> AppResult<Json<Product>> {
    let request: BusinessActionRequest = decode_body(&body)?;
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::ProductsTrash)?;
    let operation_key = operation_key(&user, &headers, &db.active_branch())?;
    Ok(Json(business::restore_product(
        &mut db,
        &id,
        request.expected_revision,
        &user.id,
        operation_key.as_deref(),
        &body,
    )?))
}

async fn purge_product(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> AppResult<Json<serde_json::Value>> {
    let request: BusinessActionRequest = decode_body(&body)?;
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::ProductsPurge)?;
    let operation_key = operation_key(&user, &headers, &db.active_branch())?;
    Ok(Json(business::purge_product(
        &mut db,
        &id,
        request.expected_revision,
        &user.id,
        operation_key.as_deref(),
        &body,
    )?))
}

async fn list_movements(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<MovementListQuery>,
) -> AppResult<Json<Vec<vxp_web_core::extra::StockMovement>>> {
    let db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::MovementsRead)?;
    let include_deleted = query.include_deleted.unwrap_or(false);
    if include_deleted {
        require_any_capability(
            &user,
            &[Capability::MovementsWrite, Capability::MovementsPurge],
        )?;
    }
    Ok(Json(business::list_movements(&db, include_deleted)?))
}

async fn get_movement(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> AppResult<Json<vxp_web_core::extra::StockMovement>> {
    let db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::MovementsRead)?;
    let movement = business::get_movement(&db, &id)?;
    if movement.deleted_at.is_some() {
        require_any_capability(
            &user,
            &[Capability::MovementsWrite, Capability::MovementsPurge],
        )?;
    }
    Ok(Json(movement))
}

async fn delete_movement(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> AppResult<Json<vxp_web_core::extra::StockMovement>> {
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::MovementsWrite)?;
    let operation_key = operation_key(&user, &headers, &db.active_branch())?;
    Ok(Json(business::set_movement_deleted(
        &mut db,
        &id,
        true,
        &user.id,
        operation_key.as_deref(),
        &body,
    )?))
}

async fn restore_movement(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> AppResult<Json<vxp_web_core::extra::StockMovement>> {
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::MovementsWrite)?;
    let operation_key = operation_key(&user, &headers, &db.active_branch())?;
    Ok(Json(business::set_movement_deleted(
        &mut db,
        &id,
        false,
        &user.id,
        operation_key.as_deref(),
        &body,
    )?))
}

async fn purge_movement(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> AppResult<Json<serde_json::Value>> {
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::MovementsPurge)?;
    let operation_key = operation_key(&user, &headers, &db.active_branch())?;
    Ok(Json(business::purge_movement(
        &mut db,
        &id,
        &user.id,
        operation_key.as_deref(),
        &body,
    )?))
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
    require_capability(&user, Capability::StockAdjust)?;
    let operation_key = operation_key(&user, &headers, &db.active_branch())?;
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

async fn create_reservation(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> AppResult<(StatusCode, Json<StockReservation>)> {
    let request: ReservationRequest = decode_body(&body)?;
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_any_capability(&user, RESERVATION_WRITE_CAPABILITIES)?;
    let operation_key = operation_key(&user, &headers, &db.active_branch())?;
    let reservation = db.create_reservation(
        &id,
        request.quantity,
        request.expected_revision,
        operation_key.as_deref(),
        &body,
        &user.id,
    )?;
    Ok((StatusCode::CREATED, Json(reservation)))
}

async fn list_reservations(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> AppResult<Json<Vec<StockReservation>>> {
    let db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::InventoryRead)?;
    Ok(Json(db.list_reservations()?))
}

async fn release_reservation(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> AppResult<Json<StockReservation>> {
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_any_capability(&user, RESERVATION_WRITE_CAPABILITIES)?;
    let operation_key = operation_key(&user, &headers, &db.active_branch())?;
    Ok(Json(db.release_reservation(
        &id,
        operation_key.as_deref(),
        &body,
        &user.id,
    )?))
}

async fn list_transfers(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> AppResult<Json<Vec<StockTransfer>>> {
    let db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::InventoryRead)?;
    Ok(Json(db.list_transfers()?))
}

async fn create_transfer(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> AppResult<(StatusCode, Json<StockTransfer>)> {
    let request: TransferRequest = decode_body(&body)?;
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::StockWrite)?;
    let operation_key = operation_key(&user, &headers, &db.active_branch())?;
    let transfer = db.create_transfer(
        &request.product_id,
        &request.to_branch_id,
        request.quantity,
        request.expected_revision,
        operation_key.as_deref(),
        &body,
        &user.id,
    )?;
    Ok((StatusCode::CREATED, Json(transfer)))
}

async fn complete_transfer(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> AppResult<Json<StockTransfer>> {
    let request: TransferCompleteRequest = decode_body(&body)?;
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::StockWrite)?;
    let operation_key = operation_key(&user, &headers, &db.active_branch())?;
    Ok(Json(db.complete_transfer(
        &id,
        request.expected_revision,
        operation_key.as_deref(),
        &body,
        &user.id,
    )?))
}

async fn list_sales(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<PaginationQuery>,
) -> AppResult<Response> {
    let db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::MovementsRead)?;
    if query.requested() {
        let (sales, total) = db.list_sales_page(query.limit(), query.offset())?;
        return pagination_response(page_from_parts(sales, total, &query));
    }
    pagination_response(paginate(db.list_sales()?, &query))
}

async fn create_sale(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> AppResult<(StatusCode, Json<Sale>)> {
    let request: SaleRequest = decode_body(&body)?;
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::SalesWrite)?;
    let operation_key = operation_key(&user, &headers, &db.active_branch())?;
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
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::PanelRead)?;
    Ok(Json(db.summary()?))
}

async fn low_stock(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> AppResult<Json<Vec<Product>>> {
    let db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::InventoryRead)?;
    Ok(Json(db.low_stock_products()?))
}

async fn export_products(State(state): State<AppState>, headers: HeaderMap) -> AppResult<Response> {
    let db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::InventoryRead)?;
    let products = db.list_products()?;
    let mut csv = String::from(
        "id,sku,codigo_barras,nombre,categoria,precio_centavos,existencias_milesimas,reservadas_milesimas,revision\n",
    );
    for product in products {
        csv.push_str(&format!(
            "{},{},{},{},{},{},{},{},{}\n",
            csv_cell(&product.id),
            csv_cell(&product.sku),
            csv_cell(product.codigo_barras.as_deref().unwrap_or("")),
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
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::MovementsRead)?;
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
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::InventoryRead)?;
    Ok(json_download("vxp-productos.json", db.list_products()?))
}

async fn export_sales_json(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> AppResult<Response> {
    let db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::MovementsRead)?;
    Ok(json_download("vxp-ventas.json", db.list_sales()?))
}

async fn sync_changes(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<SyncQuery>,
) -> AppResult<Json<ExtendedSyncChanges>> {
    let db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::PanelRead)?;
    let since = if query.all_now.unwrap_or(false) {
        // Una instantánea completa no depende de una marca temporal previa.
        i64::MIN
    } else {
        query.since.unwrap_or(0)
    };
    let mut changes = db.sync_changes_extended(since)?;
    let can_read_inventory = user.has_capability(Capability::InventoryRead);
    let can_read_movements = user.has_capability(Capability::MovementsRead);
    let can_read_customers = user.has_capability(Capability::CustomersRead);
    // Sólo la cuenta técnica Admin puede consultar sucursales fuera de las
    // asignadas; Jefe y empleados conservan el aislamiento por sucursal.
    let can_manage_branches = user.role == Role::Admin;
    let can_view_product_trash = user.has_capability(Capability::ProductsTrash)
        || user.has_capability(Capability::ProductsPurge);
    let can_view_movement_trash = user.has_capability(Capability::MovementsWrite)
        || user.has_capability(Capability::MovementsPurge);
    let branch = db.active_branch();
    let assigned_branches = db.branch_ids_for_user(&user.id)?;

    // Una instantánea no debe convertir `panel_read` en acceso a todos los
    // módulos. Se conservan los campos del contrato, pero vacíos cuando el
    // usuario no tiene la capacidad correspondiente.
    if !can_read_inventory {
        changes.products.clear();
        changes.reservations.clear();
        changes.transfers.clear();
        changes.reservation_consumptions.clear();
    } else {
        // Los tombstones limpian la caché, pero los detalles inactivos sólo se
        // envían a quienes pueden consultar la papelera de productos.
        changes.products.retain(|product| {
            product.branch_id == branch && (product.active || can_view_product_trash)
        });
        changes
            .reservations
            .retain(|reservation| reservation.branch_id == branch);
        changes.transfers.retain(|transfer| {
            transfer.from_branch_id == branch || transfer.to_branch_id == branch
        });
        // list_reservation_consumptions ya aplica el JOIN por sucursal;
        // no se limita por la lista de reservas, que puede ser parcial.
    }
    if !can_read_movements {
        changes.sales.clear();
        changes.sale_details.clear();
        changes.stock_movements.clear();
    } else {
        changes.sales.retain(|sale| sale.branch_id == branch);
        changes
            .sale_details
            .retain(|detail| detail.sale.branch_id == branch);
        changes.stock_movements.retain(|movement| {
            movement.branch_id == branch
                && (movement.deleted_at.is_none() || can_view_movement_trash)
        });
    }
    if !can_read_customers {
        changes.customers.clear();
    } else {
        changes
            .customers
            .retain(|contact| contact.branch_id == branch);
    }
    changes.business_records.retain(|record| {
        if record.branch_id != branch {
            return false;
        }
        let Some(module) = Module::parse(&record.module) else {
            return false;
        };
        user.has_capability(module.read_capability())
            && (record.deleted_at.is_none() || module.can_view_deleted(&user))
    });
    changes.branches.retain(|branch| {
        branch.active && (can_manage_branches || assigned_branches.contains(&branch.id))
    });
    changes
        .tombstones
        .retain(|tombstone| match tombstone.entity_type.as_str() {
            "product" => can_read_inventory,
            "customer" => can_read_customers,
            "stock_movement" => can_read_movements,
            entity_type => entity_type
                .strip_prefix("business:")
                .and_then(Module::parse)
                .is_some_and(|module| user.has_capability(module.read_capability())),
        });
    Ok(Json(changes))
}

async fn list_users(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<PaginationQuery>,
) -> AppResult<Response> {
    let db = state.db()?;
    let actor = authenticate_admin(&db, authorization(&headers))?;
    if query.requested() {
        let (users, total) =
            db.list_users_page_for_actor(&actor.id, query.limit(), query.offset())?;
        let users = users
            .into_iter()
            .map(|user| user_response(&db, user))
            .collect::<AppResult<Vec<_>>>()?;
        return pagination_response(page_from_parts(users, total, &query));
    }
    let users = db
        .list_users_for_actor(&actor.id)?
        .into_iter()
        .map(|user| user_response(&db, user))
        .collect::<AppResult<Vec<_>>>()?;
    pagination_response(paginate(users, &query))
}

async fn create_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<UserRequest>,
) -> AppResult<(StatusCode, Json<UserResponse>)> {
    let actor = {
        let db = state.db()?;
        authenticate_admin(&db, authorization(&headers))?
    };
    validate_new_user(&request)?;
    let requested_role =
        Role::parse(&request.role).ok_or_else(|| AppError::Validation("Rol no válido".into()))?;
    if requested_role == Role::Admin && actor.role != Role::Admin {
        return Err(AppError::Forbidden);
    }
    let password_hash = offload_blocking({
        let password = request.password.clone();
        move || hash_password(&password)
    })
    .await?;
    let permission_overrides = match (
        request.permissions.as_deref(),
        request.capabilities.as_deref(),
    ) {
        (Some(_), Some(_)) => {
            return Err(AppError::Validation(
                "No combines permissions y capabilities al crear un usuario".into(),
            ));
        }
        (Some(values), None) => Some(encode_permissions(values)?),
        (None, Some(values)) => Some(encode_capabilities(values)?),
        (None, None) => None,
    };
    let mut db = state.db()?;
    let actor = authenticate_admin(&db, authorization(&headers))?;
    if requested_role == Role::Admin && actor.role != Role::Admin {
        return Err(AppError::Forbidden);
    }
    let capabilities = capabilities_for(requested_role, permission_overrides.as_deref())?;
    ensure_capability_delegation(actor.role, &actor.capabilities, &capabilities)?;
    ensure_override_delegation(actor.role, permission_overrides.as_deref())?;
    let created = db.create_user_with_permissions_for_actor(
        &actor.id,
        &request.username,
        password_hash,
        &request.role,
        permission_overrides.as_deref(),
    )?;
    Ok((StatusCode::CREATED, Json(user_response(&db, created)?)))
}

async fn update_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<UserUpdateRequest>,
) -> AppResult<Json<UserResponse>> {
    let role_for_password = {
        let db = state.db()?;
        let target = db.find_user_by_id(&id)?.ok_or(AppError::NotFound)?;
        match request.role.as_deref() {
            Some(role) => {
                let role = Role::parse(role)
                    .ok_or_else(|| AppError::Validation("Rol no válido".into()))?;
                let current_role = Role::parse(&target.role)
                    .ok_or_else(|| AppError::Internal("Rol desconocido".into()))?;
                if role.is_legacy() && role != current_role {
                    return Err(AppError::Validation(
                        "Solo los ocho roles de la matriz pueden asignarse".into(),
                    ));
                }
                role
            }
            None => Role::parse(&target.role)
                .ok_or_else(|| AppError::Internal("Rol desconocido".into()))?,
        }
    };
    let password_hash = if let Some(password) = request.password.clone() {
        validate_password_for_role(&password, role_for_password)?;
        Some(offload_blocking(move || hash_password(&password)).await?)
    } else {
        None
    };
    let permission_overrides = resolve_authorization_update(
        request.permissions,
        request.capabilities,
        request.reset_permissions,
    )?;
    let mut db = state.db()?;
    // Revalida el actor y el objetivo antes de calcular la delegación. La
    // autorización definitiva se repite dentro de la transacción de la BD.
    let actor = authenticate_admin(&db, authorization(&headers))?;
    let overrides = match permission_overrides.as_ref() {
        Some(inner) => {
            ensure_override_delegation(actor.role, inner.as_deref())?;
            Some(inner.as_deref())
        }
        None => None,
    };
    let updated = db.update_user_with_permissions(
        &actor.id,
        &id,
        request.role.as_deref(),
        request.active,
        password_hash,
        overrides,
    )?;
    Ok(Json(user_response(&db, updated)?))
}

async fn list_contacts_impl(
    state: AppState,
    headers: HeaderMap,
    query: ContactQuery,
    kind: ContactKind,
) -> AppResult<Response> {
    let db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::CustomersRead)?;
    let pagination = PaginationQuery {
        limit: query.limit,
        offset: query.offset,
    };
    if pagination.requested() {
        let (contacts, total) = db.list_contacts_page(
            kind,
            query.include_inactive,
            pagination.limit(),
            pagination.offset(),
        )?;
        return pagination_response(page_from_parts(contacts, total, &pagination));
    }
    pagination_response(paginate(
        db.list_contacts(kind, query.include_inactive)?,
        &pagination,
    ))
}

async fn list_customers(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ContactQuery>,
) -> AppResult<Response> {
    list_contacts_impl(state, headers, query, ContactKind::Customer).await
}

async fn get_contact_impl(
    state: AppState,
    headers: HeaderMap,
    id: String,
    kind: ContactKind,
) -> AppResult<Json<Contact>> {
    let db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::CustomersRead)?;
    Ok(Json(
        db.get_contact(kind, &id, false)?
            .ok_or(AppError::NotFound)?,
    ))
}

async fn get_customer(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> AppResult<Json<Contact>> {
    get_contact_impl(state, headers, id, ContactKind::Customer).await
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
    require_capability(&user, Capability::CustomersWrite)?;
    let operation_key = operation_key(&user, &headers, &db.active_branch())?;
    let contact = db.create_contact(kind, input, operation_key.as_deref(), &body, &user.id)?;
    Ok((StatusCode::CREATED, Json(contact)))
}

async fn create_customer(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> AppResult<(StatusCode, Json<Contact>)> {
    create_contact_impl(state, headers, body, ContactKind::Customer).await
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
    require_capability(&user, Capability::CustomersWrite)?;
    let operation_key = operation_key(&user, &headers, &db.active_branch())?;
    let contact = db.update_contact(kind, &id, input, operation_key.as_deref(), &body, &user.id)?;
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
    require_capability(&user, Capability::CustomersWrite)?;
    let operation_key = operation_key(&user, &headers, &db.active_branch())?;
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

async fn get_sale(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> AppResult<Json<SaleDetail>> {
    let db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::MovementsRead)?;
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
    require_capability(&user, Capability::MovementsWrite)?;
    let operation_key = operation_key(&user, &headers, &db.active_branch())?;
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
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::PanelRead)?;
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
    require_capability(&user, Capability::SettingsManage)?;
    let operation_key = operation_key(&user, &headers, &db.active_branch())?;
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
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::ReportsRead)?;
    let to = query
        .to
        .unwrap_or_else(|| chrono::Utc::now().timestamp_millis());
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
    let user = authenticate(&db, authorization(&headers))?;
    require_capability(&user, Capability::AuditRead)?;
    Ok(Json(db.list_audit_events()?))
}

async fn backup(State(state): State<AppState>, headers: HeaderMap) -> AppResult<Response> {
    let db = state.db()?;
    let user = authenticate(&db, authorization(&headers))?;
    require_capability(&user, Capability::BackupCreate)?;
    Ok(json_download(
        "vxp-backup.json",
        db.backup_for_actor(&user.id)?,
    ))
}

async fn restore_backup(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> AppResult<Json<RestoreResult>> {
    let backup = crate::backup::parse_backup(&body)?;
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::BackupRestore)?;
    if !backup.users.is_empty()
        && (user.role != Role::Admin || !user.has_capability(Capability::UsersManage))
    {
        return Err(AppError::Forbidden);
    }
    let operation_key = operation_key(&user, &headers, &db.active_branch())?;
    Ok(Json(db.restore_backup(
        backup,
        operation_key.as_deref(),
        &body,
        &user.id,
    )?))
}

fn business_module(value: &str) -> AppResult<Module> {
    Module::parse(value).ok_or_else(|| AppError::Validation("Módulo no válido".into()))
}

async fn list_business(
    State(state): State<AppState>,
    Path(module): Path<String>,
    Query(query): Query<BusinessListQuery>,
    headers: HeaderMap,
) -> AppResult<Json<Vec<vxp_web_core::BusinessRecord>>> {
    let db = state.db()?;
    let user = authorize(&db, &headers)?;
    let module = business_module(&module)?;
    module.authorize_read(&user)?;
    let include_deleted = query.include_deleted.unwrap_or(false);
    if include_deleted && !module.can_view_deleted(&user) {
        return Err(AppError::Forbidden);
    }
    Ok(Json(business::list_records(&db, module, include_deleted)?))
}

async fn get_business(
    State(state): State<AppState>,
    Path((module, id)): Path<(String, String)>,
    headers: HeaderMap,
) -> AppResult<Json<vxp_web_core::BusinessRecord>> {
    let db = state.db()?;
    let user = authorize(&db, &headers)?;
    let module = business_module(&module)?;
    module.authorize_read(&user)?;
    let record = business::get_record(&db, module, &id)?;
    if record.deleted_at.is_some() && !module.can_view_deleted(&user) {
        return Err(AppError::Forbidden);
    }
    Ok(Json(record))
}

async fn create_business(
    State(state): State<AppState>,
    Path(module): Path<String>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> AppResult<(StatusCode, Json<vxp_web_core::BusinessRecord>)> {
    let request: BusinessDataRequest = decode_body(&body)?;
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    let module = business_module(&module)?;
    module.authorize_write(&user)?;
    let operation_key = operation_key(&user, &headers, &db.active_branch())?;
    let record = business::create_record(
        &mut db,
        module,
        request.data,
        &user.id,
        operation_key.as_deref(),
        &body,
    )?;
    Ok((StatusCode::CREATED, Json(record)))
}

async fn update_business(
    State(state): State<AppState>,
    Path((module, id)): Path<(String, String)>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> AppResult<Json<vxp_web_core::BusinessRecord>> {
    let request: BusinessDataRequest = decode_body(&body)?;
    let expected_revision = request
        .expected_revision
        .ok_or_else(|| AppError::Validation("expected_revision es obligatorio".into()))?;
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    let module = business_module(&module)?;
    module.authorize_write(&user)?;
    let operation_key = operation_key(&user, &headers, &db.active_branch())?;
    Ok(Json(business::update_record(
        &mut db,
        module,
        &id,
        request.data,
        expected_revision,
        &user.id,
        operation_key.as_deref(),
        &body,
    )?))
}

async fn delete_business(
    State(state): State<AppState>,
    Path((module, id)): Path<(String, String)>,
    Query(query): Query<BusinessDeleteQuery>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> AppResult<Json<serde_json::Value>> {
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    let module = business_module(&module)?;
    let operation_key = operation_key(&user, &headers, &db.active_branch())?;
    let expected_revision = query
        .expected_revision
        .ok_or_else(|| AppError::Validation("expected_revision es obligatorio".into()))?;
    if query.permanent.unwrap_or(false) || module == Module::Licencia {
        module.authorize_read(&user)?;
        module.authorize_purge(&user)?;
        return Ok(Json(business::purge_record(
            &mut db,
            module,
            &id,
            expected_revision,
            &user.id,
            operation_key.as_deref(),
            &body,
        )?));
    }
    module.authorize_write(&user)?;
    let record = business::soft_delete_record(
        &mut db,
        module,
        &id,
        expected_revision,
        &user.id,
        operation_key.as_deref(),
        &body,
    )?;
    let value = serde_json::to_value(record).map_err(|error| {
        AppError::Internal(format!("No se pudo serializar el registro: {error}"))
    })?;
    Ok(Json(value))
}

async fn restore_business(
    State(state): State<AppState>,
    Path((module, id)): Path<(String, String)>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> AppResult<Json<vxp_web_core::BusinessRecord>> {
    let request: BusinessActionRequest = decode_body(&body)?;
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    let module = business_module(&module)?;
    module.authorize_write(&user)?;
    let operation_key = operation_key(&user, &headers, &db.active_branch())?;
    Ok(Json(business::restore_record(
        &mut db,
        module,
        &id,
        request.expected_revision,
        &user.id,
        operation_key.as_deref(),
        &body,
    )?))
}

async fn cash_action_impl(
    state: AppState,
    headers: HeaderMap,
    module: String,
    id: String,
    body: serde_json::Value,
    action: CashAction,
) -> AppResult<Json<vxp_web_core::BusinessRecord>> {
    let request: BusinessActionRequest = decode_body(&body)?;
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    let module = business_module(&module)?;
    if module != Module::Cuadre {
        return Err(AppError::NotFound);
    }
    match action {
        CashAction::Close => module.authorize_write(&user)?,
        CashAction::Reopen => {
            module.authorize_read(&user)?;
            require_capability(&user, Capability::CashReopen)?;
        }
    }
    let operation_key = operation_key(&user, &headers, &db.active_branch())?;
    Ok(Json(business::cash_action(
        &mut db,
        &id,
        action,
        request.expected_revision,
        &user.id,
        operation_key.as_deref(),
        &body,
    )?))
}

async fn close_business(
    State(state): State<AppState>,
    Path((module, id)): Path<(String, String)>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> AppResult<Json<vxp_web_core::BusinessRecord>> {
    cash_action_impl(state, headers, module, id, body, CashAction::Close).await
}

async fn reopen_business(
    State(state): State<AppState>,
    Path((module, id)): Path<(String, String)>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> AppResult<Json<vxp_web_core::BusinessRecord>> {
    cash_action_impl(state, headers, module, id, body, CashAction::Reopen).await
}

async fn add_fiado_movement(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> AppResult<Json<vxp_web_core::BusinessRecord>> {
    let request: FiadoMovementRequest = decode_body(&body)?;
    let mut db = state.db()?;
    let user = authorize(&db, &headers)?;
    Module::Fiados.authorize_write(&user)?;
    let operation_key = operation_key(&user, &headers, &db.active_branch())?;
    Ok(Json(business::add_fiado_movement(
        &mut db,
        &id,
        &request.kind,
        request.amount_cents,
        &request.reason,
        request.expected_revision,
        &user.id,
        operation_key.as_deref(),
        &body,
    )?))
}

async fn convert_business_money(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> AppResult<Json<serde_json::Value>> {
    let request: ConvertRequest = decode_body(&body)?;
    let db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::FxManage)?;
    let record = business::get_record(&db, Module::Monedas, &id)?;
    if record.deleted_at.is_some() {
        return Err(AppError::Conflict("La tasa está en la papelera".into()));
    }
    let data = record
        .data
        .as_object()
        .ok_or_else(|| AppError::Internal("Tasa sin contenido válido".into()))?;
    let rate = data
        .get("rate_millionths")
        .and_then(serde_json::Value::as_i64)
        .ok_or_else(|| AppError::Internal("Tasa sin valor válido".into()))?;
    let converted = business::convert_cents(request.amount_cents, rate)?;
    Ok(Json(json!({
        "amount_cents": request.amount_cents,
        "converted_cents": converted,
        "rate_millionths": rate,
        "base": data.get("base"),
        "quote": data.get("quote")
    })))
}

async fn print_business(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> AppResult<Response> {
    let db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::AuditRead)?;
    let record = business::get_record(&db, Module::Impresiones, &id)?;
    if record.deleted_at.is_some() {
        return Err(AppError::Conflict(
            "La impresión está en la papelera".into(),
        ));
    }
    let html = business::render_print(&record)?;
    let mut response = html.into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    Ok(response)
}

async fn system_health(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> AppResult<Json<serde_json::Value>> {
    let db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::SystemHealthRead)?;
    let users: i64 =
        db.conn()
            .query_row("SELECT COUNT(*) FROM users WHERE active=1", [], |row| {
                row.get(0)
            })?;
    let branches: i64 =
        db.conn()
            .query_row("SELECT COUNT(*) FROM branches WHERE active=1", [], |row| {
                row.get(0)
            })?;
    let records: i64 = db.conn().query_row(
        "SELECT COUNT(*) FROM business_records WHERE deleted_at IS NULL",
        [],
        |row| row.get(0),
    )?;
    Ok(Json(json!({
        "status": "ok",
        "database": "ok",
        "active_users": users,
        "active_branches": branches,
        "business_records": records,
        "time": chrono::Utc::now().to_rfc3339(),
    })))
}

async fn create_backup(State(state): State<AppState>, headers: HeaderMap) -> AppResult<Response> {
    let db = state.db()?;
    let user = authorize(&db, &headers)?;
    require_capability(&user, Capability::BackupCreate)?;
    let backup = db.backup_for_actor(&user.id)?;
    let body = serde_json::to_string(&backup)
        .map_err(|_| AppError::Internal("No se pudo serializar el respaldo".into()))?;
    db.conn().execute(
        "INSERT INTO backup_history(id,created_at,body) VALUES(?1,?2,?3)",
        rusqlite::params![
            uuid::Uuid::new_v4().to_string(),
            chrono::Utc::now().timestamp_millis(),
            body
        ],
    )?;
    record_audit_conn(db.conn(), &user.id, "create_backup", "backup", "current")?;
    Ok(json_download("vxp-backup.json", backup))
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

fn operation_key(user: &AuthUser, headers: &HeaderMap, branch: &str) -> AppResult<Option<String>> {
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
    // La clave se aísla por usuario y sucursal efectiva; método y ruta
    // forman parte de la solicitud guardada para detectar reutilización.
    Ok(Some(format!("{}:{branch}:{key}", user.id)))
}

fn authorize(db: &crate::db::Database, headers: &HeaderMap) -> AppResult<AuthUser> {
    let user = authenticate(db, authorization(headers))?;
    let assigned = db.active_branch_ids_for_user(&user.id)?;
    let requested = headers
        .get("x-branch-id")
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let branch = if let Some(requested) = requested {
        requested.to_owned()
    } else if let Some(assigned) = assigned.first() {
        assigned.clone()
    } else if user.role == Role::Admin {
        db.list_branches()?
            .into_iter()
            .find(|branch| branch.active)
            .map(|branch| branch.id)
            .ok_or(AppError::Forbidden)?
    } else {
        return Err(AppError::Forbidden);
    };
    let branch_active = db
        .conn()
        .query_row(
            "SELECT active FROM branches WHERE id=?1",
            rusqlite::params![branch],
            |row| row.get::<_, i64>(0),
        )
        .optional()?
        == Some(1);
    if !branch_active
        || (user.role != Role::Admin && !assigned.iter().any(|candidate| candidate == &branch))
    {
        return Err(AppError::Forbidden);
    }
    db.set_active_branch(&branch);
    Ok(user)
}

fn authorization(headers: &HeaderMap) -> Option<&str> {
    headers.get(header::AUTHORIZATION)?.to_str().ok()
}

fn bearer(headers: &HeaderMap) -> Option<&str> {
    crate::auth::bearer_token(authorization(headers))
}

fn user_response(db: &crate::db::Database, user: UserRecord) -> AppResult<UserResponse> {
    let permissions = user.permissions()?;
    let capabilities = user.capabilities()?;
    Ok(UserResponse {
        id: user.id.clone(),
        username: user.username,
        role: parse_role(&user.role)?,
        active: user.active,
        branch_ids: db.branch_ids_for_user(&user.id)?,
        permissions: permissions.into_iter().collect(),
        capabilities: capabilities.into_iter().collect(),
        permissions_overridden: user.permission_overrides.is_some(),
    })
}

fn parse_role(value: &str) -> AppResult<Role> {
    Role::parse(value).ok_or_else(|| AppError::Internal("Rol desconocido".into()))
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
    fn credentials_have_bounded_lengths() {
        let valid = CredentialsRequest {
            username: "admin".into(),
            password: "una-clave-segura".into(),
        };
        assert!(validate_credentials(&valid, false).is_ok());
        let setup_pin = CredentialsRequest {
            username: valid.username.clone(),
            password: "123456".into(),
        };
        assert!(validate_credentials(&setup_pin, true).is_ok());
        assert!(!validate_credentials(&valid, true).is_ok());
        let long_user = CredentialsRequest {
            username: "u".repeat(MAX_USERNAME_CHARS + 1),
            password: valid.password.clone(),
        };
        assert!(validate_credentials(&long_user, false).is_err());
        let long_password = CredentialsRequest {
            username: valid.username.clone(),
            password: "p".repeat(MAX_PASSWORD_CHARS + 1),
        };
        assert!(validate_credentials(&long_password, false).is_err());
        let short_setup = CredentialsRequest {
            username: valid.username,
            password: "corta".into(),
        };
        assert!(validate_credentials(&short_setup, true).is_err());
        assert!(validate_credentials(&short_setup, false).is_ok());
    }

    #[test]
    fn owner_setup_accepts_legacy_payload_and_checks_confirmation_when_present() {
        let mut request = OwnerSetupRequest {
            admin_username: "admin".into(),
            admin_password: "910409".into(),
            username: "jefe".into(),
            password: "123456".into(),
            password_confirmation: None,
        };
        assert!(validate_owner_setup(&request).is_ok());
        request.password_confirmation = Some("123456".into());
        assert!(validate_owner_setup(&request).is_ok());
        request.password_confirmation = Some("654321".into());
        assert!(validate_owner_setup(&request).is_err());
    }

    #[test]
    fn pagination_is_optional_and_bounded() {
        let all = paginate(vec![1, 2, 3], &PaginationQuery::default());
        assert_eq!(all.items, vec![1, 2, 3]);
        assert!(!all.requested);
        let page = paginate(
            vec![1, 2, 3, 4, 5],
            &PaginationQuery {
                limit: Some(2),
                offset: Some(1),
            },
        );
        assert_eq!(page.items, vec![2, 3]);
        assert_eq!(page.total, 5);
        assert_eq!(page.limit, 2);
        assert_eq!(page.offset, 1);
        let bounded = paginate(
            vec![1],
            &PaginationQuery {
                limit: Some(usize::MAX),
                offset: None,
            },
        );
        assert_eq!(bounded.limit, MAX_PAGE_SIZE);
    }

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
            permissions: Role::Admin.permissions(),
            capabilities: Role::Admin.capabilities(),
        };
        let mut headers = HeaderMap::new();
        assert_eq!(operation_key(&user, &headers, "main").unwrap(), None);
        headers.insert("Idempotency-Key", HeaderValue::from_static(" retry-key "));
        assert_eq!(
            operation_key(&user, &headers, "main").unwrap().as_deref(),
            Some("user-1:main:retry-key")
        );
        let too_long = HeaderValue::from_str(&"x".repeat(129)).unwrap();
        headers.insert("Idempotency-Key", too_long);
        assert!(operation_key(&user, &headers, "main").is_err());
    }

    #[test]
    fn user_permission_update_distinguishes_omitted_null_empty_and_reset() {
        let omitted: UserUpdateRequest = serde_json::from_str("{}").unwrap();
        assert!(matches!(omitted.permissions, PermissionUpdate::Omitted));
        assert_eq!(
            resolve_permission_update(omitted.permissions, false).unwrap(),
            None
        );

        let null: UserUpdateRequest = serde_json::from_str(r#"{"permissions":null}"#).unwrap();
        assert!(matches!(null.permissions, PermissionUpdate::Null));
        assert_eq!(
            resolve_permission_update(null.permissions, false).unwrap(),
            None
        );

        let empty: UserUpdateRequest = serde_json::from_str(r#"{"permissions":[]}"#).unwrap();
        assert_eq!(
            resolve_permission_update(empty.permissions, false).unwrap(),
            Some(Some("[]".to_owned()))
        );

        let list: UserUpdateRequest =
            serde_json::from_str(r#"{"permissions":["SALES","sales"]}"#).unwrap();
        assert_eq!(
            resolve_permission_update(list.permissions, false).unwrap(),
            Some(Some("[\"sales\"]".to_owned()))
        );

        let reset: UserUpdateRequest =
            serde_json::from_str(r#"{"reset_permissions":true}"#).unwrap();
        assert_eq!(
            resolve_permission_update(reset.permissions, reset.reset_permissions).unwrap(),
            Some(None)
        );
        let conflict: UserUpdateRequest =
            serde_json::from_str(r#"{"permissions":[],"reset_permissions":true}"#).unwrap();
        assert!(resolve_permission_update(conflict.permissions, true).is_err());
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
