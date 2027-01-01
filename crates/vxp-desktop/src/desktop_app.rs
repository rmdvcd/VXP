use std::{
    collections::HashSet,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use axum::{
    body::{Body, Bytes},
    extract::{DefaultBodyLimit, State},
    http::{header, HeaderMap, Method, StatusCode, Uri},
    response::Response,
    routing::any,
    Router,
};
use reqwest::Url;
use serde_json::{json, Value};
use tauri::{
    menu::{Menu, MenuItemBuilder},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager, State as TauriState,
};
use tokio::task::JoinHandle;
use vxp_server::tracing_support::tracing_subscriber::layer::SubscriberExt;
use vxp_server::{
    db::Database,
    handlers::MAX_BODY_BYTES,
    tracing_support::{tracing, tracing_subscriber},
    AppState,
};

include!(concat!(env!("OUT_DIR"), "/web_assets.rs"));

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Role {
    Primary,
    Secondary,
}

impl Role {
    fn parse(value: &str) -> Result<Self, String> {
        match value.trim().to_ascii_lowercase().as_str() {
            "primary" | "primaria" => Ok(Self::Primary),
            "secondary" | "secundaria" => Ok(Self::Secondary),
            _ => Err(format!("Rol no válido: {value}. Usa primary o secondary.")),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Primary => "Este equipo",
            Self::Secondary => "Otro equipo",
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Primary => "primary",
            Self::Secondary => "secondary",
        }
    }
}

#[derive(Clone, Debug)]
struct DesktopConfig {
    role: Role,
    listen: String,
    server_url: Option<String>,
    data_dir: Option<PathBuf>,
    allow_lan: bool,
}

impl Default for DesktopConfig {
    fn default() -> Self {
        Self {
            role: Role::Primary,
            listen: "127.0.0.1:0".into(),
            server_url: None,
            data_dir: None,
            allow_lan: false,
        }
    }
}

fn argument_value(arguments: &[String], index: &mut usize, name: &str) -> Result<String, String> {
    *index += 1;
    arguments
        .get(*index)
        .cloned()
        .ok_or_else(|| format!("{name} necesita un valor"))
}

impl DesktopConfig {
    fn from_env() -> Result<Option<Self>, String> {
        Self::parse(std::env::args().skip(1))
    }

    fn parse<I>(arguments: I) -> Result<Option<Self>, String>
    where
        I: IntoIterator<Item = String>,
    {
        let arguments = arguments.into_iter().collect::<Vec<_>>();
        if arguments.is_empty() {
            return Ok(None);
        }

        let mut config = Self::default();
        let mut role = None;
        let mut listen = None;
        let mut server_url = None;
        let mut data_dir = None;
        let mut allow_lan = false;
        let mut index = 0;
        while index < arguments.len() {
            let argument = &arguments[index];
            match argument.as_str() {
                "--primary" => role = Some(Role::Primary),
                "--secondary" => role = Some(Role::Secondary),
                "--role" => {
                    role = Some(Role::parse(&argument_value(
                        &arguments, &mut index, "--role",
                    )?)?)
                }
                "--listen" => listen = Some(argument_value(&arguments, &mut index, "--listen")?),
                "--server-url" => {
                    server_url = Some(argument_value(&arguments, &mut index, "--server-url")?)
                }
                "--data-dir" => {
                    data_dir = Some(PathBuf::from(argument_value(
                        &arguments,
                        &mut index,
                        "--data-dir",
                    )?))
                }
                "--allow-lan" => allow_lan = true,
                other => return Err(format!("Argumento no reconocido: {other}")),
            }
            index += 1;
        }

        config.role = role.unwrap_or(Role::Primary);
        config.listen = listen.unwrap_or_else(|| "127.0.0.1:0".into());
        config.server_url = server_url;
        config.data_dir = data_dir;
        config.allow_lan = allow_lan;
        if config.role == Role::Secondary && config.server_url.is_none() {
            return Err("La instancia secundaria necesita --server-url".into());
        }
        Ok(Some(config))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum LogLevel {
    Info,
    Warning,
    Error,
}

impl LogLevel {
    fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warning => "warn",
            Self::Error => "error",
        }
    }
}

#[derive(Clone)]
struct ServerLogEntry {
    timestamp: u64,
    level: LogLevel,
    message: String,
}

impl ServerLogEntry {
    fn to_json(&self) -> Value {
        json!({
            "timestamp": self.timestamp,
            "level": self.level.as_str(),
            "message": self.message.clone(),
        })
    }
}

#[derive(Clone, Default)]
struct ServerLogs {
    entries: Arc<Mutex<Vec<ServerLogEntry>>>,
}

impl ServerLogs {
    const MAX_ENTRIES: usize = 500;

    fn push(&self, level: LogLevel, message: impl Into<String>) {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or_default();
        let Ok(mut entries) = self.entries.lock() else {
            return;
        };
        if entries.len() >= Self::MAX_ENTRIES {
            entries.remove(0);
        }
        entries.push(ServerLogEntry {
            timestamp,
            level,
            message: message.into(),
        });
    }

    fn push_both(&self, global: &ServerLogs, level: LogLevel, message: impl Into<String>) {
        let message = message.into();
        if Arc::ptr_eq(&self.entries, &global.entries) {
            self.push(level, message);
            return;
        }
        self.push(level, message.clone());
        global.push(level, message);
    }

    fn snapshot(&self) -> Vec<ServerLogEntry> {
        self.entries
            .lock()
            .map(|entries| entries.clone())
            .unwrap_or_default()
    }
}

#[derive(Clone)]
struct DesktopLogLayer {
    logs: ServerLogs,
}

#[derive(Default)]
struct LogMessageVisitor {
    parts: Vec<String>,
}

impl LogMessageVisitor {
    fn record(&mut self, field: &tracing::field::Field, value: &str) {
        let part = if field.name() == "message" {
            value.trim_matches('"').to_owned()
        } else {
            format!("{}={}", field.name(), value)
        };
        if !part.is_empty() {
            self.parts.push(part);
        }
    }
}

impl tracing::field::Visit for LogMessageVisitor {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        self.record(field, &format!("{value:?}"));
    }

    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        self.record(field, value);
    }
}

impl<S> tracing_subscriber::layer::Layer<S> for DesktopLogLayer
where
    S: tracing::Subscriber,
{
    fn on_event(
        &self,
        event: &tracing::Event<'_>,
        _context: tracing_subscriber::layer::Context<'_, S>,
    ) {
        if !event.metadata().target().starts_with("vxp_server") {
            return;
        }
        let level = if event.metadata().level() == &tracing::Level::ERROR {
            LogLevel::Error
        } else if event.metadata().level() == &tracing::Level::WARN {
            LogLevel::Warning
        } else {
            LogLevel::Info
        };
        let mut visitor = LogMessageVisitor::default();
        event.record(&mut visitor);
        let message = visitor.parts.join(" ");
        let message = if message.is_empty() {
            event.metadata().name().to_owned()
        } else {
            format!("{}: {}", event.metadata().target(), message)
        };
        self.logs.push(level, message);
    }
}

struct ServerIdentity {
    id: u64,
    window_label: String,
    logs: ServerLogs,
    global_logs: ServerLogs,
}

struct RunningServer {
    id: u64,
    window_url: String,
    window_label: String,
    role: Role,
    config: DesktopConfig,
    active_config: DesktopConfig,
    logs: ServerLogs,
    global_logs: ServerLogs,
    task: Option<JoinHandle<()>>,
    stopped: bool,
}

impl RunningServer {
    fn is_active(&self) -> bool {
        !self.stopped && self.task.as_ref().is_some_and(|task| !task.is_finished())
    }

    fn stop(&mut self) -> Option<JoinHandle<()>> {
        if self.stopped {
            return None;
        }
        self.stopped = true;
        self.logs.push_both(
            &self.global_logs,
            LogLevel::Info,
            format!("Servidor {} detenido", self.role.label()),
        );
        self.task.take().map(|task| {
            task.abort();
            task
        })
    }
}

impl Drop for RunningServer {
    fn drop(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }
}

#[derive(Clone)]
struct ConnectionInfo {
    id: u64,
    role: Role,
    role_label: &'static str,
    url: String,
    window_label: String,
    active: bool,
    logs: ServerLogs,
    config: DesktopConfig,
    active_config: DesktopConfig,
}

impl ConnectionInfo {
    fn from_server(server: &RunningServer) -> Self {
        Self {
            id: server.id,
            role: server.role,
            role_label: server.role.label(),
            url: server.window_url.clone(),
            window_label: server.window_label.clone(),
            active: server.is_active(),
            logs: server.logs.clone(),
            config: server.config.clone(),
            active_config: server.active_config.clone(),
        }
    }

    fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "role": self.role.as_str(),
            "role_label": self.role_label,
            "configured_role": self.config.role.as_str(),
            "configured_role_label": self.config.role.label(),
            "url": self.url.clone(),
            "active": self.active,
            "listen": self.config.listen.clone(),
            "server_url": self.config.server_url.clone(),
            "allow_lan": self.config.allow_lan,
            "active_listen": self.active_config.listen.clone(),
            "active_server_url": self.active_config.server_url.clone(),
            "active_allow_lan": self.active_config.allow_lan,
        })
    }
}

#[derive(Default)]
struct DesktopState {
    servers: Mutex<Vec<RunningServer>>,
    selected_connection: Mutex<Option<u64>>,
    logs: ServerLogs,
    operation: tokio::sync::Mutex<()>,
}

static NEXT_CONNECTION_ID: AtomicU64 = AtomicU64::new(1);

fn allocate_connection_id() -> u64 {
    NEXT_CONNECTION_ID.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone)]
struct SecondaryState {
    base_url: String,
    client: reqwest::Client,
    logs: ServerLogs,
    global_logs: ServerLogs,
}

fn default_data_dir() -> PathBuf {
    if let Some(path) = std::env::var_os("VXP_DATA_DIR") {
        return PathBuf::from(path);
    }
    #[cfg(windows)]
    {
        if let Some(path) = std::env::var_os("APPDATA") {
            return PathBuf::from(path).join("VXP");
        }
        if let Some(path) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(path).join("VXP");
        }
    }
    #[cfg(not(windows))]
    {
        if let Some(path) = std::env::var_os("XDG_DATA_HOME") {
            return PathBuf::from(path).join("vxp");
        }
        if let Some(path) = std::env::var_os("HOME") {
            return PathBuf::from(path).join(".local/share/vxp");
        }
    }
    std::env::temp_dir().join("vxp-data")
}

fn normalize_server_url(value: &str) -> Result<String, String> {
    let url = Url::parse(value).map_err(|error| format!("URL del primario no válida: {error}"))?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err("La URL del primario debe ser HTTP o HTTPS con un host".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("La URL del primario no debe incluir credenciales".into());
    }
    if url.path() != "/" {
        return Err("La URL del primario no debe incluir una ruta base".into());
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err("La URL del primario no debe incluir consulta ni fragmento".into());
    }
    Ok(url.as_str().trim_end_matches('/').to_owned())
}

fn validate_listen(config: &DesktopConfig, address: SocketAddr) -> Result<(), String> {
    if config.role == Role::Secondary && !address.ip().is_loopback() {
        return Err("La interfaz secundaria solo puede escuchar en loopback".into());
    }
    if config.role == Role::Primary && !address.ip().is_loopback() && !config.allow_lan {
        return Err("Para escuchar en LAN debes usar --allow-lan".into());
    }
    Ok(())
}

fn validate_config(config: &DesktopConfig) -> Result<SocketAddr, String> {
    let address: SocketAddr = config
        .listen
        .parse()
        .map_err(|error| format!("Dirección de escucha no válida: {error}"))?;
    validate_listen(config, address)?;
    if config.role == Role::Secondary {
        let server_url = config
            .server_url
            .as_deref()
            .ok_or_else(|| "La instancia secundaria necesita una URL del primario".to_owned())?;
        normalize_server_url(server_url)?;
    }
    Ok(address)
}

fn local_window_url(address: SocketAddr) -> String {
    let ip = if address.ip().is_unspecified() {
        IpAddr::V4(Ipv4Addr::LOCALHOST)
    } else {
        address.ip()
    };
    format!("http://{}", SocketAddr::new(ip, address.port()))
}

/// Desktop abre la misma aplicación que usan la PWA y las apps móviles.
/// El servidor no diferencia las API por el origen de la ventana.
fn desktop_window_url(base_url: &str) -> String {
    base_url.to_owned()
}

fn content_type(name: &str) -> &'static str {
    match Path::new(name)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "webmanifest" => "application/manifest+json; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}

fn text_response(status: StatusCode, message: impl Into<String>) -> Response {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from(message.into()))
        .unwrap_or_else(|error| Response::new(Body::from(error.to_string())))
}

fn asset_named(name: &str) -> Option<(&'static str, &'static [u8])> {
    WEB_ASSETS.iter().find(|entry| entry.0 == name).copied()
}

fn web_response(path: &str) -> Response {
    let path = if path.is_empty() { "/" } else { path };
    let requested = path.trim_start_matches('/');
    let requested = requested.strip_suffix('/').unwrap_or(requested);
    let requested = if requested.is_empty() {
        "index.html"
    } else {
        requested
    };
    let asset = if requested.contains('.') {
        asset_named(requested)
    } else {
        // Las rutas prerenderizadas tienen su propio documento. El fallback
        // SPA conserva las rutas comerciales y administrativas de una sola
        // aplicación, sin una restricción específica de Desktop.
        let document = format!("{requested}.html");
        asset_named(&document)
            .or_else(|| asset_named("spa.html"))
            .or_else(|| asset_named("index.html"))
    };
    match asset {
        Some((name, contents)) => {
            let mut builder = Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, content_type(name));
            if name.ends_with(".html") || matches!(name, "sw.js" | "manifest.webmanifest") {
                builder = builder.header(header::CACHE_CONTROL, "no-cache");
            }
            builder
                .body(Body::from(contents.to_vec()))
                .unwrap_or_else(|error| Response::new(Body::from(error.to_string())))
        }
        None => text_response(StatusCode::NOT_FOUND, "Recurso no encontrado"),
    }
}

async fn embedded_web(uri: Uri) -> Response {
    web_response(uri.path())
}

async fn embedded_fallback(uri: Uri) -> Response {
    if is_api_path(uri.path()) {
        text_response(StatusCode::NOT_FOUND, "Ruta de API no encontrada")
    } else {
        embedded_web(uri).await
    }
}

fn is_api_path(path: &str) -> bool {
    path == "/healthz"
        || path.starts_with("/healthz/")
        || path == "/api"
        || path.starts_with("/api/")
}

const HOP_BY_HOP_HEADERS: &[&str] = &[
    "connection",
    "keep-alive",
    "proxy-authenticate",
    "proxy-authorization",
    "proxy-connection",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
    "host",
    "content-length",
];

/// Devuelve las cabeceras de transporte que no deben cruzar el proxy. Además
/// de la lista fija, RFC 9110 permite que `Connection` nombre otras cabeceras
/// que solo existen para ese salto (por ejemplo, `Connection: X-Internal`).
fn hop_by_hop_headers(headers: &HeaderMap) -> HashSet<String> {
    let mut names = HOP_BY_HOP_HEADERS
        .iter()
        .map(|name| (*name).to_owned())
        .collect::<HashSet<_>>();
    for value in headers.get_all(header::CONNECTION) {
        let Ok(value) = value.to_str() else {
            continue;
        };
        names.extend(
            value
                .split(',')
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(str::to_ascii_lowercase),
        );
    }
    names
}

/// Copia solo las cabeceras de extremo a extremo, conservando duplicados y
/// valores binarios. `reqwest` y `axum` recalculan el resto en cada salto.
fn end_to_end_headers(headers: &HeaderMap) -> HeaderMap {
    let hop_by_hop = hop_by_hop_headers(headers);
    let mut forwarded = HeaderMap::new();
    for (name, value) in headers.iter() {
        if !hop_by_hop.contains(name.as_str()) {
            forwarded.append(name.clone(), value.clone());
        }
    }
    forwarded
}

async fn proxy_request(
    state: SecondaryState,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let path = uri
        .path_and_query()
        .map(|value| value.as_str())
        .unwrap_or("/");
    let target = format!("{}{}", state.base_url, path);
    let request_method = match reqwest::Method::from_bytes(method.as_str().as_bytes()) {
        Ok(method) => method,
        Err(error) => {
            eprintln!("VXP proxy: {error}");
            return text_response(StatusCode::BAD_REQUEST, "La solicitud no es válida.");
        }
    };
    let mut request = state.client.request(request_method, target);
    // El proxy no debe convertirse en otra allowlist de API o de clientes.
    // Conserva Authorization, Idempotency-Key, X-Branch-ID, CORS, Range y las
    // demás cabeceras de extremo a extremo; solo retira las de transporte.
    // `end_to_end_headers` conserva HeaderValue como bytes: algunas extensiones
    // HTTP usan valores obs-text que no son UTF-8 y no deben descartarse.
    let forwarded_headers = end_to_end_headers(&headers);
    for (name, value) in forwarded_headers.iter() {
        request = request.header(name.clone(), value.clone());
    }
    if method != Method::GET && method != Method::HEAD {
        request = request.body(body.to_vec());
    }

    let response = match request.send().await {
        Ok(response) => response,
        Err(error) => {
            eprintln!("VXP proxy: {error}");
            state.logs.push_both(
                &state.global_logs,
                LogLevel::Error,
                format!("Error de conexión con el primario: {error}"),
            );
            return text_response(
                StatusCode::BAD_GATEWAY,
                "No se pudo conectar con el otro equipo. Inténtalo de nuevo.",
            );
        }
    };
    let status =
        StatusCode::from_u16(response.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
    let response_headers = end_to_end_headers(response.headers());
    let contents = match response.bytes().await {
        Ok(contents) => contents,
        Err(error) => {
            eprintln!("VXP proxy: {error}");
            state.logs.push_both(
                &state.global_logs,
                LogLevel::Error,
                format!("Error al leer la respuesta del primario: {error}"),
            );
            return text_response(
                StatusCode::BAD_GATEWAY,
                "No se pudo leer la respuesta. Inténtalo de nuevo.",
            );
        }
    };
    let mut builder = Response::builder().status(status);
    let has_cache_control = response_headers.contains_key(header::CACHE_CONTROL);
    for (name, value) in response_headers.iter() {
        builder = builder.header(name.clone(), value.clone());
    }
    // No convertir las respuestas API en recursos cacheables por accidente;
    // las respuestas estáticas conservan la política de la primaria.
    if !has_cache_control && is_api_path(uri.path()) {
        builder = builder.header(header::CACHE_CONTROL, "no-store");
    }
    builder
        .body(Body::from(contents.to_vec()))
        .unwrap_or_else(|error| Response::new(Body::from(error.to_string())))
}

async fn secondary_fallback(
    State(state): State<SecondaryState>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    // La secundaria no crea SQLite ni mantiene una segunda allowlist. Reenvía
    // API, PWA y assets al servidor completo de la primaria.
    proxy_request(state, method, uri, headers, body).await
}

fn spawn_server(
    listener: tokio::net::TcpListener,
    application: Router,
    role: Role,
    window_url: String,
    config: DesktopConfig,
    identity: ServerIdentity,
) -> RunningServer {
    let ServerIdentity {
        id,
        window_label,
        logs,
        global_logs,
    } = identity;
    logs.push_both(
        &global_logs,
        LogLevel::Info,
        format!("Servidor {} iniciado en {}", role.label(), window_url),
    );
    let task_logs = logs.clone();
    let task_global_logs = global_logs.clone();
    let task_role = role;
    let task = tokio::spawn(async move {
        if let Err(error) = axum::serve(listener, application).await {
            let message = format!("Error del servidor {}: {error}", task_role.label());
            eprintln!("VXP: {message}");
            task_logs.push_both(&task_global_logs, LogLevel::Error, message);
        }
        task_logs.push_both(
            &task_global_logs,
            LogLevel::Info,
            format!("Servidor {} finalizado", task_role.label()),
        );
    });
    RunningServer {
        id,
        window_url,
        window_label,
        role,
        active_config: config.clone(),
        config,
        logs,
        global_logs,
        task: Some(task),
        stopped: false,
    }
}

#[cfg(test)]
async fn start_server(config: DesktopConfig) -> Result<RunningServer, String> {
    let id = allocate_connection_id();
    let window_label = format!("connection-{id}");
    let logs = ServerLogs::default();
    start_server_with_identity(config, id, window_label, logs.clone(), logs).await
}

async fn start_server_with_identity(
    config: DesktopConfig,
    id: u64,
    window_label: String,
    logs: ServerLogs,
    global_logs: ServerLogs,
) -> Result<RunningServer, String> {
    let address = validate_config(&config)?;
    if !address.ip().is_loopback() && config.allow_lan {
        eprintln!(
            "VXP: API expuesta en LAN sin TLS; usa una red de confianza o configura TLS en el servidor primario"
        );
    }
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .map_err(|error| format!("No se pudo abrir {address}: {error}"))?;
    let local_address = listener
        .local_addr()
        .map_err(|error| format!("No se pudo obtener la dirección local: {error}"))?;
    let window_url = local_window_url(local_address);
    let connection_config = config.clone();

    match config.role {
        Role::Primary => {
            let data_dir = config.data_dir.unwrap_or_else(default_data_dir);
            let database = Database::open(&data_dir.join("vxp.db"))
                .map_err(|error| format!("No se pudo abrir SQLite: {error}"))?;
            // La primaria es el servidor del sistema completo: usuarios,
            // permisos, ajustes, PWA, móviles y operaciones comerciales.
            let application = vxp_server::with_common_layers(
                vxp_server::handlers::router(AppState::new(database))
                    .fallback(any(embedded_fallback)),
            );
            Ok(spawn_server(
                listener,
                application,
                Role::Primary,
                window_url,
                connection_config,
                ServerIdentity {
                    id,
                    window_label,
                    logs,
                    global_logs,
                },
            ))
        }
        Role::Secondary => {
            let base_url = config.server_url.ok_or_else(|| {
                "La instancia secundaria necesita una URL del primario".to_owned()
            })?;
            let base_url = normalize_server_url(&base_url)?;
            let client = reqwest::Client::builder()
                .timeout(Duration::from_secs(120))
                .build()
                .map_err(|error| format!("No se pudo crear el cliente HTTP: {error}"))?;
            let secondary_state = SecondaryState {
                base_url,
                client,
                logs: logs.clone(),
                global_logs: global_logs.clone(),
            };
            // No se abre Database aquí: toda la información autoritativa
            // permanece en la primaria y las peticiones se proxifican.
            let application = vxp_server::with_common_layers(
                Router::new()
                    .fallback(any(secondary_fallback))
                    // El fallback de Axum tiene 2 MiB por defecto; la API
                    // permite respaldos de 64 MiB también a través del proxy.
                    .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
                    .with_state(secondary_state),
            );
            Ok(spawn_server(
                listener,
                application,
                Role::Secondary,
                window_url,
                connection_config,
                ServerIdentity {
                    id,
                    window_label,
                    logs,
                    global_logs,
                },
            ))
        }
    }
}

fn connection_by_id(state: &DesktopState, id: u64) -> Option<ConnectionInfo> {
    state
        .servers
        .lock()
        .ok()?
        .iter()
        .find(|server| server.id == id)
        .map(ConnectionInfo::from_server)
}

fn connections_snapshot(
    state: &DesktopState,
) -> Result<(Vec<ConnectionInfo>, Option<u64>), String> {
    let selected = *state
        .selected_connection
        .lock()
        .map_err(|_| "No se pudo leer la conexión seleccionada".to_owned())?;
    let servers = state
        .servers
        .lock()
        .map_err(|_| "No se pudo leer las conexiones".to_owned())?;
    Ok((
        servers.iter().map(ConnectionInfo::from_server).collect(),
        selected,
    ))
}

fn connections_snapshot_json(state: &DesktopState) -> Result<Value, String> {
    let (servers, selected) = connections_snapshot(state)?;
    let active_count = servers.iter().filter(|server| server.active).count();
    let connections = servers
        .iter()
        .map(ConnectionInfo::to_json)
        .collect::<Vec<_>>();
    Ok(json!({
        "connections": connections,
        "selected": selected,
        "active_count": active_count,
    }))
}

fn config_field<'a>(
    object: &'a serde_json::Map<String, Value>,
    snake_case: &str,
    camel_case: &str,
) -> Option<&'a Value> {
    object.get(snake_case).or_else(|| object.get(camel_case))
}

fn optional_config_string(value: &Value, field: &str) -> Result<Option<String>, String> {
    match value {
        Value::Null => Ok(None),
        Value::String(value) if value.trim().is_empty() => Ok(None),
        Value::String(value) => Ok(Some(value.clone())),
        _ => Err(format!("{field} debe ser una dirección de texto")),
    }
}

fn merge_config(base: &DesktopConfig, value: &Value) -> Result<DesktopConfig, String> {
    let object = value
        .as_object()
        .ok_or_else(|| "La configuración debe ser un objeto JSON".to_owned())?;
    let mut config = base.clone();
    if let Some(role) = config_field(object, "role", "role") {
        let role = role
            .as_str()
            .ok_or_else(|| "El rol debe ser primary o secondary".to_owned())?;
        config.role = Role::parse(role)?;
    }
    if let Some(listen) = config_field(object, "listen", "listen") {
        config.listen = listen
            .as_str()
            .ok_or_else(|| "La dirección de escucha debe ser texto".to_owned())?
            .to_owned();
    }
    if let Some(server_url) = config_field(object, "server_url", "serverUrl") {
        config.server_url = optional_config_string(server_url, "server_url")?;
    }
    if let Some(allow_lan) = config_field(object, "allow_lan", "allowLan") {
        config.allow_lan = allow_lan
            .as_bool()
            .ok_or_else(|| "allow_lan debe ser verdadero o falso".to_owned())?;
    }
    if let Some(data_dir) = config_field(object, "data_dir", "dataDir") {
        config.data_dir = optional_config_string(data_dir, "data_dir")?.map(PathBuf::from);
    }
    if config.role == Role::Secondary {
        let server_url = config
            .server_url
            .as_deref()
            .ok_or_else(|| "La instancia secundaria necesita una URL del primario".to_owned())?;
        let normalized = normalize_server_url(server_url)?;
        config.server_url = Some(normalized);
    }
    validate_config(&config)?;
    Ok(config)
}

fn select_connection(state: &DesktopState, id: Option<u64>) -> Result<(), String> {
    if let Some(id) = id {
        let exists = state
            .servers
            .lock()
            .map_err(|_| "No se pudo leer las conexiones".to_owned())?
            .iter()
            .any(|server| server.id == id);
        if !exists {
            return Err("La conexión indicada ya no existe".to_owned());
        }
    }
    *state
        .selected_connection
        .lock()
        .map_err(|_| "No se pudo seleccionar la conexión".to_owned())? = id;
    Ok(())
}

fn focus_window(window: &tauri::WebviewWindow) -> Result<(), String> {
    window
        .unminimize()
        .and_then(|_| window.show())
        .and_then(|_| window.set_focus())
        .map_err(|error| error.to_string())
}

fn build_setup_window(app: &tauri::AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("connections") {
        return focus_window(&window);
    }
    tauri::WebviewWindowBuilder::new(
        app,
        "connections",
        tauri::WebviewUrl::App("index.html".into()),
    )
    .title("VXP · Conexión")
    .inner_size(1040.0, 820.0)
    .min_inner_size(760.0, 600.0)
    .build()
    .map(|_| ())
    .map_err(|error| error.to_string())
}

fn connection_window_url(connection: &ConnectionInfo, section: &str) -> Result<String, String> {
    let base_url = desktop_window_url(&connection.url);
    match section {
        "panel" => Ok(base_url),
        "settings" => Ok(format!("{base_url}/ajustes")),
        "users" => Ok(format!("{base_url}/usuarios")),
        _ => Err("Sección de ventana no válida".to_owned()),
    }
}

fn build_connection_window(
    app: &tauri::AppHandle,
    connection: &ConnectionInfo,
    section: &str,
) -> Result<(), String> {
    let window_url = connection_window_url(connection, section)?;
    let url: Url = window_url
        .parse()
        .map_err(|error| format!("URL de la ventana no válida: {error}"))?;
    let label = if section == "panel" {
        connection.window_label.clone()
    } else {
        format!("{}-{section}", connection.window_label)
    };
    if let Some(window) = app.get_webview_window(&label) {
        window.navigate(url).map_err(|error| error.to_string())?;
        return focus_window(&window);
    }
    let section_label = match section {
        "panel" => "Panel",
        "settings" => "Ajustes",
        "users" => "Usuarios",
        _ => return Err("Sección de ventana no válida".to_owned()),
    };
    tauri::WebviewWindowBuilder::new(app, label, tauri::WebviewUrl::External(url))
        .title(format!(
            "VXP · {} · {}",
            connection.role_label, section_label
        ))
        .inner_size(1100.0, 760.0)
        .min_inner_size(720.0, 560.0)
        .build()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

/// Las acciones del menú del sistema conservan su comportamiento anterior:
/// abren el panel o Ajustes de la conexión de trabajo. Si la selección está
/// detenida, se usa otra conexión activa; si no hay ninguna, se abre Conexión.
fn open_selected_connection_window(app: &tauri::AppHandle, section: &str) -> Result<(), String> {
    let state = app.state::<DesktopState>();
    let (servers, selected) = connections_snapshot(state.inner())?;
    let connection = selected
        .and_then(|id| {
            servers
                .iter()
                .find(|server| server.id == id && server.active)
                .cloned()
        })
        .or_else(|| servers.iter().rev().find(|server| server.active).cloned());
    match connection {
        Some(connection) => build_connection_window(app, &connection, section),
        None => build_setup_window(app),
    }
}

fn open_active_panel(app: &tauri::AppHandle) -> Result<(), String> {
    open_selected_connection_window(app, "panel")
}

fn open_active_settings(app: &tauri::AppHandle) -> Result<(), String> {
    open_selected_connection_window(app, "settings")
}

fn friendly_start_error(role: Role, error: &str) -> String {
    if error.contains("URL") || error.contains("dirección") {
        "Revisa la dirección del otro equipo.".to_owned()
    } else if error.contains("SQLite") || error.contains("datos") {
        "No se pudo guardar la información en este equipo.".to_owned()
    } else if role == Role::Secondary {
        "No se pudo conectar con el otro equipo. Inténtalo de nuevo.".to_owned()
    } else {
        "No se pudo abrir VXP en este equipo. Inténtalo de nuevo.".to_owned()
    }
}

fn start_error(state: &DesktopState, role: Role, error: String) -> String {
    state.logs.push(
        LogLevel::Error,
        format!("Error al iniciar el servidor {}: {error}", role.label()),
    );
    eprintln!("VXP: {error}");
    friendly_start_error(role, &error)
}

async fn start_tracked_server(
    state: &DesktopState,
    config: DesktopConfig,
) -> Result<ConnectionInfo, String> {
    let _operation = state.operation.lock().await;
    let id = allocate_connection_id();
    let window_label = format!("connection-{id}");
    let logs = ServerLogs::default();
    let running =
        start_server_with_identity(config, id, window_label, logs, state.logs.clone()).await?;
    let connection = ConnectionInfo::from_server(&running);
    state
        .servers
        .lock()
        .map_err(|_| "No se pudo registrar el servidor".to_owned())?
        .push(running);
    select_connection(state, Some(connection.id))?;
    Ok(connection)
}

async fn open_started_connection(
    app: tauri::AppHandle,
    connection: ConnectionInfo,
) -> Result<(), String> {
    let action_app = app.clone();
    run_ui(app, move || {
        build_connection_window(&action_app, &connection, "panel")
    })
    .await
}

#[tauri::command]
async fn desktop_start(
    app: tauri::AppHandle,
    state: TauriState<'_, DesktopState>,
    role: String,
    server_url: Option<String>,
) -> Result<String, String> {
    let config = DesktopConfig {
        role: Role::parse(&role)
            .map_err(|_| "No se pudo elegir el tipo de conexión.".to_owned())?,
        server_url,
        ..DesktopConfig::default()
    };
    let requested_role = config.role;
    let connection = start_tracked_server(state.inner(), config)
        .await
        .map_err(|error| start_error(state.inner(), requested_role, error))?;
    let window_url = desktop_window_url(&connection.url);
    open_started_connection(app, connection).await?;
    Ok(window_url)
}

#[tauri::command]
async fn desktop_start_connection(
    app: tauri::AppHandle,
    state: TauriState<'_, DesktopState>,
    config: Value,
) -> Result<Value, String> {
    let config = merge_config(&DesktopConfig::default(), &config)?;
    let requested_role = config.role;
    let connection = start_tracked_server(state.inner(), config)
        .await
        .map_err(|error| start_error(state.inner(), requested_role, error))?;
    let result = connection.to_json();
    open_started_connection(app, connection).await?;
    Ok(result)
}

#[tauri::command]
fn desktop_connections(state: TauriState<'_, DesktopState>) -> Result<Value, String> {
    connections_snapshot_json(state.inner())
}

#[tauri::command]
fn desktop_select_connection(
    state: TauriState<'_, DesktopState>,
    id: u64,
) -> Result<Value, String> {
    select_connection(state.inner(), Some(id))?;
    connections_snapshot_json(state.inner())
}

fn logs_json(logs: ServerLogs, connection_id: Option<u64>, limit: Option<usize>) -> Value {
    let limit = limit.unwrap_or(200).clamp(1, ServerLogs::MAX_ENTRIES);
    let mut entries = logs
        .snapshot()
        .into_iter()
        .map(|entry| entry.to_json())
        .collect::<Vec<_>>();
    if entries.len() > limit {
        entries = entries.split_off(entries.len() - limit);
    }
    json!({
        "entries": entries,
        "connection_id": connection_id,
    })
}

#[tauri::command]
fn desktop_connection_logs(
    state: TauriState<'_, DesktopState>,
    id: Option<u64>,
    limit: Option<usize>,
) -> Result<Value, String> {
    let selected = match id {
        Some(id) => Some(id),
        None => *state
            .selected_connection
            .lock()
            .map_err(|_| "No se pudo leer la conexión seleccionada".to_owned())?,
    };
    let logs = match selected {
        Some(id) => {
            connection_by_id(state.inner(), id)
                .ok_or_else(|| "La conexión indicada ya no existe".to_owned())?
                .logs
        }
        None => state.logs.clone(),
    };
    Ok(logs_json(logs, selected, limit))
}

#[tauri::command]
fn desktop_server_logs(
    state: TauriState<'_, DesktopState>,
    limit: Option<usize>,
) -> Result<Value, String> {
    Ok(logs_json(state.logs.clone(), None, limit))
}

#[tauri::command]
async fn desktop_open_connection(
    app: tauri::AppHandle,
    state: TauriState<'_, DesktopState>,
    id: u64,
    section: String,
) -> Result<(), String> {
    let section = section.to_ascii_lowercase();
    if !matches!(section.as_str(), "panel" | "settings" | "users") {
        return Err("Sección de ventana no válida".to_owned());
    }
    let connection = connection_by_id(state.inner(), id)
        .ok_or_else(|| "La conexión indicada ya no existe".to_owned())?;
    if !connection.active {
        return Err("Inicia o reinicia la conexión antes de abrir su panel".to_owned());
    }
    let action_app = app.clone();
    run_ui(app, move || {
        build_connection_window(&action_app, &connection, &section)
    })
    .await?;
    select_connection(state.inner(), Some(id))
}

#[tauri::command]
async fn desktop_configure_connection(
    state: TauriState<'_, DesktopState>,
    id: u64,
    config: Value,
) -> Result<Value, String> {
    let _operation = state.operation.lock().await;
    {
        let mut servers = state
            .servers
            .lock()
            .map_err(|_| "No se pudo leer las conexiones".to_owned())?;
        let server = servers
            .iter_mut()
            .find(|server| server.id == id)
            .ok_or_else(|| "La conexión indicada ya no existe".to_owned())?;
        let updated = merge_config(&server.config, &config)?;
        server.config = updated;
        server.logs.push_both(
            &state.logs,
            LogLevel::Info,
            format!(
                "Configuración de {} guardada; reinicia para aplicarla",
                server.config.role.label()
            ),
        );
    }
    connections_snapshot_json(state.inner())
}

#[tauri::command]
async fn desktop_restart_connection(
    state: TauriState<'_, DesktopState>,
    id: u64,
) -> Result<Value, String> {
    let _operation = state.operation.lock().await;
    let (config, logs, window_label, task, role) = {
        let mut servers = state
            .servers
            .lock()
            .map_err(|_| "No se pudo leer las conexiones".to_owned())?;
        let server = servers
            .iter_mut()
            .find(|server| server.id == id)
            .ok_or_else(|| "La conexión indicada ya no existe".to_owned())?;
        let config = server.config.clone();
        let logs = server.logs.clone();
        let window_label = server.window_label.clone();
        let role = config.role;
        let task = server.stop();
        (config, logs, window_label, task, role)
    };
    if let Some(task) = task {
        let _ = task.await;
    }
    let running = start_server_with_identity(config, id, window_label, logs, state.logs.clone())
        .await
        .map_err(|error| start_error(state.inner(), role, error))?;
    let connection = ConnectionInfo::from_server(&running);
    {
        let mut servers = state
            .servers
            .lock()
            .map_err(|_| "No se pudo actualizar el servidor".to_owned())?;
        let server = servers
            .iter_mut()
            .find(|server| server.id == id)
            .ok_or_else(|| "La conexión indicada ya no existe".to_owned())?;
        *server = running;
    }
    select_connection(state.inner(), Some(id))?;
    Ok(connection.to_json())
}

#[tauri::command]
async fn desktop_stop_connection(
    state: TauriState<'_, DesktopState>,
    id: u64,
) -> Result<Value, String> {
    let _operation = state.operation.lock().await;
    let task = {
        let mut servers = state
            .servers
            .lock()
            .map_err(|_| "No se pudo leer las conexiones".to_owned())?;
        let server = servers
            .iter_mut()
            .find(|server| server.id == id)
            .ok_or_else(|| "La conexión indicada ya no existe".to_owned())?;
        server.stop()
    };
    if let Some(task) = task {
        let _ = task.await;
    }
    let selected = *state
        .selected_connection
        .lock()
        .map_err(|_| "No se pudo leer la conexión seleccionada".to_owned())?;
    if selected == Some(id) {
        let replacement = state
            .servers
            .lock()
            .map_err(|_| "No se pudo leer las conexiones".to_owned())?
            .iter()
            .rev()
            .find(|server| server.is_active())
            .map(|server| server.id);
        select_connection(state.inner(), replacement)?;
    }
    connections_snapshot_json(state.inner())
}

async fn run_ui<F>(app: tauri::AppHandle, action: F) -> Result<(), String>
where
    F: FnOnce() -> Result<(), String> + Send + 'static,
{
    let (sender, receiver) = tokio::sync::oneshot::channel();
    app.run_on_main_thread(move || {
        let _ = sender.send(action());
    })
    .map_err(|error| error.to_string())?;
    receiver
        .await
        .map_err(|_| "No se pudo ejecutar la acción de la ventana.".to_owned())?
}

fn spawn_tray_action(app: &tauri::AppHandle, action: fn(&tauri::AppHandle) -> Result<(), String>) {
    let ui_app = app.clone();
    let action_app = app.clone();
    let _task = tauri::async_runtime::spawn(async move {
        if let Err(error) = run_ui(ui_app, move || action(&action_app)).await {
            eprintln!("VXP tray: {error}");
        }
    });
}

fn build_tray(app: &tauri::AppHandle) -> tauri::Result<()> {
    let open_panel = MenuItemBuilder::with_id("open-panel", "Abrir panel")
        .handler(|item, _event| spawn_tray_action(item.app_handle(), open_active_panel))
        .build(app)?;
    let connections = MenuItemBuilder::with_id("connections", "Abrir Conexión")
        .handler(|item, _event| spawn_tray_action(item.app_handle(), build_setup_window))
        .build(app)?;
    let settings = MenuItemBuilder::with_id("settings", "Ajustes")
        .handler(|item, _event| spawn_tray_action(item.app_handle(), open_active_settings))
        .build(app)?;
    let quit = MenuItemBuilder::with_id("quit", "Salir")
        .handler(|item, _event| item.app_handle().exit(0))
        .build(app)?;
    let menu = Menu::with_items(app, &[&open_panel, &connections, &settings, &quit])?;
    // El macro embebe los píxeles RGBA del PNG en el binario. Funciona igual
    // en Windows y Linux y no necesita un icono externo al ejecutable.
    let icon = tauri::include_image!("icons/icon.png");
    // En Linux Tauri no permite configurar los botones del menú: el menú
    // contextual nativo usa el clic derecho. El evento de clic izquierdo solo
    // se emite allí con la feature `linux-ksni`, que no se activa implicitamente.
    TrayIconBuilder::with_id("vxp-tray")
        .tooltip("VXP")
        .icon(icon)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .show_menu_on_right_click(true)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                spawn_tray_action(tray.app_handle(), open_active_panel);
            }
        })
        .build(app)?;
    Ok(())
}

pub fn main() {
    let startup = DesktopConfig::from_env();
    let logs = ServerLogs::default();
    let subscriber = tracing_subscriber::registry().with(DesktopLogLayer { logs: logs.clone() });
    if let Err(error) = tracing::subscriber::set_global_default(subscriber) {
        eprintln!("VXP: no se pudo instalar el registro de tracing: {error}");
    }
    let state = DesktopState {
        logs,
        ..DesktopState::default()
    };
    tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            desktop_start,
            desktop_start_connection,
            desktop_connections,
            desktop_select_connection,
            desktop_connection_logs,
            desktop_server_logs,
            desktop_open_connection,
            desktop_configure_connection,
            desktop_restart_connection,
            desktop_stop_connection,
        ])
        .setup(move |app| {
            build_tray(app.handle())
                .map_err(|error| -> Box<dyn std::error::Error> { Box::new(error) })?;
            let app_handle = app.handle().clone();
            match startup {
                Ok(Some(config)) => {
                    // Mostra siempre la interfaz mientras se prepara la conexión.
                    if let Err(error) = build_setup_window(&app_handle) {
                        eprintln!("VXP: {error}");
                    }
                    let requested_role = config.role;
                    let startup_app = app_handle.clone();
                    tauri::async_runtime::spawn(async move {
                        let state = startup_app.state::<DesktopState>();
                        match start_tracked_server(state.inner(), config).await {
                            Ok(connection) => {
                                if let Err(error) =
                                    open_started_connection(startup_app.clone(), connection).await
                                {
                                    eprintln!("VXP: {error}");
                                }
                            }
                            Err(error) => {
                                let _ = start_error(state.inner(), requested_role, error);
                                let action_app = startup_app.clone();
                                if let Err(ui_error) = run_ui(startup_app.clone(), move || {
                                    build_setup_window(&action_app)
                                })
                                .await
                                {
                                    eprintln!("VXP: {ui_error}");
                                }
                            }
                        }
                    });
                }
                Ok(None) => {
                    if let Err(error) = build_setup_window(&app_handle) {
                        eprintln!("VXP: {error}");
                    }
                }
                Err(error) => {
                    eprintln!("VXP: {error}");
                    let _ = build_setup_window(&app_handle);
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("No se pudo abrir VXP");
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn arguments(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    async fn echo_proxy_request(headers: HeaderMap, body: Bytes) -> axum::Json<Value> {
        axum::Json(json!({
            "authorization": headers.get(header::AUTHORIZATION).and_then(|value| value.to_str().ok()),
            "internal": headers.get("x-vxp-internal").and_then(|value| value.to_str().ok()),
            "end_to_end": headers.get("x-vxp-end-to-end").and_then(|value| value.to_str().ok()),
            "body_size": body.len(),
        }))
    }

    #[test]
    fn parses_primary_and_secondary_arguments() {
        let primary = DesktopConfig::parse(arguments(&[
            "--role",
            "primary",
            "--listen",
            "127.0.0.1:18787",
        ]))
        .unwrap()
        .unwrap();
        assert_eq!(primary.role, Role::Primary);
        assert_eq!(primary.listen, "127.0.0.1:18787");

        let secondary = DesktopConfig::parse(arguments(&[
            "--secondary",
            "--server-url",
            "http://127.0.0.1:18787/",
        ]))
        .unwrap()
        .unwrap();
        assert_eq!(secondary.role, Role::Secondary);
        assert_eq!(
            normalize_server_url(secondary.server_url.as_deref().unwrap()).unwrap(),
            "http://127.0.0.1:18787"
        );
    }

    #[test]
    fn rejects_unsafe_or_incomplete_configuration() {
        assert!(DesktopConfig::parse(arguments(&["--secondary"])).is_err());
        let config = DesktopConfig {
            role: Role::Secondary,
            listen: "0.0.0.0:8787".into(),
            server_url: Some("http://127.0.0.1:8787".into()),
            ..DesktopConfig::default()
        };
        let address: SocketAddr = config.listen.parse().unwrap();
        assert!(validate_listen(&config, address).is_err());
        assert!(normalize_server_url("file:///tmp/vxp.db").is_err());
        assert!(normalize_server_url("https://user:secret@example.com").is_err());
        assert!(normalize_server_url("https://example.com/base").is_err());
    }

    #[test]
    fn json_configuration_is_merged_and_validated() {
        let config = merge_config(
            &DesktopConfig::default(),
            &json!({
                "role": "secondary",
                "listen": "127.0.0.1:0",
                "serverUrl": "http://127.0.0.1:8787/",
                "allowLan": true,
            }),
        )
        .unwrap();
        assert_eq!(config.role, Role::Secondary);
        assert_eq!(config.server_url.as_deref(), Some("http://127.0.0.1:8787"));
        assert!(config.allow_lan);

        assert!(merge_config(
            &DesktopConfig::default(),
            &json!({"role": "secondary", "server_url": null}),
        )
        .is_err());
        assert!(merge_config(
            &DesktopConfig::default(),
            &json!({"role": "secondary", "listen": "0.0.0.0:8787", "server_url": "http://127.0.0.1:8787"}),
        )
        .is_err());
    }

    #[test]
    fn connection_json_excludes_rust_window_identity_and_keeps_logs() {
        let logs = ServerLogs::default();
        logs.push(LogLevel::Error, "error del servidor de prueba");
        let mut server = RunningServer {
            id: 42,
            window_url: "http://127.0.0.1:18787".into(),
            window_label: "connection-42".into(),
            role: Role::Primary,
            config: DesktopConfig::default(),
            active_config: DesktopConfig::default(),
            logs: logs.clone(),
            global_logs: logs.clone(),
            task: None,
            stopped: true,
        };
        server.config.listen = "127.0.0.1:9999".into();
        let value = ConnectionInfo::from_server(&server).to_json();
        assert_eq!(value["id"].as_u64(), Some(42));
        assert_eq!(value["active"].as_bool(), Some(false));
        assert_eq!(value["listen"], "127.0.0.1:9999");
        assert_eq!(value["active_listen"], "127.0.0.1:0");
        assert!(value.get("window_label").is_none());
        assert!(!value.to_string().contains("connection-42"));

        let entries = logs.snapshot();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].level, LogLevel::Error);
        assert_eq!(
            entries[0].to_json()["message"],
            "error del servidor de prueba"
        );
    }

    #[test]
    fn tracing_events_reach_general_server_log() {
        use vxp_server::tracing_support::tracing_subscriber::layer::SubscriberExt;

        let logs = ServerLogs::default();
        let subscriber =
            tracing_subscriber::registry().with(DesktopLogLayer { logs: logs.clone() });
        tracing::subscriber::with_default(subscriber, || {
            tracing::error!(target: "vxp_server::test", "error interno de prueba");
        });
        let entries = logs.snapshot();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].level, LogLevel::Error);
        assert!(entries[0].message.contains("error interno de prueba"));
    }

    #[test]
    fn embedded_application_contains_commercial_and_pwa_assets() {
        assert!(asset_named("index.html").is_some());
        assert!(asset_named("ventas.html").is_some());
        assert!(asset_named("sw.js").is_some());
        assert!(asset_named("manifest.webmanifest").is_some());
        assert!(is_api_path("/api/products"));
        assert!(!is_api_path("/productos"));
        assert_eq!(
            desktop_window_url("http://127.0.0.1:1234"),
            "http://127.0.0.1:1234"
        );
    }

    #[test]
    fn connection_nominates_additional_hop_by_hop_headers() {
        let mut headers = HeaderMap::new();
        headers.append(
            header::CONNECTION,
            axum::http::HeaderValue::from_static("keep-alive, X-Vxp-Internal"),
        );
        headers.insert(
            "x-vxp-internal",
            axum::http::HeaderValue::from_static("no-forward"),
        );
        headers.insert(
            header::AUTHORIZATION,
            axum::http::HeaderValue::from_static("Bearer token"),
        );
        // Los valores obs-text son válidos para HTTP y deben poder viajar sin
        // pasar por una conversión UTF-8 que los descartaría.
        headers.insert(
            "x-vxp-binary",
            axum::http::HeaderValue::from_bytes(&[0x80, 0x81, b'x']).unwrap(),
        );

        let names = hop_by_hop_headers(&headers);
        assert!(names.contains("connection"));
        assert!(names.contains("x-vxp-internal"));
        assert!(!names.contains("authorization"));

        let forwarded = end_to_end_headers(&headers);
        assert!(!forwarded.contains_key("x-vxp-internal"));
        assert!(!forwarded.contains_key(header::CONNECTION));
        assert!(forwarded.contains_key(header::AUTHORIZATION));
        assert_eq!(
            forwarded.get("x-vxp-binary").unwrap().as_bytes(),
            &[0x80, 0x81, b'x']
        );
    }

    #[tokio::test]
    async fn unknown_api_routes_do_not_return_the_web_index() {
        for uri in [
            Uri::from_static("/api/no-existe"),
            Uri::from_static("/healthz/no-existe"),
        ] {
            let response = embedded_fallback(uri).await;
            assert_eq!(response.status(), StatusCode::NOT_FOUND);
        }
    }

    #[tokio::test]
    async fn proxy_filters_connection_headers_and_forwards_end_to_end_requests() {
        let upstream_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let upstream_url = format!("http://{}", upstream_listener.local_addr().unwrap());
        let upstream_task = tokio::spawn(async move {
            let application = Router::new().fallback(any(echo_proxy_request));
            axum::serve(upstream_listener, application).await.unwrap();
        });
        let secondary = start_server(DesktopConfig {
            role: Role::Secondary,
            server_url: Some(upstream_url),
            ..DesktopConfig::default()
        })
        .await
        .unwrap();

        let response = reqwest::Client::new()
            .post(format!("{}/echo", secondary.window_url))
            .header(header::AUTHORIZATION, "Bearer token")
            .header(header::CONNECTION, "X-Vxp-Internal")
            .header("X-Vxp-Internal", "remove")
            .header("X-Vxp-End-To-End", "preserved")
            .body("payload")
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let payload: Value = response.json().await.unwrap();
        assert_eq!(payload["authorization"], "Bearer token");
        assert!(payload["internal"].is_null());
        assert_eq!(payload["end_to_end"], "preserved");
        assert_eq!(payload["body_size"], 7);

        drop(secondary);
        upstream_task.abort();
    }

    #[tokio::test]
    async fn primary_and_secondary_share_commercial_data_without_local_sqlite() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let data_dir =
            std::env::temp_dir().join(format!("vxp-desktop-test-{}-{unique}", std::process::id()));
        let secondary_data = std::env::temp_dir().join(format!(
            "vxp-desktop-secondary-test-{}-{unique}",
            std::process::id()
        ));
        let primary = start_server(DesktopConfig {
            data_dir: Some(data_dir.clone()),
            ..DesktopConfig::default()
        })
        .await
        .unwrap();
        let secondary = start_server(DesktopConfig {
            role: Role::Secondary,
            server_url: Some(primary.window_url.clone()),
            data_dir: Some(secondary_data.clone()),
            ..DesktopConfig::default()
        })
        .await
        .unwrap();
        let client = reqwest::Client::new();

        let status: Value = client
            .get(format!("{}/api/auth/status", secondary.window_url))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(status["needs_setup"], false);
        assert_eq!(status["needs_owner_setup"], true);

        // Una base nueva ya contiene el Admin técnico; Jefe se configura aparte.
        let auth: Value = client
            .post(format!("{}/api/auth/login", primary.window_url))
            .json(&json!({"username": "admin", "password": "910409"}))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let token = auth["token"].as_str().unwrap();
        let owner: Value = client
            .post(format!("{}/api/auth/owner-setup", primary.window_url))
            .json(&json!({
                "admin_username": "admin",
                "admin_password": "910409",
                "username": "jefe-desktop",
                "password": "123456",
                "password_confirmation": "123456"
            }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(owner["user"]["role"], "jefe");
        let jefe_token = owner["token"].as_str().unwrap();
        let created: Value = client
            .post(format!("{}/api/products", primary.window_url))
            .bearer_auth(jefe_token)
            .json(&json!({
                "sku": "DESKTOP-1",
                "name": "Producto desktop",
                "price_cents": 1250,
                "stock_on_hand_milesimas": 4_000,
                "low_stock_threshold_milesimas": 1_000
            }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(created["sku"], "DESKTOP-1");

        for base_url in [&primary.window_url, &secondary.window_url] {
            let products: Value = client
                .get(format!("{base_url}/api/products"))
                .bearer_auth(token)
                .send()
                .await
                .unwrap()
                .json()
                .await
                .unwrap();
            assert_eq!(products.as_array().unwrap().len(), 1);
            assert_eq!(products[0]["id"], created["id"]);

            for path in [
                "/api/sales",
                "/api/sync/changes?since=0",
                "/api/audit",
                "/api/backup",
                "/ventas",
                "/reportes",
                "/sw.js",
                "/manifest.webmanifest",
            ] {
                let response = client
                    .get(format!("{base_url}{path}"))
                    .bearer_auth(token)
                    .send()
                    .await
                    .unwrap();
                assert_eq!(
                    response.status(),
                    StatusCode::OK,
                    "{base_url}{path} debe estar disponible"
                );
                if path == "/sw.js" {
                    assert_eq!(
                        response
                            .headers()
                            .get(header::CACHE_CONTROL)
                            .and_then(|value| value.to_str().ok()),
                        Some("no-cache"),
                        "el proxy no conservó la política de caché del service worker"
                    );
                }
            }
        }

        // El cuerpo supera el límite predeterminado de Axum (2 MiB), pero no
        // el contrato de 64 MiB de la API. Debe llegar a la primaria y devolver
        // su 404, no un 413 generado localmente por la secundaria.
        let response = client
            .post(format!("{}/api/no-existe", secondary.window_url))
            .header(header::CONTENT_TYPE, "application/json")
            .body(vec![b'x'; 2 * 1024 * 1024 + 1])
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);

        assert!(!secondary_data.exists(), "la secundaria creó datos locales");
        drop(secondary);
        drop(primary);
        let _ = std::fs::remove_dir_all(data_dir);
        let _ = std::fs::remove_dir_all(secondary_data);
    }
}
