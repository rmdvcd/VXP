use std::{
    net::{IpAddr, Ipv4Addr, SocketAddr},
    path::{Path, PathBuf},
    sync::Mutex,
};

use axum::{
    body::{Body, Bytes},
    extract::State,
    http::{header, HeaderMap, Method, StatusCode, Uri},
    response::Response,
    routing::any,
    Router,
};
use reqwest::Url;
use tauri::{Manager, State as TauriState};
use tokio::task::JoinHandle;
use vxp_server::{db::Database, AppState};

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
            Self::Primary => "Primaria",
            Self::Secondary => "Secundaria",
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

struct RunningServer {
    window_url: String,
    role: Role,
    _task: JoinHandle<()>,
}

impl Drop for RunningServer {
    fn drop(&mut self) {
        self._task.abort();
    }
}

#[derive(Default)]
struct DesktopState {
    servers: Mutex<Vec<RunningServer>>,
}

#[derive(Clone)]
struct SecondaryState {
    base_url: String,
    client: reqwest::Client,
}

fn default_data_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(Path::to_path_buf))
        .unwrap_or_else(std::env::temp_dir)
        .join("vxp-data")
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

fn local_window_url(address: SocketAddr) -> String {
    let ip = if address.ip().is_unspecified() {
        IpAddr::V4(Ipv4Addr::LOCALHOST)
    } else {
        address.ip()
    };
    format!("http://{}", SocketAddr::new(ip, address.port()))
}

/// Desktop abre el modo de gestión; la misma URL sin ese parámetro sigue
/// siendo la PWA de ventas/monitoreo para navegadores y clientes móviles.
fn desktop_window_url(base_url: &str) -> String {
    format!("{base_url}/?app=desktop")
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
        .body(Body::from(message.into()))
        .unwrap_or_else(|error| Response::new(Body::from(error.to_string())))
}

fn asset_named(name: &str) -> Option<(&'static str, &'static [u8])> {
    WEB_ASSETS.iter().find(|entry| entry.0 == name).copied()
}

fn web_response(path: &str) -> Response {
    let requested = path.trim_start_matches('/');
    let requested = if requested.is_empty() {
        "index.html"
    } else {
        requested
    };
    let asset = asset_named(requested).or_else(|| {
        if requested.contains('.') {
            None
        } else {
            asset_named("index.html")
        }
    });
    match asset {
        Some((name, contents)) => {
            let mut builder = Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, content_type(name));
            if matches!(name, "index.html" | "sw.js" | "manifest.webmanifest") {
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
    path == "/healthz" || path == "/api" || path.starts_with("/api/")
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
        Err(error) => return text_response(StatusCode::BAD_REQUEST, error.to_string()),
    };
    let mut request = state.client.request(request_method.clone(), target);
    for name in [
        header::AUTHORIZATION,
        header::CONTENT_TYPE,
        header::ACCEPT,
        header::HeaderName::from_static("idempotency-key"),
        header::HeaderName::from_static("x-branch-id"),
    ] {
        if let Some(value) = headers.get(&name) {
            if let Ok(value) = value.to_str() {
                request = request.header(name.as_str(), value);
            }
        }
    }
    if method != Method::GET && method != Method::HEAD {
        request = request.body(body.to_vec());
    }

    let response = match request.send().await {
        Ok(response) => response,
        Err(error) => {
            return text_response(
                StatusCode::BAD_GATEWAY,
                format!("No se pudo conectar con el primario: {error}"),
            )
        }
    };
    let status =
        StatusCode::from_u16(response.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let content_disposition = response
        .headers()
        .get(reqwest::header::CONTENT_DISPOSITION)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let contents = match response.bytes().await {
        Ok(contents) => contents,
        Err(error) => {
            return text_response(
                StatusCode::BAD_GATEWAY,
                format!("No se pudo leer la respuesta del primario: {error}"),
            )
        }
    };
    let mut builder = Response::builder().status(status);
    if let Some(content_type) = content_type {
        builder = builder.header(header::CONTENT_TYPE, content_type);
    }
    if let Some(content_disposition) = content_disposition {
        builder = builder.header(header::CONTENT_DISPOSITION, content_disposition);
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
    if is_api_path(uri.path()) {
        proxy_request(state, method, uri, headers, body).await
    } else {
        web_response(uri.path())
    }
}

fn spawn_server(
    listener: tokio::net::TcpListener,
    application: Router,
    role: Role,
    window_url: String,
) -> RunningServer {
    let task = tokio::spawn(async move {
        if let Err(error) = axum::serve(listener, application).await {
            eprintln!("VXP {}: {error}", role.label());
        }
    });
    RunningServer {
        window_url,
        role,
        _task: task,
    }
}

async fn start_server(config: DesktopConfig) -> Result<RunningServer, String> {
    let address: SocketAddr = config
        .listen
        .parse()
        .map_err(|error| format!("Dirección de escucha no válida: {error}"))?;
    validate_listen(&config, address)?;
    if !address.ip().is_loopback() && config.allow_lan {
        eprintln!("VXP: API expuesta en LAN sin TLS; usa una red de confianza o configura TLS en el servidor primario");
    }
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .map_err(|error| format!("No se pudo abrir {address}: {error}"))?;
    let local_address = listener
        .local_addr()
        .map_err(|error| format!("No se pudo obtener la dirección local: {error}"))?;
    let window_url = local_window_url(local_address);

    match config.role {
        Role::Primary => {
            let data_dir = config.data_dir.unwrap_or_else(default_data_dir);
            let database = Database::open(&data_dir.join("vxp.db"))
                .map_err(|error| format!("No se pudo abrir SQLite: {error}"))?;
            let application = vxp_server::with_common_layers(
                vxp_server::handlers::router(AppState::new(database))
                    .fallback(any(embedded_fallback)),
            );
            Ok(spawn_server(
                listener,
                application,
                Role::Primary,
                window_url,
            ))
        }
        Role::Secondary => {
            let base_url = config.server_url.ok_or_else(|| {
                "La instancia secundaria necesita una URL del primario".to_owned()
            })?;
            let base_url = normalize_server_url(&base_url)?;
            let client = reqwest::Client::builder()
                .build()
                .map_err(|error| format!("No se pudo crear el cliente HTTP: {error}"))?;
            let application = vxp_server::with_common_layers(
                Router::new()
                    .fallback(any(secondary_fallback))
                    .with_state(SecondaryState { base_url, client }),
            );
            Ok(spawn_server(
                listener,
                application,
                Role::Secondary,
                window_url,
            ))
        }
    }
}

#[tauri::command]
async fn desktop_start(
    state: TauriState<'_, DesktopState>,
    role: String,
    server_url: Option<String>,
) -> Result<String, String> {
    let config = DesktopConfig {
        role: Role::parse(&role)?,
        server_url,
        ..DesktopConfig::default()
    };
    let running = start_server(config).await?;
    let window_url = desktop_window_url(&running.window_url);
    state
        .servers
        .lock()
        .map_err(|_| "No se pudo registrar el servidor".to_owned())?
        .push(running);
    Ok(window_url)
}

fn build_setup_window(app: &tauri::AppHandle) -> Result<(), String> {
    tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::App("index.html".into()))
        .title("VXP Desktop")
        .inner_size(720.0, 560.0)
        .min_inner_size(520.0, 480.0)
        .build()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn build_external_window(
    app: &tauri::AppHandle,
    window_url: String,
    role: Role,
) -> Result<(), String> {
    let url: Url = window_url
        .parse()
        .map_err(|error| format!("URL de la ventana no válida: {error}"))?;
    tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::External(url))
        .title(format!("VXP Desktop · {}", role.label()))
        .inner_size(1100.0, 760.0)
        .min_inner_size(720.0, 560.0)
        .build()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

pub fn main() {
    let startup = DesktopConfig::from_env();
    tauri::Builder::default()
        .manage(DesktopState::default())
        .invoke_handler(tauri::generate_handler![desktop_start])
        .setup(move |app| {
            let app_handle = app.handle().clone();
            match startup {
                Ok(Some(config)) => {
                    tauri::async_runtime::spawn(async move {
                        match start_server(config).await {
                            Ok(running) => {
                                let window_url = desktop_window_url(&running.window_url);
                                let role = running.role;
                                let state = app_handle.state::<DesktopState>();
                                let registered = state
                                    .servers
                                    .lock()
                                    .map(|mut servers| servers.push(running));
                                if let Err(error) = registered {
                                    eprintln!("VXP: {error}");
                                    return;
                                }
                                if let Err(error) =
                                    build_external_window(&app_handle, window_url, role)
                                {
                                    eprintln!("VXP: {error}");
                                }
                            }
                            Err(error) => {
                                eprintln!("VXP: {error}");
                                let _ = build_setup_window(&app_handle);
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
        .run(tauri::generate_context!())
        .expect("error al ejecutar VXP Portable");
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn arguments(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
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
    fn embedded_pwa_has_an_index() {
        assert!(asset_named("index.html").is_some());
        assert!(is_api_path("/api/products"));
        assert!(!is_api_path("/productos"));
    }

    #[tokio::test]
    async fn unknown_api_routes_do_not_return_the_web_index() {
        let response = embedded_fallback(Uri::from_static("/api/no-existe")).await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn primary_and_secondary_share_the_same_database() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let data_dir =
            std::env::temp_dir().join(format!("vxp-desktop-test-{}-{unique}", std::process::id()));
        let primary = start_server(DesktopConfig {
            data_dir: Some(data_dir.clone()),
            ..DesktopConfig::default()
        })
        .await
        .unwrap();
        let secondary = start_server(DesktopConfig {
            role: Role::Secondary,
            server_url: Some(primary.window_url.clone()),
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
        assert_eq!(status["needs_setup"], true);

        let auth: Value = client
            .post(format!("{}/api/auth/setup", primary.window_url))
            .json(&json!({"username": "admin", "password": "ClavePrueba-2026!"}))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let token = auth["token"].as_str().unwrap();
        let created: Value = client
            .post(format!("{}/api/products", primary.window_url))
            .bearer_auth(token)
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
        assert_eq!(created["stock_on_hand_milesimas"].as_i64(), Some(4_000));

        let products: Value = client
            .get(format!("{}/api/products", secondary.window_url))
            .bearer_auth(token)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(products.as_array().unwrap().len(), 1);
        assert_eq!(products[0]["id"], created["id"]);

        drop(secondary);
        drop(primary);
        let _ = std::fs::remove_dir_all(data_dir);
    }
}
