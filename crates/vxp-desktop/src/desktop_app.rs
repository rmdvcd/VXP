use std::{
    collections::HashSet,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    path::{Path, PathBuf},
    sync::Mutex,
    time::Duration,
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
use tauri::{
    menu::{Menu, MenuItemBuilder},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager, State as TauriState,
};
use tokio::task::JoinHandle;
use vxp_server::{db::Database, handlers::MAX_BODY_BYTES, AppState};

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
            let secondary_state = SecondaryState { base_url, client };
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
            ))
        }
    }
}

fn active_server(state: &DesktopState) -> Option<(String, Role)> {
    let servers = state.servers.lock().ok()?;
    let running = servers.last()?;
    Some((running.window_url.clone(), running.role))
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
    .title("VXP · Elegir equipo")
    .inner_size(720.0, 560.0)
    .min_inner_size(520.0, 480.0)
    .build()
    .map(|_| ())
    .map_err(|error| error.to_string())
}

fn close_setup_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("connections") {
        // destroy no emite CloseRequested; la ventana principal sí queda a
        // disposición del tray si el usuario cierra su propia ventana.
        let _ = window.destroy();
    }
}

fn build_external_window(
    app: &tauri::AppHandle,
    window_url: String,
    role: Role,
) -> Result<(), String> {
    let url: Url = window_url
        .parse()
        .map_err(|error| format!("URL de la ventana no válida: {error}"))?;
    if let Some(window) = app.get_webview_window("main") {
        window.navigate(url).map_err(|error| error.to_string())?;
        return focus_window(&window);
    }
    tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::External(url))
        .title(format!("VXP · {}", role.label()))
        .inner_size(1100.0, 760.0)
        .min_inner_size(720.0, 560.0)
        .build()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn open_active_panel(app: &tauri::AppHandle) -> Result<(), String> {
    let state = app.state::<DesktopState>();
    let Some((base_url, role)) = active_server(&state) else {
        return build_setup_window(app);
    };
    build_external_window(app, desktop_window_url(&base_url), role)
}

fn open_active_settings(app: &tauri::AppHandle) -> Result<(), String> {
    let state = app.state::<DesktopState>();
    let Some((base_url, role)) = active_server(&state) else {
        return build_setup_window(app);
    };
    build_external_window(app, format!("{base_url}/ajustes"), role)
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
    let running = start_server(config).await.map_err(|error| {
        eprintln!("VXP: {error}");
        friendly_start_error(requested_role, &error)
    })?;
    let role = running.role;
    let window_url = desktop_window_url(&running.window_url);
    state
        .servers
        .lock()
        .map_err(|_| "No se pudo registrar el servidor".to_owned())?
        .push(running);
    let action_app = app.clone();
    let action_url = window_url.clone();
    run_ui(app.clone(), move || {
        build_external_window(&action_app, action_url, role)?;
        close_setup_window(&action_app);
        Ok(())
    })
    .await?;
    Ok(window_url)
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
    let connections = MenuItemBuilder::with_id("connections", "Conexiones")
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
    tauri::Builder::default()
        .manage(DesktopState::default())
        .invoke_handler(tauri::generate_handler![desktop_start])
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
                                let action_app = app_handle.clone();
                                if let Err(error) = run_ui(app_handle.clone(), move || {
                                    build_external_window(&action_app, window_url, role)?;
                                    close_setup_window(&action_app);
                                    Ok(())
                                })
                                .await
                                {
                                    eprintln!("VXP: {error}");
                                }
                            }
                            Err(error) => {
                                eprintln!("VXP: {error}");
                                let action_app = app_handle.clone();
                                if let Err(ui_error) = run_ui(app_handle.clone(), move || {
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
